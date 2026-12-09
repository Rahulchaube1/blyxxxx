//! Lower the statically typed, synchronous subset to a standalone host executable.
use blyx_ast::{BinOp, Block, BlyxFile, BlyxType, Expr, Item, Lit, Pattern, Stmt, UnOp};
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

type Lowered = Result<String, String>;

fn ty(t: &BlyxType) -> Lowered {
    Ok(match t {
        BlyxType::I64 => "i64",
        BlyxType::F64 => "f64",
        BlyxType::Bool => "bool",
        BlyxType::Str | BlyxType::String => "String",
        BlyxType::Named(n, _) if n == "arglist" => "ArgList",
        BlyxType::Named(n, _) if n == "vector" => "Vector",
        BlyxType::Unit => "()",
        other => return Err(format!("unsupported native type {other:?}")),
    }
    .into())
}

fn operator(op: BinOp) -> Lowered {
    Ok(match op {
        BinOp::Add => "+",
        BinOp::Sub => "-",
        BinOp::Mul => "*",
        BinOp::Div => "/",
        BinOp::Rem => "%",
        BinOp::BitAnd => "&",
        BinOp::BitOr => "|",
        BinOp::BitXor => "^",
        BinOp::Eq => "==",
        BinOp::Ne => "!=",
        BinOp::Lt => "<",
        BinOp::Le => "<=",
        BinOp::Gt => ">",
        BinOp::Ge => ">=",
        BinOp::And => "&&",
        BinOp::Or => "||",
        _ => return Err(format!("unsupported native operator {op:?}")),
    }
    .into())
}

struct Lowerer<'a> {
    functions: HashMap<String, String>,
    consts: blyxc::vm::ConstNames,
    imports: HashSet<&'a str>,
    scopes: Vec<HashSet<String>>,
}

// A call can read a caller's variables, but cannot rebind them. Blocks can.
fn reads_only(e: &Expr) -> bool {
    match e {
        Expr::Ident(..) | Expr::Literal(..) => true,
        Expr::ArrayLit(xs, _) | Expr::Call(_, xs, _) => xs.iter().all(reads_only),
        Expr::Neg(x, _) | Expr::Unary(_, x, _) => reads_only(x),
        Expr::Binary(_, x, y, _) => reads_only(x) && reads_only(y),
        _ => false,
    }
}

fn lower_const(value: &blyxc::vm::ConstValue) -> String {
    match value {
        blyxc::vm::ConstValue::Int(n) => format!("{n}i64"),
        blyxc::vm::ConstValue::Float(f) => format!("f64::from_bits({})", f.to_bits()),
        blyxc::vm::ConstValue::Bool(b) => b.to_string(),
        blyxc::vm::ConstValue::Str(s) => format!("String::from({s:?})"),
    }
}

impl Lowerer<'_> {
    fn is_local(&self, name: &str) -> bool {
        self.scopes.iter().rev().any(|scope| scope.contains(name))
    }

    fn define_local(&mut self, name: &str) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.to_owned());
        }
    }

    fn block(&mut self, block: &Block) -> Lowered {
        self.scopes.push(HashSet::new());
        let mut code = String::from("{\n");
        let res: Lowered = (|| {
            for (index, stmt) in block.stmts.iter().enumerate() {
                let s = match stmt {
                    Stmt::Let { name, is_mut, value: Some(value), ty: annotation, .. } => {
                        let mutable = if *is_mut { "mut " } else { "" };
                        let annotation = annotation
                            .as_ref()
                            .map(ty)
                            .transpose()?
                            .map(|t| format!(": {t}"))
                            .unwrap_or_default();
                        let rhs = self.expr(value)?;
                        self.define_local(name);
                        format!("let {mutable}v_{name}{annotation} = {rhs};")
                    }
                    Stmt::Expr(e) if index + 1 == block.stmts.len() => self.expr(e)?,
                    Stmt::Semi(e) | Stmt::Expr(e) => format!("{};", self.expr(e)?),
                    Stmt::Return(e, _) | Stmt::Break(e, _) => {
                        let keyword =
                            if matches!(stmt, Stmt::Return(..)) { "return" } else { "break" };
                        let value =
                            e.as_ref().map(|x| self.expr(x)).transpose()?.unwrap_or_default();
                        format!("{keyword} {value};")
                    }
                    Stmt::Continue(_) => "continue;".into(),
                    _ => {
                        return Err(
                            "native build requires initialized bindings and top-level functions"
                                .into(),
                        );
                    }
                };
                code.push_str(&s);
                code.push('\n');
            }
            code.push('}');
            Ok(code)
        })();
        self.scopes.pop();
        res
    }

    /// Borrow a local identifier directly for read-only vector builtins to avoid `Rc::clone`.
    fn vec_arg(&mut self, e: &Expr) -> Lowered {
        if let Expr::Ident(name, _) = e {
            if self.is_local(name) || !self.consts.contains_key(name) {
                return Ok(format!("&v_{name}"));
            }
        }
        self.expr(e)
    }

    fn pattern(&self, p: &Pattern, string_match: bool) -> Lowered {
        Ok(match p {
            Pattern::Wildcard(_) => "_".into(),
            Pattern::Ident(n, _) => format!("v_{n}"),
            Pattern::NegInt(n, _) => format!("{n}i64"),
            Pattern::Literal(l, _) => match l {
                Lit::Int(n) => format!(
                    "{}i64",
                    i64::try_from(*n).map_err(|_| "integer literal exceeds i64 range")?
                ),
                Lit::Bool(b) => b.to_string(),
                Lit::String(s) => {
                    if string_match {
                        format!("{s:?}")
                    } else {
                        format!("{s:?}")
                    }
                }
                Lit::Char(c) => format!("{:?}", c.to_string()),
                Lit::Float(_) => return Err("floating-point match patterns are unsupported".into()),
            },
            _ => return Err("unsupported match pattern in native build".into()),
        })
    }

    fn expr(&mut self, e: &Expr) -> Lowered {
        Ok(match e {
            Expr::Literal(l, _) => match l {
                Lit::Int(n) => format!(
                    "{}i64",
                    i64::try_from(*n).map_err(|_| "integer literal exceeds i64 range")?
                ),
                Lit::Float(n) => format!("f64::from_bits({})", n.to_bits()),
                Lit::Bool(b) => b.to_string(),
                Lit::String(s) => format!("String::from({s:?})"),
                Lit::Char(c) => format!("String::from({:?})", c.to_string()),
            },
            Expr::TupleLit(items, _) if items.is_empty() => "()".into(),
            Expr::Ident(name, _) => {
                if !self.is_local(name) {
                    if let Some(cv) = self.consts.get(name) {
                        return Ok(lower_const(cv));
                    }
                }
                format!("v_{name}.clone()")
            }
            Expr::ArrayLit(items, _) => {
                let vals = items
                    .iter()
                    .map(|e| Ok(format!("number({})", self.expr(e)?)))
                    .collect::<Result<Vec<_>, String>>()?;
                format!("Vector::from(vec![{}])", vals.join(","))
            }
            Expr::Neg(x, _) if matches!(x.as_ref(), Expr::Literal(Lit::Int(n), _) if *n == 1u64 << 63) => {
                "i64::MIN".into()
            }
            Expr::Neg(x, _) | Expr::Unary(UnOp::Neg, x, _) => format!("(-({}))", self.expr(x)?),
            Expr::Unary(UnOp::Not, x, _) => format!("(!boolean({}))", self.expr(x)?),
            Expr::Binary(BinOp::Shl, a, b, _) => {
                format!("shl_checked({}, {})", self.expr(a)?, self.expr(b)?)
            }
            Expr::Binary(BinOp::Shr, a, b, _) => {
                format!("shr_checked({}, {})", self.expr(a)?, self.expr(b)?)
            }
            Expr::Binary(op, a, b, _) => {
                format!("({} {} {})", self.expr(a)?, operator(*op)?, self.expr(b)?)
            }
            Expr::Assign { target, value, .. } | Expr::AssignOp { target, value, .. } => {
                let Expr::Ident(n, _) = target.as_ref() else {
                    return Err("assignment requires a variable".into());
                };
                if !self.is_local(n) && self.consts.contains_key(n) {
                    return Err(format!("cannot assign to constant '{n}'"));
                }
                // Keep the current allocation for v = buffer_set(v,i,value).
                // Evaluate i and value before taking the mutable borrow of v.
                if let (Expr::Assign { .. }, Expr::Call(callee, args, _)) = (e, value.as_ref()) {
                    if matches!(callee.as_ref(), Expr::Ident(f, _) if f == "buffer_set")
                        && !self.functions.contains_key("buffer_set")
                        && self.imports.contains("std::buffer")
                    {
                        if let [Expr::Ident(source, _), i, v] = args.as_slice() {
                            if source == n && reads_only(i) && reads_only(v) {
                                return Ok(format!(
                                    "{{let i={}; let value={}; buffer_write(&mut v_{n},i,value);}}",
                                    self.expr(i)?,
                                    self.expr(v)?
                                ));
                            }
                        }
                    }
                }
                let value = self.expr(value)?;
                match e {
                    Expr::AssignOp { op: BinOp::Shl, .. } => {
                        format!(
                            "{{let old=v_{n}.clone(); let rhs={value}; v_{n}=shl_checked(old, rhs);}}"
                        )
                    }
                    Expr::AssignOp { op: BinOp::Shr, .. } => {
                        format!(
                            "{{let old=v_{n}.clone(); let rhs={value}; v_{n}=shr_checked(old, rhs);}}"
                        )
                    }
                    Expr::AssignOp { op, .. } => format!(
                        "{{let old=v_{n}.clone(); let rhs={value}; v_{n}=old {} rhs;}}",
                        operator(*op)?
                    ),
                    _ => format!("{{v_{n}={value};}}"),
                }
            }
            Expr::Block(b) => self.block(b)?,
            Expr::If { cond, then_branch, else_branch, .. } => {
                let cond_code = self.expr(cond)?;
                let then_code = self.block(then_branch)?;
                let fallback = else_branch
                    .as_ref()
                    .map(|e| self.expr(e))
                    .transpose()?
                    .map(|e| format!(" else {{ {e} }}"))
                    .unwrap_or_default();
                format!("if {cond_code} {then_code}{fallback}")
            }
            Expr::While { cond, body, .. } => {
                let cond_code = self.expr(cond)?;
                let body_code = self.block(body)?;
                format!("while {cond_code} {{ {body_code}; }}")
            }
            Expr::For { binding, start, end, inclusive, body, .. } => {
                let range_op = if *inclusive { "..=" } else { ".." };
                let start_code = self.expr(start)?;
                let end_code = self.expr(end)?;
                self.scopes.push(HashSet::from([binding.clone()]));
                let body_code = self.block(body);
                self.scopes.pop();
                format!(
                    "for v_{binding} in ({start_code}){range_op}({end_code}) {{ {}; }}",
                    body_code?
                )
            }
            Expr::Loop { body, label: None, .. } => format!("loop {{ {}; }}", self.block(body)?),
            Expr::Match { expr: subject, arms, .. } => {
                let string_match = arms.iter().any(|arm| {
                    matches!(arm.pat, Pattern::Literal(Lit::String(_) | Lit::Char(_), _))
                });
                let subj = if string_match {
                    format!("({}).as_str()", self.expr(subject)?)
                } else {
                    self.expr(subject)?
                };
                let mut rendered_arms = Vec::with_capacity(arms.len());
                for arm in arms {
                    let pat = self.pattern(&arm.pat, string_match)?;
                    self.scopes.push(HashSet::new());
                    if let Pattern::Ident(bound, _) = &arm.pat {
                        self.define_local(bound);
                    }
                    let arm_res = (|| -> Lowered {
                        let guard = arm
                            .guard
                            .as_ref()
                            .map(|g| Ok::<_, String>(format!(" if {}", self.expr(g)?)))
                            .transpose()?
                            .unwrap_or_default();
                        let body = self.expr(&arm.body)?;
                        Ok(format!("{pat}{guard} => {{ {body} }}"))
                    })();
                    self.scopes.pop();
                    rendered_arms.push(arm_res?);
                }
                format!("match {subj} {{ {} }}", rendered_arms.join(", "))
            }
            Expr::Call(callee, args, _) => {
                let Expr::Ident(name, _) = callee.as_ref() else {
                    return Err("native calls require a function name".into());
                };
                if matches!(name.as_str(), "print!" | "println!") {
                    let args = args.iter().map(|e| self.expr(e)).collect::<Result<Vec<_>, _>>()?;
                    if args.len() > 1 {
                        return Err("print accepts at most one expression".into());
                    }
                    let value = args.first().map(String::as_str).unwrap_or("()");
                    return Ok(format!(
                        "{{emit({value}); {}}}",
                        if name == "println!" { "println!();" } else { "" }
                    ));
                }
                if name == "assert!" {
                    let args = args.iter().map(|e| self.expr(e)).collect::<Result<Vec<_>, _>>()?;
                    return match args.as_slice() {
                        [cond] => Ok(format!("assert_cond(boolean({cond}), None)")),
                        [cond, msg] => Ok(format!("assert_cond(boolean({cond}), Some({msg}))")),
                        _ => {
                            Err("assert! expects one boolean condition and an optional message"
                                .into())
                        }
                    };
                }
                if name == "assert_eq!" {
                    let args = args.iter().map(|e| self.expr(e)).collect::<Result<Vec<_>, _>>()?;
                    return match args.as_slice() {
                        [left, right] => Ok(format!("assert_eq_val({left}, {right})")),
                        _ => Err("assert_eq! expects two expressions".into()),
                    };
                }
                if let Some(symbol) = self.functions.get(name.as_str()).cloned() {
                    let args = args.iter().map(|e| self.expr(e)).collect::<Result<Vec<_>, _>>()?;
                    return Ok(format!("{symbol}({})", args.join(",")));
                }
                // Pass vector arguments by reference when invoking read-only numerical builtins!
                match (name.as_str(), args.as_slice()) {
                    ("len" | "sum" | "vec_norm", [v]) => {
                        return Ok(format!("{name}({})", self.vec_arg(v)?));
                    }
                    ("at" | "vec_scale", [v, s]) => {
                        return Ok(format!("{name}({}, {})", self.vec_arg(v)?, self.expr(s)?));
                    }
                    (
                        "dot" | "squared_distance" | "cosine_similarity" | "vec_add" | "vec_sub",
                        [a, b],
                    ) => {
                        return Ok(format!("{name}({}, {})", self.vec_arg(a)?, self.vec_arg(b)?));
                    }
                    _ => {}
                }
                let args = args.iter().map(|e| self.expr(e)).collect::<Result<Vec<_>, _>>()?;
                if matches!(
                    name.as_str(),
                    "len"
                        | "sum"
                        | "at"
                        | "dot"
                        | "squared_distance"
                        | "cosine_similarity"
                        | "vec_norm"
                        | "vec_add"
                        | "vec_sub"
                        | "vec_scale"
                ) {
                    format!("{name}({})", args.join(","))
                } else if let Some(module) = host_module(name) {
                    if !self.imports.contains(module) {
                        return Err(format!("'{name}' requires use {module};"));
                    }
                    format!("{name}({})", args.join(","))
                } else {
                    return Err(blyxc::diagnostics::unknown_name(
                        "function",
                        name,
                        self.functions.keys().map(String::as_str).chain([
                            "print!",
                            "println!",
                            "assert!",
                            "assert_eq!",
                        ]),
                    ));
                }
            }
            _ => return Err("expression is outside the native build subset".into()),
        })
    }
}

fn host_module(name: &str) -> Option<&'static str> {
    if let Some(primitive) = blyxc::std_primitives::Primitive::named(name) {
        return Some(primitive.module());
    }
    Some(match name {
        "boot_get" | "boot_set" | "boot_len" | "boot_char" | "boot_read" | "boot_write"
        | "boot_err" | "boot_exit" | "boot_windows" | "boot_argc" | "boot_flag" | "boot_input"
        | "boot_output" => "std::bootstrap",
        "cli_args" | "args_new" | "args_len" | "args_at" | "args_item" | "args_tail"
        | "args_push" | "args_concat" | "args_join" | "env_get" | "exe_dir" | "stdout_terminal"
        | "stderr_line" | "process_run" | "process_exec" | "process_exit" => "std::cli",
        "text_starts" | "text_ends" | "text_concat" | "text_before" | "text_after"
        | "text_lines" | "text_split" | "text_trim" | "text_is_number" | "text_number"
        | "int_text" => "std::text",
        "path_join" | "is_file" | "is_dir" | "read_text" | "write_text" | "append_text"
        | "create_dir" | "remove_file" => "std::fs",
        "buffer_fill" | "buffer_set" => "std::buffer",
        "clock_ns" | "sleep_us" | "deadline_wait" => "std::rt",
        "http_get_text" => "std::http",
        _ => return None,
    })
}

#[derive(Default)]
struct ModuleGraph {
    exports: HashMap<PathBuf, HashMap<String, String>>,
    visiting: HashSet<PathBuf>,
    code: String,
    next_id: usize,
    uses_host: bool,
    uses_bootstrap: bool,
    uses_data: bool,
    uses_http: bool,
}

impl ModuleGraph {
    fn compile(&mut self, file: &BlyxFile, path: &Path, root: bool) -> Result<(), String> {
        if self.exports.contains_key(path) {
            return Ok(());
        }
        if !self.visiting.insert(path.to_owned()) {
            return Err(format!("cyclic native import at {}", path.display()));
        }
        if self.visiting.len() > 64 {
            return Err("native import depth exceeds 64".into());
        }
        let id = self.next_id;
        self.next_id += 1;
        let consts = blyxc::vm::collect_consts(file)?;
        let mut symbols = HashMap::new();
        let mut public = HashMap::new();
        let mut imports = HashSet::new();
        let mut functions = Vec::new();
        let mut has_main = false;
        for item in &file.items {
            match item {
                Item::Fn(f) | Item::Function(f) if !f.is_async && f.generics.is_empty() => {
                    let symbol = format!("f_{id}_{}", f.name);
                    if symbols.insert(f.name.clone(), symbol.clone()).is_some() {
                        return Err(format!("duplicate function '{}'", f.name));
                    }
                    if f.is_pub {
                        public.insert(f.name.clone(), symbol);
                    }
                    if f.name == "main" && f.params.is_empty() {
                        has_main = true;
                    }
                    functions.push(f);
                }
                Item::Const(_) => {}
                Item::Use(u) if blyxc::std_primitives::is_data_module(&u.path) => {
                    self.uses_data = true;
                    imports.insert(u.path.as_str());
                }
                Item::Use(u) if u.path == "std::http" => {
                    self.uses_http = true;
                    imports.insert(u.path.as_str());
                }
                Item::Use(u)
                    if matches!(
                        u.path.as_str(),
                        "std::cli"
                            | "std::fs"
                            | "std::text"
                            | "std::buffer"
                            | "std::bootstrap"
                            | "std::rt"
                    ) =>
                {
                    self.uses_host = true;
                    self.uses_bootstrap |= u.path == "std::bootstrap";
                    imports.insert(u.path.as_str());
                }
                Item::Use(u) => {
                    if u.path.is_empty() || u.path.starts_with("std::") {
                        return Err(format!("unknown native import '{}'", u.path));
                    }
                    let dependency = blyxc::modules::import_path(path, &u.path);
                    let dependency = dependency
                        .canonicalize()
                        .map_err(|e| format!("cannot import {}: {e}", dependency.display()))?;
                    if !self.exports.contains_key(&dependency) {
                        let source = fs::read_to_string(&dependency).map_err(|e| e.to_string())?;
                        let display = dependency.to_string_lossy();
                        let mut parser = blyx_parser::BlyxParser::with_file(&source, &display);
                        let parsed = parser.parse_file(&display);
                        if let Some(err) = parser.errors().first() {
                            return Err(blyxc::diagnostics::format(&display, &source, err, false));
                        }
                        self.compile(&parsed, &dependency, false)?;
                    }
                    for (name, symbol) in &self.exports[&dependency] {
                        if symbols.insert(name.clone(), symbol.clone()).is_some() {
                            return Err(format!("duplicate imported or local function '{name}'"));
                        }
                    }
                }
                _ => {
                    return Err(
                        "native build supports imports, constants and synchronous, non-generic functions"
                            .into(),
                    );
                }
            }
        }
        if root && !has_main {
            return Err("native build requires fn main()".into());
        }
        let mut lowerer = Lowerer { functions: symbols, consts, imports, scopes: Vec::new() };
        for f in functions {
            let params = f
                .params
                .iter()
                .map(|p| Ok(format!("v_{}: {}", p.name, ty(&p.ty)?)))
                .collect::<Result<Vec<_>, String>>()?;
            let result = f.return_type.as_ref().map(ty).transpose()?.unwrap_or_else(|| "()".into());
            lowerer.scopes.push(f.params.iter().map(|p| p.name.clone()).collect());
            let body = lowerer.block(&f.body);
            lowerer.scopes.pop();
            self.code.push_str(&format!(
                "\nfn {}({}) -> {result} {}\n",
                lowerer.functions[&f.name],
                params.join(","),
                body?
            ));
        }
        self.visiting.remove(path);
        self.exports.insert(path.to_owned(), public);
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    Auto,
    Direct,
    Selfhost,
    Rustc,
}

pub fn build(file: &BlyxFile, input: &Path, output: &Path) -> Result<(), String> {
    build_for(
        file,
        input,
        output,
        BuildOptions {
            backend: Backend::Auto,
            target: env!("BLYX_HOST_TARGET"),
            linker: None,
            cache: None,
            source: "",
            debuginfo: false,
        },
    )
}

pub struct BuildOptions<'a> {
    pub backend: Backend,
    pub target: &'a str,
    pub linker: Option<&'a str>,
    pub cache: Option<&'a crate::build_cache::Cache>,
    pub source: &'a str,
    pub debuginfo: bool,
}

pub fn build_for(
    file: &BlyxFile,
    input: &Path,
    output: &Path,
    options: BuildOptions<'_>,
) -> Result<(), String> {
    let canonical_input = input.canonicalize().map_err(|e| e.to_string())?;
    if output.canonicalize().is_ok_and(|p| p == canonical_input) {
        return Err("output path would replace the source file".into());
    }
    let direct_target =
        matches!(options.target, "x86_64-unknown-linux-gnu" | "x86_64-unknown-linux-musl");
    if options.debuginfo
        && (!direct_target || options.linker.is_some() || options.backend == Backend::Rustc)
    {
        return Err("Blyx native source lines require the direct x86-64 Linux backend".into());
    }
    if options.backend == Backend::Direct && (!direct_target || options.linker.is_some()) {
        return Err("the direct backend emits and links x86-64 Linux ELF; use --target x86_64-unknown-linux-gnu or x86_64-unknown-linux-musl".into());
    }
    if direct_target
        && options.linker.is_none()
        && matches!(options.backend, Backend::Auto | Backend::Direct)
    {
        // A successful direct program can only use built-ins. Its complete source is the parsed root.
        let debug_source = options.debuginfo.then_some(canonical_input.as_path());
        let direct = if let Some(cache) = options.cache {
            let key = if let Some(path) = debug_source {
                cache.tool_key(
                    "direct-debug-v1",
                    options.target,
                    &[options.source.as_bytes(), path.as_os_str().as_encoded_bytes()],
                )?
            } else {
                cache.tool_key("direct-v1", options.target, &[options.source.as_bytes()])?
            };
            if cache.fresh(output, &key) {
                eprintln!("incremental: reused verified direct executable");
                return Ok(());
            }
            let parent =
                output.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
            let stage = tempfile::tempdir_in(parent).map_err(|e| e.to_string())?;
            let candidate = stage.path().join("program");
            match crate::direct_codegen::try_build_elf(file, &candidate, debug_source) {
                Ok(()) => return cache.install_pure(&candidate, output, &key),
                Err(reason) => Err(reason),
            }
        } else {
            crate::direct_codegen::try_build_elf(file, output, debug_source)
        };
        match direct {
            Ok(()) => return Ok(()),
            Err(reason) if options.backend == Backend::Direct || options.debuginfo => {
                return Err(reason);
            }
            Err(_) => {}
        }
    }

    let mut graph = ModuleGraph::default();
    graph.compile(file, &canonical_input, true)?;
    if output.canonicalize().is_ok_and(|p| graph.exports.contains_key(&p)) {
        return Err("output path would replace the source file".into());
    }
    let mut code = String::from(include_str!("native_prelude.txt"));
    code.push_str(include_str!("vector_math.rs"));
    if graph.uses_data {
        code.push_str("\nmod blyx_data {\n");
        code.push_str(include_str!("std_data.rs"));
        code.push_str("\n}\n");
        code.push_str(include_str!("native_data.rs.inc"));
    }
    if graph.uses_http {
        code.push_str(include_str!("native_http.rs.inc"));
    }
    if graph.uses_host {
        code.push_str(include_str!("host_clock.rs"));
        code.push_str(include_str!("native_host.rs.inc"));
    }
    if graph.uses_bootstrap {
        code.push_str(include_str!("bootstrap_host.rs.inc"));
    }
    code.push_str(&graph.code);
    code.push_str("fn main() { let _ = f_0_main(); }\n");
    let parent = output.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let temp = tempfile::tempdir_in(parent).map_err(|e| e.to_string())?;
    let executable = temp.path().join(format!("program{}", std::env::consts::EXE_SUFFIX));
    let mut command = Command::new("rustc");
    if options.target != env!("BLYX_HOST_TARGET") {
        command.arg("--target").arg(options.target);
    }
    if let Some(linker) = options.linker {
        command.arg("-C").arg(format!("linker={linker}"));
    }
    if let Some(cache) = options.cache {
        let dir = cache.rustc_dir(options.target, options.linker);
        fs::create_dir_all(&dir).map_err(|e| format!("could not create rustc cache: {e}"))?;
        let mut flag = std::ffi::OsString::from("incremental=");
        flag.push(&dir);
        command.arg("-C").arg(flag);
        eprintln!("incremental: using rustc dependency tracking and relinking");
    }
    let mut child = command
        .args([
            "--edition=2024",
            "--crate-name",
            "blyx_program",
            "-C",
            "opt-level=3",
            "-C",
            "overflow-checks=on",
            "-C",
            "panic=abort",
            "-C",
            "strip=symbols",
            "-A",
            "warnings",
            "-o",
        ])
        .arg(&executable)
        .arg("-")
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("native build requires rustc and a host linker: {e}"))?;
    let write_result = child.stdin.take().unwrap().write_all(code.as_bytes());
    let result = child.wait_with_output().map_err(|e| e.to_string())?;
    if !result.status.success() {
        return Err(format!(
            "native compilation failed (value-returning functions need an explicit -> type):\n{}",
            String::from_utf8_lossy(&result.stderr)
        ));
    }
    write_result.map_err(|e| e.to_string())?;
    crate::build_cache::install_executable(&executable, output)
}
