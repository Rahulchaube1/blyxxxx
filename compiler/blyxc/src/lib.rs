use blyx_ast::{BinOp, Block, Expr, FnDef, Item, Lit, Stmt};
#[cfg(test)]
use blyx_parser::BlyxParser;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::io::Write;
mod vector_math;
#[cfg(target_arch = "wasm32")]
mod wasm;

pub fn execute(file: &blyx_ast::BlyxFile, steps: u64, output: impl Write) -> Result<(), String> {
    let mut interpreter = Interpreter::new(file);
    interpreter.output = RefCell::new(Box::new(output));
    interpreter.steps_left.set(steps);
    interpreter.run_main().map(|_| ())
}

#[derive(Debug, Clone, PartialEq)]
enum Value {
    Int(i64),
    Float(f64),
    Vector(std::rc::Rc<[f64]>),
    Bool(bool),
    Str(String),
    Unit,
}

impl Value {
    fn number(&self) -> Result<f64, String> {
        match self {
            Self::Float(n) => Ok(*n),
            Self::Int(n) => Ok(*n as f64),
            _ => Err("expected a number".into()),
        }
    }

    fn negate(self) -> Result<Self, String> {
        match self {
            Self::Float(n) => Ok(Self::Float(-n)),
            _ => Ok(Self::Int(self.as_int()?.checked_neg().ok_or("integer overflow")?)),
        }
    }

    fn as_int(&self) -> Result<i64, String> {
        match self {
            Self::Int(value) => Ok(*value),
            other => Err(format!("expected integer, got {other:?}")),
        }
    }

    fn as_bool(&self) -> Result<bool, String> {
        match self {
            Self::Bool(value) => Ok(*value),
            other => Err(format!("expected boolean, got {other:?}")),
        }
    }

    fn display(&self) -> String {
        match self {
            Self::Int(value) => value.to_string(),
            Self::Bool(value) => value.to_string(),
            Self::Float(n) => n.to_string(),
            Self::Vector(v) => format!("{v:?}"),
            Self::Str(value) => value.clone(),
            Self::Unit => String::new(),
        }
    }
}

// Preserve non-local control flow through expression evaluation.
macro_rules! value_or_return {
    ($flow:expr) => {
        match $flow? {
            Flow::Value(value) => value,
            flow => return Ok(flow),
        }
    };
}

#[derive(Debug)]
struct Binding<'src> {
    name: &'src str,
    value: Value,
    is_mut: bool,
    shadowed: Option<usize>,
}

#[derive(Default)]
struct Env<'src> {
    bindings: Vec<Binding<'src>>,
    scope_start: usize,
    // Small functions scan a few contiguous locals. Keep lookups bounded for wide frames.
    by_name: Option<HashMap<&'src str, usize>>,
    loop_depth: usize,
}

impl<'src> Env<'src> {
    const INDEX_THRESHOLD: usize = 16;

    fn enter_scope(&mut self) -> usize {
        std::mem::replace(&mut self.scope_start, self.bindings.len())
    }

    fn leave_scope(&mut self, outer_start: usize) {
        if let Some(index) = &mut self.by_name {
            for binding in self.bindings.drain(self.scope_start..).rev() {
                if let Some(previous) = binding.shadowed {
                    index.insert(binding.name, previous);
                } else {
                    index.remove(binding.name);
                }
            }
        } else {
            self.bindings.truncate(self.scope_start);
        }
        self.scope_start = outer_start;
    }

    fn slot(&self, name: &str) -> Option<usize> {
        match &self.by_name {
            Some(index) => index.get(name).copied(),
            None => self.bindings.iter().rposition(|binding| binding.name == name),
        }
    }

    fn define(&mut self, name: &'src str, value: Value, is_mut: bool) {
        let shadowed = self.slot(name);
        if let Some(existing) = shadowed.filter(|&slot| slot >= self.scope_start) {
            let binding = &mut self.bindings[existing];
            binding.value = value;
            binding.is_mut = is_mut;
            return;
        }
        let slot = self.bindings.len();
        self.bindings.push(Binding { name, value, is_mut, shadowed });
        if let Some(index) = &mut self.by_name {
            index.insert(name, slot);
        } else if self.bindings.len() == Self::INDEX_THRESHOLD {
            let mut index = HashMap::with_capacity(self.bindings.len());
            for (i, binding) in self.bindings.iter().enumerate() {
                index.insert(binding.name, i);
            }
            self.by_name = Some(index);
        }
    }

    fn get(&self, name: &str) -> Option<&Value> {
        self.slot(name).map(|i| &self.bindings[i].value)
    }
}

pub const DEFAULT_MAX_STEPS: u64 = 1_000_000;
const MAX_CALL_DEPTH: usize = 64;

struct Interpreter<'a> {
    output: RefCell<Box<dyn Write + 'a>>,
    functions: HashMap<&'a str, &'a FnDef>,
    steps_left: Cell<u64>,
    call_depth: Cell<usize>,
}

#[derive(Debug)]
enum Flow {
    Value(Value),
    Return(Value),
    Break(Option<Value>),
    Continue,
}

impl<'a> Interpreter<'a> {
    fn new(file: &'a blyx_ast::BlyxFile) -> Self {
        let mut functions = HashMap::new();
        for item in &file.items {
            match item {
                Item::Fn(function) | Item::Function(function) => {
                    functions.insert(function.name.as_str(), function);
                }
                _ => {}
            }
        }
        Self {
            output: RefCell::new(Box::new(std::io::stdout())),
            functions,
            steps_left: Cell::new(DEFAULT_MAX_STEPS),
            call_depth: Cell::new(0),
        }
    }

    fn print(&self, text: &str, newline: bool) -> Result<(), String> {
        let mut writer = self.output.borrow_mut();
        writer
            .write_all(text.as_bytes())
            .and_then(|()| if newline { writer.write_all(b"\n") } else { Ok(()) })
            .map_err(|e| format!("printing failed: {e}"))
    }

    fn spend(&self, count: u64) -> Result<(), String> {
        self.steps_left.set(self.steps_left.get().checked_sub(count).ok_or(
            "execution step limit exceeded; use --max-steps <positive integer> for a larger budget",
        )?);
        Ok(())
    }

    fn tick(&self) -> Result<(), String> {
        self.spend(1)
    }

    fn run_main(&self) -> Result<Value, String> {
        let main = self
            .functions
            .get("main")
            .ok_or_else(|| "entry function 'main' was not found".to_string())?;
        if !main.params.is_empty() {
            return Err("main() must not require parameters".to_string());
        }
        self.call_function(main, &mut Env::default())
    }

    fn call_function(&self, function: &'a FnDef, frame: &mut Env<'a>) -> Result<Value, String> {
        if self.call_depth.get() >= MAX_CALL_DEPTH {
            return Err(format!("function call depth limit ({MAX_CALL_DEPTH}) exceeded"));
        }
        self.call_depth.set(self.call_depth.get() + 1);
        let result = self.eval_block(&function.body, frame);
        self.call_depth.set(self.call_depth.get() - 1);
        match result? {
            Flow::Value(value) | Flow::Return(value) => Ok(value),
            Flow::Break(_) | Flow::Continue => {
                Err("loop control cannot cross a function boundary".into())
            }
        }
    }

    fn eval_block(&self, block: &'a Block, env: &mut Env<'a>) -> Result<Flow, String> {
        self.tick()?;
        let outer_start = env.enter_scope();
        let result = (|| {
            let mut last = Value::Unit;
            for stmt in &block.stmts {
                match self.eval_stmt(stmt, env)? {
                    Flow::Value(value) => last = value,
                    flow => return Ok(flow),
                }
            }
            Ok(Flow::Value(last))
        })();
        // Pop on success, return, break, continue and runtime errors alike.
        env.leave_scope(outer_start);
        result
    }

    fn eval_loop(
        &self,
        condition: Option<&'a Expr>,
        body: &'a Block,
        env: &mut Env<'a>,
    ) -> Result<Flow, String> {
        env.loop_depth += 1;
        let result = (|| {
            loop {
                self.tick()?;
                if let Some(condition) = condition {
                    match self.eval_expr(condition, env)? {
                        Flow::Value(value) => {
                            if !value.as_bool()? {
                                return Ok(Flow::Value(Value::Unit));
                            }
                        }
                        Flow::Return(value) => return Ok(Flow::Return(value)),
                        Flow::Break(None) => return Ok(Flow::Value(Value::Unit)),
                        Flow::Break(Some(_)) => {
                            return Err(
                                "break with a value is only supported in loop, not while".into()
                            );
                        }
                        Flow::Continue => continue,
                    }
                }
                match self.eval_block(body, env)? {
                    Flow::Value(_) | Flow::Continue => {}
                    Flow::Return(value) => return Ok(Flow::Return(value)),
                    Flow::Break(value) => {
                        if condition.is_some() && value.is_some() {
                            return Err(
                                "break with a value is only supported in loop, not while".into()
                            );
                        }
                        return Ok(Flow::Value(value.unwrap_or(Value::Unit)));
                    }
                }
            }
        })();
        env.loop_depth -= 1;
        result
    }

    fn eval_stmt(&self, stmt: &'a Stmt, env: &mut Env<'a>) -> Result<Flow, String> {
        match stmt {
            Stmt::Let { name, is_mut, value, .. } => {
                let value = match value {
                    Some(expr) => value_or_return!(self.eval_expr(expr, env)),
                    None => return Err(format!("variable '{name}' requires an initializer")),
                };
                env.define(name, value, *is_mut);
                Ok(Flow::Value(Value::Unit))
            }
            Stmt::Expr(expr) => self.eval_expr(expr, env),
            Stmt::Semi(expr) => {
                value_or_return!(self.eval_expr(expr, env));
                Ok(Flow::Value(Value::Unit))
            }
            Stmt::Return(expr, _) => {
                let value = match expr {
                    Some(expr) => value_or_return!(self.eval_expr(expr, env)),
                    None => Value::Unit,
                };
                Ok(Flow::Return(value))
            }
            Stmt::Break(value, _) => {
                if env.loop_depth == 0 {
                    return Err("break outside a loop".into());
                }
                let value = match value {
                    Some(expr) => Some(value_or_return!(self.eval_expr(expr, env))),
                    None => None,
                };
                Ok(Flow::Break(value))
            }
            Stmt::Continue(_) => {
                if env.loop_depth == 0 {
                    return Err("continue outside a loop".into());
                }
                Ok(Flow::Continue)
            }
            Stmt::Item(_) => {
                Err("nested item execution is not supported by the alpha interpreter yet"
                    .to_string())
            }
        }
    }

    fn eval_expr(&self, expr: &'a Expr, env: &mut Env<'a>) -> Result<Flow, String> {
        self.tick()?;
        match expr {
            Expr::While { cond, body, .. } => self.eval_loop(Some(cond), body, env),
            Expr::Loop { body, label: None, .. } => self.eval_loop(None, body, env),
            Expr::Assign { target, value, .. } | Expr::AssignOp { target, value, .. } => {
                let Expr::Ident(name, _) = target.as_ref() else {
                    return Err("assignment target must be a variable".into());
                };
                // A nested RHS block can push and pop locals, but the enclosing slot stays put.
                let slot = env.slot(name).ok_or_else(|| format!("unknown variable '{name}'"))?;
                let binding = &env.bindings[slot];
                if !binding.is_mut {
                    return Err(format!(
                        "cannot assign to immutable variable '{name}'; use let mut"
                    ));
                }
                // Read compound-assignment LHS before evaluating its RHS (left-to-right).
                let compound = match expr {
                    Expr::AssignOp { op, .. } => Some((*op, binding.value.clone())),
                    _ => None,
                };
                let mut value = value_or_return!(self.eval_expr(value, env));
                if let Some((op, previous)) = compound {
                    value = self.binary(op, previous, value)?;
                }
                let binding = &mut env.bindings[slot];
                if std::mem::discriminant(&binding.value) != std::mem::discriminant(&value) {
                    return Err(format!("assignment to '{name}' cannot change its value type"));
                }
                binding.value = value;
                Ok(Flow::Value(Value::Unit))
            }
            Expr::ArrayLit(items, _) => {
                let mut numbers = Vec::with_capacity(items.len());
                for item in items {
                    numbers.push(value_or_return!(self.eval_expr(item, env)).number()?);
                }
                Ok(Flow::Value(Value::Vector(numbers.into())))
            }
            Expr::Literal(lit, _) => Ok(Flow::Value(match lit {
                Lit::Int(value) => Value::Int(
                    i64::try_from(*value).map_err(|_| "integer literal exceeds i64 range")?,
                ),
                Lit::Float(value) => Value::Float(*value),
                Lit::String(value) => Value::Str(value.clone()),
                Lit::Char(value) => Value::Str(value.to_string()),
                Lit::Bool(value) => Value::Bool(*value),
            })),
            Expr::Ident(name, _) => env
                .get(name)
                .cloned()
                .map(Flow::Value)
                .ok_or_else(|| format!("unknown variable '{name}'")),
            Expr::Binary(op, left, right, _) => {
                let left = value_or_return!(self.eval_expr(left, env));
                if matches!(op, BinOp::And) && !left.as_bool()? {
                    return Ok(Flow::Value(Value::Bool(false)));
                }
                if matches!(op, BinOp::Or) && left.as_bool()? {
                    return Ok(Flow::Value(Value::Bool(true)));
                }
                let right = value_or_return!(self.eval_expr(right, env));
                Ok(Flow::Value(self.binary(*op, left, right)?))
            }
            Expr::Call(callee, args, _) => {
                let name = match callee.as_ref() {
                    Expr::Ident(name, _) => name,
                    Expr::Path { segments, .. } if segments.len() == 1 => &segments[0],
                    _ => {
                        return Err(
                            "only direct function calls are supported by the alpha interpreter"
                                .to_string(),
                        );
                    }
                };
                if name == "print!" || name == "println!" {
                    if args.len() > 1 {
                        return Err("print macros currently accept zero or one expression".into());
                    }
                    let output = match args.first() {
                        Some(arg) => value_or_return!(self.eval_expr(arg, env)).display(),
                        None => String::new(),
                    };
                    self.print(&output, name == "println!")?;
                    return Ok(Flow::Value(Value::Unit));
                }
                if let Some(function) = self.functions.get(name.as_str()) {
                    let mut frame = Env::default();
                    for (i, arg) in args.iter().enumerate() {
                        let value = value_or_return!(self.eval_expr(arg, env));
                        if let Some(param) = function.params.get(i) {
                            frame.define(&param.name, value, false);
                        }
                    }
                    // Arguments run in the caller, left to right, even when the arity is wrong.
                    if args.len() != function.params.len() {
                        return Err(format!(
                            "function '{name}' expected {} argument(s), got {}",
                            function.params.len(),
                            args.len()
                        ));
                    }
                    return self.call_function(function, &mut frame).map(Flow::Value);
                }
                if !matches!(
                    name.as_str(),
                    "dot" | "len" | "at" | "sum" | "squared_distance" | "cosine_similarity"
                ) {
                    return Err(format!("unknown function '{name}'"));
                }
                // These built-ins take one or two arguments. Keep the values on the stack.
                match args.as_slice() {
                    [arg] => {
                        let v = value_or_return!(self.eval_expr(arg, env));
                        return self.vector_call(name, &[v]).map(Flow::Value);
                    }
                    [left, right] => {
                        let a = value_or_return!(self.eval_expr(left, env));
                        let b = value_or_return!(self.eval_expr(right, env));
                        return self.vector_call(name, &[a, b]).map(Flow::Value);
                    }
                    _ => {}
                }
                let mut values = Vec::with_capacity(args.len());
                for arg in args {
                    values.push(value_or_return!(self.eval_expr(arg, env)));
                }
                self.vector_call(name, &values).map(Flow::Value)
            }
            Expr::If { cond, then_branch, else_branch, .. } => {
                let condition = value_or_return!(self.eval_expr(cond, env)).as_bool()?;
                if condition {
                    self.eval_block(then_branch, env)
                } else if let Some(else_expr) = else_branch {
                    self.eval_expr(else_expr, env)
                } else {
                    Ok(Flow::Value(Value::Unit))
                }
            }
            Expr::Block(block) => self.eval_block(block, env),
            Expr::MacroCall { name, args, .. } => {
                if name != "println" && name != "print" {
                    return Err(format!(
                        "macro '{name}!' is not supported by the alpha interpreter"
                    ));
                }
                let output = self.eval_macro_args(args, env)?;
                self.print(&output, name == "println")?;
                Ok(Flow::Value(Value::Unit))
            }
            Expr::Neg(inner, _) => {
                if matches!(inner.as_ref(), Expr::Literal(Lit::Int(value), _) if *value == (1u64 << 63))
                {
                    return Ok(Flow::Value(Value::Int(i64::MIN)));
                }
                Ok(Flow::Value(value_or_return!(self.eval_expr(inner, env)).negate()?))
            }
            Expr::Unary(op, inner, _) => {
                let value = value_or_return!(self.eval_expr(inner, env));
                match op {
                    blyx_ast::UnOp::Neg => Ok(Flow::Value(value.negate()?)),
                    blyx_ast::UnOp::Not => Ok(Flow::Value(Value::Bool(!value.as_bool()?))),
                    _ => Err("references/dereferences are not supported by the alpha interpreter"
                        .to_string()),
                }
            }
            _ => Err(format!("expression kind {expr:?} is not supported by the alpha interpreter")),
        }
    }

    fn vector_call(&self, name: &str, args: &[Value]) -> Result<Value, String> {
        match (name, args) {
            ("len", [Value::Vector(v)]) => Ok(Value::Int(v.len() as i64)),
            ("at", [Value::Vector(v), Value::Int(i)]) => usize::try_from(*i)
                .ok()
                .and_then(|index| v.get(index))
                .copied()
                .map(Value::Float)
                .ok_or_else(|| format!("index {i} out of bounds for vector of length {}", v.len())),
            ("sum", [Value::Vector(v)]) => {
                self.spend(v.len() as u64)?;
                Ok(Value::Float(v.iter().sum()))
            }
            ("cosine_similarity", [Value::Vector(a), Value::Vector(b)]) => {
                if a.len() == b.len() {
                    self.spend(2 * a.len() as u64)?;
                }
                Ok(Value::Float(vector_math::scaled_cosine(a, b)?))
            }
            ("squared_distance", [Value::Vector(a), Value::Vector(b)]) => {
                if a.len() != b.len() {
                    return Err("squared_distance requires vectors of equal length".into());
                }
                self.spend(a.len() as u64)?;
                Ok(Value::Float(a.iter().zip(b.iter()).fold(0.0, |total, (x, y)| {
                    let delta = x - y;
                    total + delta * delta
                })))
            }
            ("dot", [Value::Vector(a), Value::Vector(b)]) => {
                if a.len() != b.len() {
                    return Err("dot requires vectors of equal length".into());
                }
                self.spend(a.len() as u64)?;
                Ok(Value::Float(a.iter().zip(b.iter()).map(|(x, y)| x * y).sum()))
            }
            _ => Err(format!("invalid arguments to vector function '{name}'")),
        }
    }

    fn binary(&self, op: BinOp, left: Value, right: Value) -> Result<Value, String> {
        if matches!(left, Value::Float(_)) || matches!(right, Value::Float(_)) {
            if matches!(left, Value::Int(_) | Value::Float(_))
                && matches!(right, Value::Int(_) | Value::Float(_))
            {
                let a = left.number()?;
                let b = right.number()?;
                return Ok(match op {
                    BinOp::Add => Value::Float(a + b),
                    BinOp::Sub => Value::Float(a - b),
                    BinOp::Mul => Value::Float(a * b),
                    BinOp::Div => Value::Float(a / b),
                    BinOp::Rem => Value::Float(a % b),
                    BinOp::Lt => Value::Bool(a < b),
                    BinOp::Gt => Value::Bool(a > b),
                    BinOp::Le => Value::Bool(a <= b),
                    BinOp::Ge => Value::Bool(a >= b),
                    BinOp::Eq => Value::Bool(a == b),
                    BinOp::Ne => Value::Bool(a != b),
                    _ => return Err("unsupported floating-point operator".into()),
                });
            }
        }
        match op {
            BinOp::Add => Ok(Value::Int(
                left.as_int()?
                    .checked_add(right.as_int()?)
                    .ok_or("integer overflow or division by zero")?,
            )),
            BinOp::Sub => Ok(Value::Int(
                left.as_int()?
                    .checked_sub(right.as_int()?)
                    .ok_or("integer overflow or division by zero")?,
            )),
            BinOp::Mul => Ok(Value::Int(
                left.as_int()?
                    .checked_mul(right.as_int()?)
                    .ok_or("integer overflow or division by zero")?,
            )),
            BinOp::Div => Ok(Value::Int(
                left.as_int()?
                    .checked_div(right.as_int()?)
                    .ok_or("integer overflow or division by zero")?,
            )),
            BinOp::Rem => Ok(Value::Int(
                left.as_int()?
                    .checked_rem(right.as_int()?)
                    .ok_or("integer overflow or division by zero")?,
            )),
            BinOp::Eq => Ok(Value::Bool(left == right)),
            BinOp::Ne => Ok(Value::Bool(left != right)),
            BinOp::Lt => Ok(Value::Bool(left.as_int()? < right.as_int()?)),
            BinOp::Gt => Ok(Value::Bool(left.as_int()? > right.as_int()?)),
            BinOp::Le => Ok(Value::Bool(left.as_int()? <= right.as_int()?)),
            BinOp::Ge => Ok(Value::Bool(left.as_int()? >= right.as_int()?)),
            BinOp::And => Ok(Value::Bool(left.as_bool()? && right.as_bool()?)),
            BinOp::Or => Ok(Value::Bool(left.as_bool()? || right.as_bool()?)),
            _ => Err(format!("binary operator {op:?} is not supported by the alpha interpreter")),
        }
    }

    fn eval_macro_args(&self, raw: &str, env: &mut Env) -> Result<String, String> {
        let raw = raw.trim();
        if raw.is_empty() {
            return Ok(String::new());
        }
        if raw.starts_with('"') && raw.ends_with('"') && raw.len() >= 2 {
            return Ok(raw[1..raw.len() - 1].replace("\\\"", "\""));
        }
        let expr = raw.trim_end_matches(';').trim();
        match self.eval_simple_text_expr(expr, env)? {
            Value::Str(value) => Ok(value),
            value => Ok(value.display()),
        }
    }

    fn eval_simple_text_expr(&self, text: &str, env: &mut Env) -> Result<Value, String> {
        if text.starts_with('"') && text.ends_with('"') && text.len() >= 2 {
            return Ok(Value::Str(text[1..text.len() - 1].replace("\\\"", "\"")));
        }
        if let Ok(value) = text.parse::<i64>() {
            return Ok(Value::Int(value));
        }
        if text == "true" {
            return Ok(Value::Bool(true));
        }
        if text == "false" {
            return Ok(Value::Bool(false));
        }
        env.get(text).cloned().ok_or_else(|| format!("unknown value '{text}' in print macro"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(source: &str) -> Result<Value, String> {
        let mut parser = BlyxParser::new(source);
        let file = parser.parse_file("test.blyx");
        assert!(!parser.has_errors(), "{:?}", parser.errors());
        Interpreter::new(&file).run_main()
    }

    #[test]
    fn executes_bindings_and_recursive_functions() {
        assert_eq!(run("fn fib(n: i64) { if n < 2 { return n; } return fib(n - 1) + fib(n - 2); } fn main() { let answer = fib(10); return answer; }").unwrap(), Value::Int(55));
    }

    #[test]
    fn arguments_use_the_caller_frame_and_run_before_arity_errors() {
        let source = "fn pair(x: i64, y: i64) { x * 10 + y }
            fn main() { let mut x = 0; pair({ x += 1; x }, { x += 3; x }) }";
        assert_eq!(run(source).unwrap(), Value::Int(14));
        assert_eq!(run("fn f() {} fn main() { f({ return 7; }) }").unwrap(), Value::Int(7));
        assert!(run("fn f() {} fn main() { f(1 / 0) }").unwrap_err().contains("division by zero"));
        assert_eq!(
            run("fn f(x: i64) {} fn main() { f() }").unwrap_err(),
            "function 'f' expected 1 argument(s), got 0"
        );
    }

    #[test]
    fn short_circuits_boolean_expressions() {
        assert_eq!(run("fn main() { return false && (1 / 0 == 0); }").unwrap(), Value::Bool(false));
        assert_eq!(run("fn main() { return true || missing(); }").unwrap(), Value::Bool(true));
        assert!(run("fn main() { return true && 1; }").is_err());
    }

    #[test]
    fn arithmetic_errors_do_not_panic() {
        for expression in [
            "1 / 0",
            "1 % 0",
            "9223372036854775807 + 1",
            "9223372036854775807 * 2",
            "(-9223372036854775807 - 1) / -1",
            "-(-9223372036854775807 - 1)",
        ] {
            assert!(run(&format!("fn main() {{ return {expression}; }}")).is_err(), "{expression}");
        }
    }

    #[test]
    fn block_bindings_do_not_leak() {
        assert_eq!(
            run("fn main() { let x = 7; if true { let x = 9; } return x; }").unwrap(),
            Value::Int(7)
        );
        assert!(run("fn main() { if true { let hidden = 9; } return hidden; }").is_err());
    }

    #[test]
    fn nested_returns_escape_expressions() {
        for source in [
            "fn main() { let x = { return 42; }; return 0; }",
            "fn main() { return 1 + { return 42; }; }",
            "fn identity(x: i64) { return x; } fn main() { identity({ return 42; }); return 0; }",
        ] {
            assert_eq!(run(source).unwrap(), Value::Int(42));
        }
    }

    #[test]
    fn print_macros_evaluate_expressions() {
        assert_eq!(run("fn main() { println!(\"Hello, Blyx!\"); println!(1 + 2); print!(true); println!(); }").unwrap(), Value::Unit);
        assert!(run("fn main() { println!(missing); }").is_err());
        assert!(run("fn main() { println!(1, 2); }").is_err());
    }
}

#[cfg(test)]
mod control_flow_tests {
    use super::*;

    fn execute(source: &str, budget: u64) -> Result<Value, String> {
        let mut parser = BlyxParser::new(source);
        let file = parser.parse_file("control-flow.blyx");
        assert!(!parser.has_errors(), "{:?}", parser.errors());
        let interpreter = Interpreter::new(&file);
        interpreter.steps_left.set(budget);
        interpreter.run_main()
    }

    fn run(source: &str) -> Result<Value, String> {
        execute(source, DEFAULT_MAX_STEPS)
    }

    #[test]
    fn while_updates_outer_bindings() {
        assert_eq!(run("fn main() { let mut n = 0; let mut sum = 0; while n < 10 { n += 1; sum += n; } sum }").unwrap(), Value::Int(55));
    }

    #[test]
    fn assignment_precedence_and_compound_operations() {
        assert_eq!(
            run("fn main() { let mut n = 0; n = 2 + 3 * 4; n -= 2; n *= 3; n /= 4; n %= 5; n }")
                .unwrap(),
            Value::Int(4)
        );
        assert_eq!(
            run("fn main() { let mut n = 2; n += { n = 10; 3 }; n }").unwrap(),
            Value::Int(5)
        );
    }

    #[test]
    fn mutation_respects_shadowing_and_block_lifetime() {
        assert_eq!(
            run("fn main() { let mut x = 1; { x = 2; let mut x = 8; x += 1; } x }").unwrap(),
            Value::Int(2)
        );
        assert!(
            run("fn main() { let mut x = 1; { let x = 2; x = 3; } }")
                .unwrap_err()
                .contains("immutable")
        );
        assert!(
            run("fn main() { loop { let local = 1; break; } local }")
                .unwrap_err()
                .contains("unknown variable")
        );
    }

    #[test]
    fn wide_frames_restore_names_shadowed_before_and_after_indexing() {
        let locals: String = (0..32).map(|i| format!("let local_{i} = {i};\n")).collect();
        // The first inner x is defined before promotion. The innermost x and the
        // same-scope redeclaration of x are defined after it. Exercise RHS evaluation,
        // early loop exits, outer mutability and reuse of the loop frame on the next turn.
        let source = format!(
            "fn main() {{
                let mut x = 1;
                let mut i = 0;
                while i < 3 {{
                    i += 1;
                    x += {{
                        let x = 10;
                        {locals}
                        let mut x = x + local_1;
                        {{ let x = 99; }}
                        x += 1;
                        x
                    }};
                    if i < 3 {{ continue; }}
                    break;
                }}
                x
            }}"
        );
        assert_eq!(run(&source).unwrap(), Value::Int(37));
        let escaped = format!("fn main() {{ {{ {locals} }} local_31 }}");
        assert!(run(&escaped).unwrap_err().contains("unknown variable 'local_31'"));
    }

    #[test]
    fn invalid_assignments_are_errors() {
        for (source, message) in [
            ("fn main() { let x = 1; x = 2; }", "immutable"),
            ("fn main() { x = 2; }", "unknown variable"),
            ("fn main() { let mut x = 1; x = true; }", "value type"),
            ("fn main() { let mut x: i64; x = 1; }", "initializer"),
            ("fn main() { let mut x = 1; x /= 0; }", "division by zero"),
            ("fn main() { let mut x = 9223372036854775807; x += 1; }", "overflow"),
        ] {
            assert!(run(source).unwrap_err().contains(message), "{source}");
        }
    }

    #[test]
    fn continue_and_break_target_innermost_loop() {
        assert_eq!(run("fn main() { let mut i = 0; let mut sum = 0; while i < 10 { i += 1; if i % 2 == 0 { continue; } if i > 7 { break; } sum += i; } sum }").unwrap(), Value::Int(16));
        assert_eq!(run("fn main() { let mut i = 0; let mut count = 0; while i < 3 { i += 1; loop { count += 1; break; } } count }").unwrap(), Value::Int(3));
    }

    #[test]
    fn loop_returns_break_value_and_while_returns_unit() {
        assert_eq!(
            run("fn main() { let answer = loop { break 42; }; answer }").unwrap(),
            Value::Int(42)
        );
        assert_eq!(run("fn main() { while false { missing(); } }").unwrap(), Value::Unit);
        assert!(
            run("fn main() { while true { break 1; } }")
                .unwrap_err()
                .contains("only supported in loop")
        );
        assert!(run("fn main() { while 1 {} }").unwrap_err().contains("boolean"));
    }

    #[test]
    fn control_flow_propagates_through_nested_expressions() {
        assert_eq!(run("fn main() { loop { let x = { break 42; }; } }").unwrap(), Value::Int(42));
        assert_eq!(run("fn main() { loop { while true { return 7; } } }").unwrap(), Value::Int(7));
        assert_eq!(run("fn main() { let mut i = 0; loop { i += 1; if i < 3 { let x = { continue; }; } break i; } }").unwrap(), Value::Int(3));
    }

    #[test]
    fn loop_control_cannot_escape_a_function() {
        for source in [
            "fn main() { break; }",
            "fn main() { continue; }",
            "fn helper() { break; } fn main() { loop { helper(); } }",
            "fn helper() { continue; } fn main() { loop { helper(); } }",
        ] {
            assert!(run(source).unwrap_err().contains("outside a loop"));
        }
    }

    #[test]
    fn semicolons_discard_values_but_not_control_flow() {
        assert_eq!(run("fn main() { 42 }").unwrap(), Value::Int(42));
        assert_eq!(run("fn main() { 42; }").unwrap(), Value::Unit);
        assert_eq!(run("fn main() { { return 42; }; }").unwrap(), Value::Int(42));
        assert_eq!(run("fn main() { let mut x = 0; x = 42 }").unwrap(), Value::Unit);
    }

    #[test]
    fn execution_budget_stops_empty_and_nonempty_infinite_loops() {
        for source in [
            "fn main() { loop {} }",
            "fn main() { while true { continue; } }",
            "fn main() { while { continue; } {} }",
        ] {
            assert!(execute(source, 50).unwrap_err().contains("step limit"));
        }
    }

    #[test]
    fn recursion_is_bounded_and_counters_are_restored() {
        assert!(
            run("fn recurse() { recurse() } fn main() { recurse() }")
                .unwrap_err()
                .contains("call depth")
        );
        let mut parser = BlyxParser::new("fn main() { loop { let local = 1; missing(); } }");
        let file = parser.parse_file("test.blyx");
        let interpreter = Interpreter::new(&file);
        let main = interpreter.functions["main"];
        let mut env = Env::default();
        assert!(interpreter.eval_block(&main.body, &mut env).is_err());
        assert_eq!(env.scope_start, 0);
        assert!(env.bindings.is_empty());
        assert_eq!(env.loop_depth, 0);
        assert!(interpreter.run_main().is_err());
        assert_eq!(interpreter.call_depth.get(), 0);
    }

    #[test]
    fn cosine_similarity_handles_scale_cancellation_and_invalid_inputs() {
        use super::vector_math::scaled_cosine;
        let subnormal = f64::from_bits(1);
        assert_eq!(scaled_cosine(&[subnormal], &[-f64::MAX]), Ok(-1.0));
        assert_eq!(scaled_cosine(&[f64::MAX, 0.0], &[0.0, subnormal]), Ok(0.0));
        let score = scaled_cosine(&[1.0, 1e-16, 1.0], &[1.0, 1.0, -1.0]).unwrap();
        assert!((score - 1e-16 / 6.0_f64.sqrt()).abs() < 1e-30);
        for source in ["cosine_similarity([], [])", "cosine_similarity([0], [1])"] {
            assert!(run(&format!("fn main() {{ {source} }}")).unwrap_err().contains("zero vector"));
        }
        assert!(scaled_cosine(&[1.0], &[]).unwrap_err().contains("equal length"));
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert!(scaled_cosine(&[bad], &[1.0]).unwrap_err().contains("finite"));
        }
    }

    #[test]
    fn squared_distance_handles_empty_and_signed_inputs() {
        assert_eq!(run("fn main() { squared_distance([], []) }").unwrap(), Value::Float(0.0));
        assert_eq!(
            run("fn main() { squared_distance([-1, 2], [2, -2]) }").unwrap(),
            Value::Float(25.0)
        );
        assert!(
            run("fn main() { squared_distance([0], []) }").unwrap_err().contains("equal length")
        );
        assert!(
            run("fn main() { squared_distance(1, 2) }").unwrap_err().contains("invalid arguments")
        );
    }

    #[test]
    fn signed_integer_boundaries_are_checked() {
        assert_eq!(run("fn main() { -9223372036854775808 }").unwrap(), Value::Int(i64::MIN));
        assert!(run("fn main() { 9223372036854775808 }").unwrap_err().contains("i64 range"));
        assert!(run("fn main() { -9223372036854775808 / -1 }").unwrap_err().contains("overflow"));
    }
}
