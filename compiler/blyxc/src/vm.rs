//! Bytecode compiler and flat-slot stack/register virtual machine for Blyx.
//!
//! Compiles `blyx_ast::BlyxFile` into compact bytecode with compile-time lexical
//! slot resolution, scope slot reuse, constant folding, compare-branch fusion,
//! and AVX2+FMA / 4-way unrolled SIMD numerical vector kernels.
//! Works identically on native targets and `wasm32-unknown-unknown`.

use crate::diagnostic_hints::{type_mismatch, unknown_name};
use blyx_ast::{
    BinOp, Block, BlyxFile, BlyxType, Expr, FnDef, Item, Lit, Pattern, Span, Stmt, UnOp,
};
use std::collections::HashMap;
use std::io::Write;
#[cfg(not(target_arch = "wasm32"))]
#[path = "vm_debug.rs"]
mod debug;
#[cfg(not(target_arch = "wasm32"))]
pub use debug::{DebugFrame, DebugVariable};
use std::rc::Rc;

pub const DEFAULT_MAX_STEPS: u64 = 1_000_000;
const MAX_CALL_DEPTH: usize = 64;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Int(i64),
    Float(f64),
    Vector(Rc<Vec<f64>>),
    Bool(bool),
    Str(Rc<String>),
    Unit,
}

impl Value {
    fn type_name(&self) -> &'static str {
        match self {
            Self::Int(_) => "i64",
            Self::Float(_) => "f64",
            Self::Vector(_) => "vector",
            Self::Bool(_) => "bool",
            Self::Str(_) => "str",
            Self::Unit => "()",
        }
    }

    fn invalid_numeric_pair(left: &Self, right: &Self) -> String {
        let invalid = if matches!(left, Self::Int(_) | Self::Float(_)) { right } else { left };
        type_mismatch("a number", invalid.type_name())
    }

    #[inline]
    fn number(&self) -> Result<f64, String> {
        match self {
            Self::Float(n) => Ok(*n),
            Self::Int(n) => Ok(*n as f64),
            _ => Err(type_mismatch("a number", self.type_name())),
        }
    }

    #[inline]
    fn negate(self) -> Result<Self, String> {
        match self {
            Self::Float(n) => Ok(Self::Float(-n)),
            Self::Int(n) => Ok(Self::Int(n.checked_neg().ok_or("integer overflow")?)),
            other => Err(type_mismatch("a number", other.type_name())),
        }
    }

    #[inline]
    fn as_int(&self) -> Result<i64, String> {
        match self {
            Self::Int(v) => Ok(*v),
            other => Err(type_mismatch("integer", other.type_name())),
        }
    }

    #[inline]
    fn as_bool(&self) -> Result<bool, String> {
        match self {
            Self::Bool(v) => Ok(*v),
            other => Err(type_mismatch("boolean", other.type_name())),
        }
    }

    fn write_display(&self, out: &mut dyn Write) -> Result<(), String> {
        let res = match self {
            Self::Int(v) => write!(out, "{v}"),
            Self::Bool(v) => write!(out, "{v}"),
            Self::Float(n) => write!(out, "{n}"),
            Self::Vector(v) => write!(out, "{v:?}"),
            Self::Str(s) => out.write_all(s.as_bytes()),
            Self::Unit => Ok(()),
        };
        res.map_err(|e| format!("printing failed: {e}"))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Builtin {
    Data(crate::std_primitives::Primitive),
    HostCall,
    ParallelSum,
    ParallelDot,
    Len,
    At,
    Sum,
    Dot,
    SquaredDistance,
    CosineSimilarity,
    VecNorm,
    VecAdd,
    VecSub,
    VecScale,
    ClockNs,
    SleepUs,
    DeadlineWait,
    Print,
    Println,
    Assert,
    AssertEq,
}

crate::diagnostic_hints::operation_names! {
    const BUILTIN_NAMES; fn named_builtin -> Builtin;
    "len" => Len, "at" => At, "sum" => Sum, "dot" => Dot,
    "parallel_sum" => ParallelSum, "parallel_dot" => ParallelDot, "host_call" => HostCall,
    "squared_distance" => SquaredDistance, "cosine_similarity" => CosineSimilarity,
    "vec_norm" => VecNorm, "vec_add" => VecAdd, "vec_sub" => VecSub, "vec_scale" => VecScale,
    "clock_ns" => ClockNs, "sleep_us" => SleepUs, "deadline_wait" => DeadlineWait,
}

#[derive(Debug, Clone, Copy)]
enum Op {
    #[cfg(not(target_arch = "wasm32"))]
    SourcePoint,
    ConstInt(i64),
    ConstFloat(f64),
    ConstBool(bool),
    ConstStr(u32),
    ConstUnit,

    LoadLocal(u32),
    /// Initialize or rebind a local slot (for `let` declarations).
    InitLocal(u32),
    /// Assign to an existing mutable local slot (enforces value-type stability).
    AssignLocal(u32),
    /// Fast path for `local += imm` / `local -= imm` on `i64`.
    AddLocalImm(u32, i64),
    /// Fast path for `local - imm` (pushes result).
    LoadLocalSubImm(u32, i64),
    /// Fast path for `local + imm` (pushes result).
    LoadLocalAddImm(u32, i64),
    /// Fused `if local < imm` branch (jumps to target if `!(local < imm)`).
    JumpIfLocalGeImm(u32, i64, u32),
    /// Fused `if local < other_local` branch (jumps if `!(a < b)`).
    JumpIfLocalGeLocal(u32, u32, u32),

    Pop,
    Dup,

    Add,
    Sub,
    Mul,
    Div,
    Rem,
    BitAnd,
    BitOr,
    BitXor,
    Shl,
    Shr,
    Eq,
    Ne,
    Lt,
    Gt,
    Le,
    Ge,
    Neg,
    Not,

    /// Unconditional jump to target instruction index.
    Jump(u32),
    /// Back-edge jump that charges 1 execution step before jumping.
    LoopJump(u32),
    /// Pops a bool and jumps if false.
    JumpIfFalse(u32),
    /// Peeks a bool; if false leaves it on stack and jumps, else pops it.
    JumpIfFalseKeep(u32),
    /// Peeks a bool; if true leaves it on stack and jumps, else pops it.
    JumpIfTrueKeep(u32),
    /// Pops a value and compares equality with top-of-stack without popping subject; jumps if unequal.
    MatchEqJumpIfFalse(u32),

    /// Saves current stack height into `slot` on loop entry.
    SaveSp(u32),
    /// Pops break value, truncates stack to saved `sp_slot`, pushes break value, jumps to target.
    UnwindBreak(u32, u32),
    /// Charges 1 step, truncates stack to saved `sp_slot`, jumps to target.
    UnwindContinue(u32, u32),

    /// Pops `end`, `start`; initializes `cursor` and `last` slots or jumps to `exit_pc` if empty.
    ForInit {
        cursor: u32,
        last: u32,
        inclusive: bool,
        exit_pc: u32,
    },
    /// Advances `cursor` if `cursor < last` and jumps to `body_pc`, charging 1 step.
    ForNext {
        cursor: u32,
        last: u32,
        body_pc: u32,
    },

    /// Builds a `Vector` from the top `count` stack values.
    BuildVector(u32),
    /// Direct function call by compiled function index.
    Call(u32, u32),
    /// Calls a built-in operation with `argc` arguments on the stack.
    Builtin(Builtin, u32),
    /// Returns the top-of-stack value from the current function.
    Return,
    /// Emits a lazy runtime error (only triggered if control reaches this instruction).
    Trap(u32),
}

struct CompiledFn {
    #[allow(dead_code)]
    name: String,
    #[cfg(not(target_arch = "wasm32"))]
    points: Vec<debug::SourcePoint>,
    arity: u32,
    max_locals: u32,
    code: Vec<Op>,
}

pub(crate) type FunctionNames = HashMap<String, (u32, usize)>;

#[derive(Debug, Clone, PartialEq)]
pub enum ConstValue {
    Int(i64),
    Float(f64),
    Bool(bool),
    Str(String),
}

pub type ConstNames = HashMap<String, ConstValue>;

fn eval_const_item(expr: &Expr, env: &ConstNames) -> Result<ConstValue, String> {
    match expr {
        Expr::Literal(Lit::Int(v), _) => i64::try_from(*v)
            .map(ConstValue::Int)
            .map_err(|_| "integer literal exceeds i64 range".into()),
        Expr::Literal(Lit::Float(f), _) => Ok(ConstValue::Float(*f)),
        Expr::Literal(Lit::Bool(b), _) => Ok(ConstValue::Bool(*b)),
        Expr::Literal(Lit::String(s), _) => Ok(ConstValue::Str(s.clone())),
        Expr::Literal(Lit::Char(c), _) => Ok(ConstValue::Str(c.to_string())),
        Expr::Ident(name, _) => env
            .get(name)
            .cloned()
            .ok_or_else(|| format!("unknown constant '{name}' in const expression")),
        Expr::Neg(inner, _) | Expr::Unary(UnOp::Neg, inner, _) => match inner.as_ref() {
            Expr::Literal(Lit::Int(v), _) if *v == (1u64 << 63) => Ok(ConstValue::Int(i64::MIN)),
            _ => match eval_const_item(inner, env)? {
                ConstValue::Int(n) => {
                    n.checked_neg().map(ConstValue::Int).ok_or_else(|| "integer overflow".into())
                }
                ConstValue::Float(f) => Ok(ConstValue::Float(-f)),
                _ => Err("cannot negate non-numeric constant".into()),
            },
        },
        Expr::Unary(UnOp::Not, inner, _) => match eval_const_item(inner, env)? {
            ConstValue::Bool(b) => Ok(ConstValue::Bool(!b)),
            _ => Err("logical not in const requires boolean".into()),
        },
        Expr::Binary(op, l, r, _) => {
            let lv = eval_const_item(l, env)?;
            let rv = eval_const_item(r, env)?;
            match (lv, rv) {
                (ConstValue::Int(a), ConstValue::Int(b)) => match op {
                    BinOp::Add => a
                        .checked_add(b)
                        .map(ConstValue::Int)
                        .ok_or_else(|| "integer overflow".into()),
                    BinOp::Sub => a
                        .checked_sub(b)
                        .map(ConstValue::Int)
                        .ok_or_else(|| "integer overflow".into()),
                    BinOp::Mul => a
                        .checked_mul(b)
                        .map(ConstValue::Int)
                        .ok_or_else(|| "integer overflow".into()),
                    BinOp::Div => {
                        if b == 0 {
                            Err("division by zero".into())
                        } else {
                            a.checked_div(b)
                                .map(ConstValue::Int)
                                .ok_or_else(|| "integer overflow".into())
                        }
                    }
                    BinOp::Rem => {
                        if b == 0 {
                            Err("remainder by zero".into())
                        } else {
                            a.checked_rem(b)
                                .map(ConstValue::Int)
                                .ok_or_else(|| "integer overflow".into())
                        }
                    }
                    BinOp::BitAnd => Ok(ConstValue::Int(a & b)),
                    BinOp::BitOr => Ok(ConstValue::Int(a | b)),
                    BinOp::BitXor => Ok(ConstValue::Int(a ^ b)),
                    BinOp::Shl => {
                        if (0..64).contains(&b) {
                            Ok(ConstValue::Int(a << b))
                        } else {
                            Err("shift count out of range (must be 0..=63)".into())
                        }
                    }
                    BinOp::Shr => {
                        if (0..64).contains(&b) {
                            Ok(ConstValue::Int(a >> b))
                        } else {
                            Err("shift count out of range (must be 0..=63)".into())
                        }
                    }
                    BinOp::Eq => Ok(ConstValue::Bool(a == b)),
                    BinOp::Ne => Ok(ConstValue::Bool(a != b)),
                    BinOp::Lt => Ok(ConstValue::Bool(a < b)),
                    BinOp::Le => Ok(ConstValue::Bool(a <= b)),
                    BinOp::Gt => Ok(ConstValue::Bool(a > b)),
                    BinOp::Ge => Ok(ConstValue::Bool(a >= b)),
                    _ => Err("unsupported integer operator in const expression".into()),
                },
                (ConstValue::Float(a), ConstValue::Float(b)) => match op {
                    BinOp::Add => Ok(ConstValue::Float(a + b)),
                    BinOp::Sub => Ok(ConstValue::Float(a - b)),
                    BinOp::Mul => Ok(ConstValue::Float(a * b)),
                    BinOp::Div => Ok(ConstValue::Float(a / b)),
                    BinOp::Rem => Ok(ConstValue::Float(a % b)),
                    BinOp::Eq => Ok(ConstValue::Bool(a == b)),
                    BinOp::Ne => Ok(ConstValue::Bool(a != b)),
                    BinOp::Lt => Ok(ConstValue::Bool(a < b)),
                    BinOp::Le => Ok(ConstValue::Bool(a <= b)),
                    BinOp::Gt => Ok(ConstValue::Bool(a > b)),
                    BinOp::Ge => Ok(ConstValue::Bool(a >= b)),
                    _ => Err("unsupported float operator in const expression".into()),
                },
                (ConstValue::Bool(a), ConstValue::Bool(b)) => match op {
                    BinOp::And => Ok(ConstValue::Bool(a && b)),
                    BinOp::Or => Ok(ConstValue::Bool(a || b)),
                    BinOp::Eq => Ok(ConstValue::Bool(a == b)),
                    BinOp::Ne => Ok(ConstValue::Bool(a != b)),
                    _ => Err("unsupported boolean operator in const expression".into()),
                },
                (ConstValue::Str(a), ConstValue::Str(b)) => match op {
                    BinOp::Eq => Ok(ConstValue::Bool(a == b)),
                    BinOp::Ne => Ok(ConstValue::Bool(a != b)),
                    _ => Err("unsupported string operator in const expression".into()),
                },
                _ => Err("type mismatch in const expression".into()),
            }
        }
        _ => Err("unsupported expression in const declaration".into()),
    }
}

pub fn collect_consts(file: &BlyxFile) -> Result<ConstNames, String> {
    let mut consts = ConstNames::new();
    for item in &file.items {
        if let Item::Const(c) = item {
            let value = eval_const_item(&c.value, &consts)?;
            let matches_type = match (&c.ty, &value) {
                (BlyxType::I64, ConstValue::Int(_)) => true,
                (BlyxType::F64, ConstValue::Float(_)) => true,
                (BlyxType::Bool, ConstValue::Bool(_)) => true,
                (BlyxType::Str | BlyxType::String, ConstValue::Str(_)) => true,
                _ => false,
            };
            if !matches_type {
                return Err(format!("constant '{}' value does not match declared type", c.name));
            }
            if consts.insert(c.name.clone(), value).is_some() {
                return Err(format!("duplicate constant '{}'", c.name));
            }
        }
    }
    Ok(consts)
}

pub struct CompiledProgram {
    functions: Vec<CompiledFn>,
    main_idx: Option<usize>,
    strings: Vec<Rc<String>>,
    errors: Vec<String>,
}

struct LocalSlot {
    name: String,
    slot: u32,
    is_mut: bool,
}

struct LoopContext {
    allow_break_value: bool,
    sp_slot: u32,
    continue_target: Option<u32>,
    continue_patches: Vec<usize>,
    break_patches: Vec<usize>,
}

struct FnCompiler<'a> {
    source_path: Option<&'a std::path::Path>,
    data_imports: crate::std_primitives::Imports,
    fn_map: &'a HashMap<String, (u32, usize)>,
    consts: &'a ConstNames,
    strings: &'a mut Vec<Rc<String>>,
    errors: &'a mut Vec<String>,
    code: Vec<Op>,
    scopes: Vec<Vec<LocalSlot>>,
    next_slot: u32,
    max_locals: u32,
    loops: Vec<LoopContext>,
    #[cfg(not(target_arch = "wasm32"))]
    points: Option<Vec<debug::SourcePoint>>,
}

impl<'a> FnCompiler<'a> {
    fn new(
        data_imports: crate::std_primitives::Imports,
        fn_map: &'a HashMap<String, (u32, usize)>,
        consts: &'a ConstNames,
        strings: &'a mut Vec<Rc<String>>,
        errors: &'a mut Vec<String>,
    ) -> Self {
        Self {
            source_path: None,
            data_imports,
            fn_map,
            consts,
            strings,
            errors,
            code: Vec::with_capacity(64),
            scopes: vec![Vec::new()],
            next_slot: 0,
            max_locals: 0,
            loops: Vec::new(),
            #[cfg(not(target_arch = "wasm32"))]
            points: None,
        }
    }

    fn intern_str(&mut self, s: &str) -> u32 {
        let idx = self.strings.len() as u32;
        self.strings.push(Rc::new(s.to_owned()));
        idx
    }

    fn intern_err(&mut self, msg: impl Into<String>) -> u32 {
        let idx = self.errors.len() as u32;
        self.errors.push(msg.into());
        idx
    }

    fn emit(&mut self, op: Op) -> usize {
        let idx = self.code.len();
        self.code.push(op);
        idx
    }

    fn emit_trap(&mut self, msg: impl Into<String>) {
        let idx = self.intern_err(msg);
        self.emit(Op::Trap(idx));
    }

    fn unresolved(&mut self, kind: &str, name: &str, span: Span) {
        let message = if kind == "function" {
            let visible = self
                .fn_map
                .keys()
                .map(String::as_str)
                .chain(BUILTIN_NAMES.iter().map(|(name, _)| *name))
                .chain(self.data_imports.visible_names())
                .chain(["print!", "println!", "assert!", "assert_eq!"]);
            unknown_name(kind, name, visible)
        } else {
            let visible = self
                .scopes
                .iter()
                .flatten()
                .map(|v| v.name.as_str())
                .chain(self.consts.keys().map(String::as_str));
            unknown_name(kind, name, visible)
        };
        if let Some(path) = self.source_path {
            self.emit_trap(format!("{}:{}:{}: {message}", path.display(), span.line, span.column));
        } else {
            self.emit_trap(message);
        }
    }

    fn patch_jump(&mut self, idx: usize, target: u32) {
        match &mut self.code[idx] {
            Op::Jump(t)
            | Op::LoopJump(t)
            | Op::JumpIfFalse(t)
            | Op::JumpIfFalseKeep(t)
            | Op::JumpIfTrueKeep(t)
            | Op::MatchEqJumpIfFalse(t)
            | Op::JumpIfLocalGeImm(_, _, t)
            | Op::JumpIfLocalGeLocal(_, _, t)
            | Op::UnwindBreak(_, t)
            | Op::UnwindContinue(_, t) => *t = target,
            Op::ForInit { exit_pc, .. } => *exit_pc = target,
            Op::ForNext { body_pc, .. } => *body_pc = target,
            other => panic!("cannot patch non-jump op {other:?}"),
        }
    }

    fn alloc_slot(&mut self) -> u32 {
        let slot = self.next_slot;
        self.next_slot += 1;
        if self.next_slot > self.max_locals {
            self.max_locals = self.next_slot;
        }
        slot
    }

    fn define_local(&mut self, name: String, is_mut: bool) -> u32 {
        let slot = self.alloc_slot();
        self.scopes.last_mut().expect("scope exists").push(LocalSlot { name, slot, is_mut });
        slot
    }

    fn resolve_local(&self, name: &str) -> Option<(u32, bool)> {
        for scope in self.scopes.iter().rev() {
            for local in scope.iter().rev() {
                if local.name == name {
                    return Some((local.slot, local.is_mut));
                }
            }
        }
        None
    }

    fn compile_block(&mut self, block: &Block) {
        let saved_slot = self.next_slot;
        self.scopes.push(Vec::new());
        if block.stmts.is_empty() {
            self.emit(Op::ConstUnit);
        } else {
            let last_idx = block.stmts.len() - 1;
            for (i, stmt) in block.stmts.iter().enumerate() {
                let keep_value = i == last_idx;
                self.compile_stmt(stmt, keep_value);
            }
        }
        self.scopes.pop();
        self.next_slot = saved_slot;
    }

    fn compile_stmt(&mut self, stmt: &Stmt, keep_value: bool) {
        #[cfg(not(target_arch = "wasm32"))]
        self.record_statement(stmt);
        match stmt {
            Stmt::Let { name, is_mut, value, .. } => {
                match value {
                    Some(expr) => {
                        self.compile_expr(expr);
                        let slot = self.define_local(name.clone(), *is_mut);
                        self.emit(Op::InitLocal(slot));
                    }
                    None => {
                        self.emit_trap(format!("variable '{name}' requires an initializer"));
                    }
                }
                if keep_value {
                    self.emit(Op::ConstUnit);
                }
            }
            Stmt::Expr(expr) => {
                self.compile_expr(expr);
                if !keep_value {
                    self.emit(Op::Pop);
                }
            }
            Stmt::Semi(expr) => {
                self.compile_expr(expr);
                self.emit(Op::Pop);
                if keep_value {
                    self.emit(Op::ConstUnit);
                }
            }
            Stmt::Return(opt_expr, _) => {
                match opt_expr {
                    Some(expr) => self.compile_expr(expr),
                    None => {
                        self.emit(Op::ConstUnit);
                    }
                }
                self.emit(Op::Return);
                if keep_value {
                    self.emit(Op::ConstUnit);
                }
            }
            Stmt::Break(opt_expr, _) => {
                if self.loops.is_empty() {
                    self.emit_trap("break outside a loop");
                    if keep_value {
                        self.emit(Op::ConstUnit);
                    }
                    return;
                }
                let (allow_val, sp_slot) = {
                    let ctx = self.loops.last().unwrap();
                    (ctx.allow_break_value, ctx.sp_slot)
                };
                if opt_expr.is_some() && !allow_val {
                    self.emit_trap("break with a value is only supported in loop, not while");
                    if keep_value {
                        self.emit(Op::ConstUnit);
                    }
                    return;
                }
                match opt_expr {
                    Some(expr) => self.compile_expr(expr),
                    None => {
                        self.emit(Op::ConstUnit);
                    }
                }
                let jump = self.emit(Op::UnwindBreak(sp_slot, 0));
                self.loops.last_mut().unwrap().break_patches.push(jump);
                if keep_value {
                    self.emit(Op::ConstUnit);
                }
            }
            Stmt::Continue(_) => {
                if self.loops.is_empty() {
                    self.emit_trap("continue outside a loop");
                    if keep_value {
                        self.emit(Op::ConstUnit);
                    }
                    return;
                }
                let (target, sp_slot) = {
                    let ctx = self.loops.last().unwrap();
                    (ctx.continue_target, ctx.sp_slot)
                };
                if let Some(t) = target {
                    self.emit(Op::UnwindContinue(sp_slot, t));
                } else {
                    let jump = self.emit(Op::UnwindContinue(sp_slot, 0));
                    self.loops.last_mut().unwrap().continue_patches.push(jump);
                }
                if keep_value {
                    self.emit(Op::ConstUnit);
                }
            }
            Stmt::Item(_) => {
                self.emit_trap(
                    "nested item execution is not supported by the alpha interpreter yet",
                );
                if keep_value {
                    self.emit(Op::ConstUnit);
                }
            }
        }
    }

    /// Try to evaluate a pure constant expression at compile time.
    fn eval_const(expr: &Expr) -> Option<ConstVal> {
        match expr {
            Expr::Literal(Lit::Int(v), _) => i64::try_from(*v).ok().map(ConstVal::Int),
            Expr::Literal(Lit::Float(f), _) => Some(ConstVal::Float(*f)),
            Expr::Literal(Lit::Bool(b), _) => Some(ConstVal::Bool(*b)),
            Expr::Neg(inner, _) => match inner.as_ref() {
                Expr::Literal(Lit::Int(v), _) if *v == (1u64 << 63) => {
                    Some(ConstVal::Int(i64::MIN))
                }
                _ => match Self::eval_const(inner)? {
                    ConstVal::Int(n) => n.checked_neg().map(ConstVal::Int),
                    ConstVal::Float(f) => Some(ConstVal::Float(-f)),
                    _ => None,
                },
            },
            Expr::Unary(UnOp::Not, inner, _) => match Self::eval_const(inner)? {
                ConstVal::Bool(b) => Some(ConstVal::Bool(!b)),
                _ => None,
            },
            Expr::Binary(op, l, r, _) => {
                let lv = Self::eval_const(l)?;
                let rv = Self::eval_const(r)?;
                match (lv, rv) {
                    (ConstVal::Int(a), ConstVal::Int(b)) => match op {
                        BinOp::Add => a.checked_add(b).map(ConstVal::Int),
                        BinOp::Sub => a.checked_sub(b).map(ConstVal::Int),
                        BinOp::Mul => a.checked_mul(b).map(ConstVal::Int),
                        BinOp::Div => a.checked_div(b).map(ConstVal::Int),
                        BinOp::Rem => a.checked_rem(b).map(ConstVal::Int),
                        BinOp::BitAnd => Some(ConstVal::Int(a & b)),
                        BinOp::BitOr => Some(ConstVal::Int(a | b)),
                        BinOp::BitXor => Some(ConstVal::Int(a ^ b)),
                        BinOp::Shl if (0..64).contains(&b) => Some(ConstVal::Int(a << b)),
                        BinOp::Shr if (0..64).contains(&b) => Some(ConstVal::Int(a >> b)),
                        BinOp::Eq => Some(ConstVal::Bool(a == b)),
                        BinOp::Ne => Some(ConstVal::Bool(a != b)),
                        BinOp::Lt => Some(ConstVal::Bool(a < b)),
                        BinOp::Le => Some(ConstVal::Bool(a <= b)),
                        BinOp::Gt => Some(ConstVal::Bool(a > b)),
                        BinOp::Ge => Some(ConstVal::Bool(a >= b)),
                        _ => None,
                    },
                    (ConstVal::Bool(a), ConstVal::Bool(b)) => match op {
                        BinOp::And => Some(ConstVal::Bool(a && b)),
                        BinOp::Or => Some(ConstVal::Bool(a || b)),
                        BinOp::Eq => Some(ConstVal::Bool(a == b)),
                        BinOp::Ne => Some(ConstVal::Bool(a != b)),
                        _ => None,
                    },
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// Emit fused conditional jump-if-false for common `<` comparisons.
    fn compile_cond_jump_if_false(&mut self, cond: &Expr) -> usize {
        if let Expr::Binary(BinOp::Lt, lhs, rhs, _) = cond {
            if let Expr::Ident(a_name, _) = lhs.as_ref() {
                if let Some((a_slot, _)) = self.resolve_local(a_name) {
                    if let Some(ConstVal::Int(imm)) = Self::eval_const(rhs) {
                        return self.emit(Op::JumpIfLocalGeImm(a_slot, imm, 0));
                    }
                    if let Expr::Ident(b_name, _) = rhs.as_ref() {
                        if let Some((b_slot, _)) = self.resolve_local(b_name) {
                            return self.emit(Op::JumpIfLocalGeLocal(a_slot, b_slot, 0));
                        }
                    }
                }
            }
        }
        self.compile_expr(cond);
        self.emit(Op::JumpIfFalse(0))
    }

    fn compile_expr(&mut self, expr: &Expr) {
        // Constant folding for safe pure literals / constant expressions
        if let Some(c) = Self::eval_const(expr) {
            match c {
                ConstVal::Int(n) => {
                    self.emit(Op::ConstInt(n));
                    return;
                }
                ConstVal::Float(f) => {
                    self.emit(Op::ConstFloat(f));
                    return;
                }
                ConstVal::Bool(b) => {
                    self.emit(Op::ConstBool(b));
                    return;
                }
            }
        }

        match expr {
            Expr::Literal(lit, _) => match lit {
                Lit::Int(v) => match i64::try_from(*v) {
                    Ok(n) => {
                        self.emit(Op::ConstInt(n));
                    }
                    Err(_) => self.emit_trap("integer literal exceeds i64 range"),
                },
                Lit::Float(f) => {
                    self.emit(Op::ConstFloat(*f));
                }
                Lit::Bool(b) => {
                    self.emit(Op::ConstBool(*b));
                }
                Lit::String(s) => {
                    let id = self.intern_str(s);
                    self.emit(Op::ConstStr(id));
                }
                Lit::Char(c) => {
                    let mut buf = [0u8; 4];
                    let id = self.intern_str(c.encode_utf8(&mut buf));
                    self.emit(Op::ConstStr(id));
                }
            },
            Expr::TupleLit(items, _) if items.is_empty() => {
                self.emit(Op::ConstUnit);
            }
            Expr::Ident(name, span) => match self.resolve_local(name) {
                Some((slot, _)) => {
                    self.emit(Op::LoadLocal(slot));
                }
                None => match self.consts.get(name) {
                    Some(ConstValue::Int(n)) => {
                        self.emit(Op::ConstInt(*n));
                    }
                    Some(ConstValue::Float(f)) => {
                        self.emit(Op::ConstFloat(*f));
                    }
                    Some(ConstValue::Bool(b)) => {
                        self.emit(Op::ConstBool(*b));
                    }
                    Some(ConstValue::Str(s)) => {
                        let id = self.intern_str(s);
                        self.emit(Op::ConstStr(id));
                    }
                    None => self.unresolved("variable", name, *span),
                },
            },
            Expr::ArrayLit(items, _) => {
                for item in items {
                    self.compile_expr(item);
                }
                self.emit(Op::BuildVector(items.len() as u32));
            }
            Expr::Neg(inner, _) => {
                if matches!(inner.as_ref(), Expr::Literal(Lit::Int(v), _) if *v == (1u64 << 63)) {
                    self.emit(Op::ConstInt(i64::MIN));
                    return;
                }
                self.compile_expr(inner);
                self.emit(Op::Neg);
            }
            Expr::Unary(op, inner, _) => {
                self.compile_expr(inner);
                match op {
                    UnOp::Neg => {
                        self.emit(Op::Neg);
                    }
                    UnOp::Not => {
                        self.emit(Op::Not);
                    }
                    _ => self.emit_trap(
                        "references/dereferences are not supported by the alpha interpreter",
                    ),
                }
            }
            Expr::Binary(BinOp::And, left, right, _) => {
                self.compile_expr(left);
                let skip = self.emit(Op::JumpIfFalseKeep(0));
                self.compile_expr(right);
                // Ensure RHS is bool even if not short-circuited: validate by Not+Not or keep check?
                // Wait: in original interpreter `true && 1` errors with "expected boolean"!
                // `JumpIfFalseKeep` validates LHS is bool, and we validate RHS is bool via BoolCheck:
                self.emit(Op::Not);
                self.emit(Op::Not);
                let end = self.code.len() as u32;
                self.patch_jump(skip, end);
            }
            Expr::Binary(BinOp::Or, left, right, _) => {
                self.compile_expr(left);
                let skip = self.emit(Op::JumpIfTrueKeep(0));
                self.compile_expr(right);
                self.emit(Op::Not);
                self.emit(Op::Not);
                let end = self.code.len() as u32;
                self.patch_jump(skip, end);
            }
            Expr::Binary(op, left, right, _) => {
                // Fast superinstructions for `local - imm` and `local + imm`
                if matches!(op, BinOp::Sub | BinOp::Add) {
                    if let Expr::Ident(name, _) = left.as_ref() {
                        if let Some((slot, _)) = self.resolve_local(name) {
                            if let Some(ConstVal::Int(imm)) = Self::eval_const(right) {
                                let ins = match op {
                                    BinOp::Sub => Op::LoadLocalSubImm(slot, imm),
                                    BinOp::Add => Op::LoadLocalAddImm(slot, imm),
                                    _ => unreachable!(),
                                };
                                self.emit(ins);
                                return;
                            }
                        }
                    }
                }
                self.compile_expr(left);
                self.compile_expr(right);
                let op_code = match op {
                    BinOp::Add => Op::Add,
                    BinOp::Sub => Op::Sub,
                    BinOp::Mul => Op::Mul,
                    BinOp::Div => Op::Div,
                    BinOp::Rem => Op::Rem,
                    BinOp::BitAnd => Op::BitAnd,
                    BinOp::BitOr => Op::BitOr,
                    BinOp::BitXor => Op::BitXor,
                    BinOp::Shl => Op::Shl,
                    BinOp::Shr => Op::Shr,
                    BinOp::Eq => Op::Eq,
                    BinOp::Ne => Op::Ne,
                    BinOp::Lt => Op::Lt,
                    BinOp::Gt => Op::Gt,
                    BinOp::Le => Op::Le,
                    BinOp::Ge => Op::Ge,
                    BinOp::And | BinOp::Or => unreachable!(),
                };
                self.emit(op_code);
            }
            Expr::Assign { target, value, .. } => {
                let Expr::Ident(name, span) = target.as_ref() else {
                    self.emit_trap("assignment target must be a variable");
                    return;
                };
                let Some((slot, is_mut)) = self.resolve_local(name) else {
                    if self.consts.contains_key(name) {
                        self.emit_trap(format!("cannot assign to constant '{name}'"));
                    } else {
                        self.unresolved("variable", name, *span);
                    }
                    return;
                };
                if !is_mut {
                    self.emit_trap(format!(
                        "cannot assign to immutable variable '{name}'; use let mut"
                    ));
                    return;
                }
                self.compile_expr(value);
                self.emit(Op::AssignLocal(slot));
                self.emit(Op::ConstUnit);
            }
            Expr::AssignOp { target, op, value, .. } => {
                let Expr::Ident(name, span) = target.as_ref() else {
                    self.emit_trap("assignment target must be a variable");
                    return;
                };
                let Some((slot, is_mut)) = self.resolve_local(name) else {
                    if self.consts.contains_key(name) {
                        self.emit_trap(format!("cannot assign to constant '{name}'"));
                    } else {
                        self.unresolved("variable", name, *span);
                    }
                    return;
                };
                if !is_mut {
                    self.emit_trap(format!(
                        "cannot assign to immutable variable '{name}'; use let mut"
                    ));
                    return;
                }
                // Fast superinstruction for `i += imm` / `i -= imm` when RHS is a pure int literal
                if matches!(op, BinOp::Add | BinOp::Sub) {
                    if let Some(ConstVal::Int(imm)) = Self::eval_const(value) {
                        if let Some(delta) =
                            if *op == BinOp::Add { Some(imm) } else { imm.checked_neg() }
                        {
                            self.emit(Op::AddLocalImm(slot, delta));
                            self.emit(Op::ConstUnit);
                            return;
                        }
                    }
                }
                // Preserve exact left-to-right semantics: load LHS BEFORE evaluating RHS!
                self.emit(Op::LoadLocal(slot));
                self.compile_expr(value);
                let op_code = match op {
                    BinOp::Add => Op::Add,
                    BinOp::Sub => Op::Sub,
                    BinOp::Mul => Op::Mul,
                    BinOp::Div => Op::Div,
                    BinOp::Rem => Op::Rem,
                    BinOp::BitAnd => Op::BitAnd,
                    BinOp::BitOr => Op::BitOr,
                    BinOp::BitXor => Op::BitXor,
                    BinOp::Shl => Op::Shl,
                    BinOp::Shr => Op::Shr,
                    other => {
                        self.emit_trap(format!(
                            "binary operator {other:?} is not supported by the alpha interpreter"
                        ));
                        return;
                    }
                };
                self.emit(op_code);
                self.emit(Op::AssignLocal(slot));
                self.emit(Op::ConstUnit);
            }
            Expr::Block(block) => self.compile_block(block),
            Expr::If { cond, then_branch, else_branch, .. } => {
                // Dead branch optimization for constant bools (`if false { ... }`)
                if let Some(ConstVal::Bool(b)) = Self::eval_const(cond) {
                    if b {
                        self.compile_block(then_branch);
                    } else if let Some(else_expr) = else_branch {
                        self.compile_expr(else_expr);
                    } else {
                        self.emit(Op::ConstUnit);
                    }
                    return;
                }
                let jump_else = self.compile_cond_jump_if_false(cond);
                self.compile_block(then_branch);
                let jump_end = self.emit(Op::Jump(0));
                let else_pc = self.code.len() as u32;
                self.patch_jump(jump_else, else_pc);
                if let Some(else_expr) = else_branch {
                    self.compile_expr(else_expr);
                } else {
                    self.emit(Op::ConstUnit);
                }
                let end_pc = self.code.len() as u32;
                self.patch_jump(jump_end, end_pc);
            }
            Expr::While { cond, body, .. } => {
                let saved_slot = self.next_slot;
                let sp_slot = self.alloc_slot();
                self.emit(Op::SaveSp(sp_slot));
                let loop_start = self.code.len() as u32;
                self.loops.push(LoopContext {
                    allow_break_value: false,
                    sp_slot,
                    continue_target: Some(loop_start),
                    continue_patches: Vec::new(),
                    break_patches: Vec::new(),
                });
                let jump_exit = self.compile_cond_jump_if_false(cond);
                self.compile_block(body);
                self.emit(Op::Pop);
                self.emit(Op::LoopJump(loop_start));
                let exit_unit_pc = self.code.len() as u32;
                self.patch_jump(jump_exit, exit_unit_pc);
                self.emit(Op::ConstUnit);
                let after_loop_pc = self.code.len() as u32;
                let ctx = self.loops.pop().unwrap();
                for bp in ctx.break_patches {
                    self.patch_jump(bp, after_loop_pc);
                }
                self.next_slot = saved_slot;
            }
            Expr::Loop { body, label: None, .. } => {
                let saved_slot = self.next_slot;
                let sp_slot = self.alloc_slot();
                self.emit(Op::SaveSp(sp_slot));
                let loop_start = self.code.len() as u32;
                self.loops.push(LoopContext {
                    allow_break_value: true,
                    sp_slot,
                    continue_target: Some(loop_start),
                    continue_patches: Vec::new(),
                    break_patches: Vec::new(),
                });
                self.compile_block(body);
                self.emit(Op::Pop);
                self.emit(Op::LoopJump(loop_start));
                let after_loop_pc = self.code.len() as u32;
                let ctx = self.loops.pop().unwrap();
                for bp in ctx.break_patches {
                    self.patch_jump(bp, after_loop_pc);
                }
                self.next_slot = saved_slot;
            }
            Expr::For { binding, start, end, inclusive, body, .. } => {
                let saved_slot = self.next_slot;
                self.scopes.push(Vec::new());
                let sp_slot = self.alloc_slot();
                self.emit(Op::SaveSp(sp_slot));
                self.compile_expr(start);
                self.compile_expr(end);
                let cursor = self.define_local(binding.clone(), false);
                let last = self.alloc_slot();
                let init_idx =
                    self.emit(Op::ForInit { cursor, last, inclusive: *inclusive, exit_pc: 0 });
                let body_pc = self.code.len() as u32;
                self.loops.push(LoopContext {
                    allow_break_value: false,
                    sp_slot,
                    continue_target: None,
                    continue_patches: Vec::new(),
                    break_patches: Vec::new(),
                });
                self.compile_block(body);
                self.emit(Op::Pop);
                let step_pc = self.code.len() as u32;
                self.emit(Op::ForNext { cursor, last, body_pc });
                let exit_unit_pc = self.code.len() as u32;
                self.patch_jump(init_idx, exit_unit_pc);
                self.emit(Op::ConstUnit);
                let after_loop_pc = self.code.len() as u32;
                let ctx = self.loops.pop().unwrap();
                for cp in ctx.continue_patches {
                    self.patch_jump(cp, step_pc);
                }
                for bp in ctx.break_patches {
                    self.patch_jump(bp, after_loop_pc);
                }
                self.scopes.pop();
                self.next_slot = saved_slot;
            }
            Expr::Match { expr: subject, arms, .. } => {
                self.compile_expr(subject);
                let mut end_jumps = Vec::with_capacity(arms.len());
                let mut has_wildcard = false;
                for arm in arms {
                    let saved_slot = self.next_slot;
                    self.scopes.push(Vec::new());
                    let mut miss_jumps = Vec::new();
                    match &arm.pat {
                        Pattern::Wildcard(_) => {
                            if arm.guard.is_none() {
                                has_wildcard = true;
                            }
                        }
                        Pattern::Ident(name, _) => {
                            self.emit(Op::Dup);
                            let slot = self.define_local(name.clone(), false);
                            self.emit(Op::InitLocal(slot));
                            if arm.guard.is_none() {
                                has_wildcard = true;
                            }
                        }
                        Pattern::Literal(lit, _) => {
                            match lit {
                                Lit::Int(v) => match i64::try_from(*v) {
                                    Ok(n) => {
                                        self.emit(Op::ConstInt(n));
                                    }
                                    Err(_) => self.emit_trap("integer literal exceeds i64 range"),
                                },
                                Lit::Float(f) => {
                                    self.emit(Op::ConstFloat(*f));
                                }
                                Lit::Bool(b) => {
                                    self.emit(Op::ConstBool(*b));
                                }
                                Lit::String(s) => {
                                    let id = self.intern_str(s);
                                    self.emit(Op::ConstStr(id));
                                }
                                Lit::Char(c) => {
                                    let mut buf = [0u8; 4];
                                    let id = self.intern_str(c.encode_utf8(&mut buf));
                                    self.emit(Op::ConstStr(id));
                                }
                            }
                            miss_jumps.push(self.emit(Op::MatchEqJumpIfFalse(0)));
                        }
                        Pattern::NegInt(n, _) => {
                            self.emit(Op::ConstInt(*n));
                            miss_jumps.push(self.emit(Op::MatchEqJumpIfFalse(0)));
                        }
                        _ => {
                            self.emit_trap("unsupported match pattern in interpreter");
                        }
                    }
                    if let Some(guard) = &arm.guard {
                        self.compile_expr(guard);
                        miss_jumps.push(self.emit(Op::JumpIfFalse(0)));
                    }
                    // Matched! Pop subject, evaluate arm body, jump to end.
                    self.emit(Op::Pop);
                    self.compile_expr(&arm.body);
                    end_jumps.push(self.emit(Op::Jump(0)));
                    let next_arm_pc = self.code.len() as u32;
                    for mj in miss_jumps {
                        self.patch_jump(mj, next_arm_pc);
                    }
                    self.scopes.pop();
                    self.next_slot = saved_slot;
                }
                if !has_wildcard {
                    self.emit(Op::Pop);
                    self.emit_trap("non-exhaustive match: no arm matched");
                    self.emit(Op::ConstUnit);
                }
                let end_pc = self.code.len() as u32;
                for ej in end_jumps {
                    self.patch_jump(ej, end_pc);
                }
            }
            Expr::Call(callee, args, _) => {
                let (name, span) = match callee.as_ref() {
                    Expr::Ident(n, span) => (n.as_str(), *span),
                    Expr::Path { segments, span } if segments.len() == 1 => {
                        (segments[0].as_str(), *span)
                    }
                    _ => {
                        self.emit_trap(
                            "only direct function calls are supported by the alpha interpreter",
                        );
                        return;
                    }
                };
                if name == "print!" || name == "println!" {
                    if args.len() > 1 {
                        self.emit_trap("print macros currently accept zero or one expression");
                        return;
                    }
                    match args.first() {
                        Some(arg) => self.compile_expr(arg),
                        None => {
                            self.emit(Op::ConstUnit);
                        }
                    }
                    let b = if name == "println!" { Builtin::Println } else { Builtin::Print };
                    self.emit(Op::Builtin(b, 1));
                    return;
                }
                if name == "assert!" {
                    if args.is_empty() || args.len() > 2 {
                        self.emit_trap(
                            "assert! expects one boolean condition and an optional message",
                        );
                        return;
                    }
                    for arg in args {
                        self.compile_expr(arg);
                    }
                    self.emit(Op::Builtin(Builtin::Assert, args.len() as u32));
                    return;
                }
                if name == "assert_eq!" {
                    if args.len() != 2 {
                        self.emit_trap("assert_eq! expects two expressions");
                        return;
                    }
                    for arg in args {
                        self.compile_expr(arg);
                    }
                    self.emit(Op::Builtin(Builtin::AssertEq, 2));
                    return;
                }
                if let Some(&(fn_idx, expected_arity)) = self.fn_map.get(name) {
                    for arg in args {
                        self.compile_expr(arg);
                    }
                    if args.len() != expected_arity {
                        self.emit_trap(format!(
                            "function '{name}' expected {expected_arity} argument(s), got {}",
                            args.len()
                        ));
                    } else {
                        self.emit(Op::Call(fn_idx, args.len() as u32));
                    }
                    return;
                }
                if let Some(primitive) = crate::std_primitives::Primitive::named(name) {
                    if !self.data_imports.contains(primitive) {
                        self.emit_trap(format!("'{name}' requires use {};", primitive.module()));
                        return;
                    }
                    for arg in args {
                        self.compile_expr(arg);
                    }
                    self.emit(Op::Builtin(Builtin::Data(primitive), args.len() as u32));
                    return;
                }
                if let Some(builtin) = named_builtin(name) {
                    for arg in args {
                        self.compile_expr(arg);
                    }
                    self.emit(Op::Builtin(builtin, args.len() as u32));
                    return;
                }
                self.unresolved("function", name, span);
            }
            Expr::MacroCall { name, args, .. } => {
                if name != "println" && name != "print" {
                    self.emit_trap(format!(
                        "macro '{name}!' is not supported by the alpha interpreter"
                    ));
                    return;
                }
                let raw = args.trim();
                if raw.is_empty() {
                    self.emit(Op::ConstUnit);
                } else if raw.starts_with('"') && raw.ends_with('"') && raw.len() >= 2 {
                    let s = raw[1..raw.len() - 1].replace("\\\"", "\"");
                    let id = self.intern_str(&s);
                    self.emit(Op::ConstStr(id));
                } else {
                    let text = raw.trim_end_matches(';').trim();
                    if let Ok(v) = text.parse::<i64>() {
                        self.emit(Op::ConstInt(v));
                    } else if text == "true" {
                        self.emit(Op::ConstBool(true));
                    } else if text == "false" {
                        self.emit(Op::ConstBool(false));
                    } else if let Some((slot, _)) = self.resolve_local(text) {
                        self.emit(Op::LoadLocal(slot));
                    } else {
                        self.emit_trap(format!("unknown value '{text}' in print macro"));
                        return;
                    }
                }
                let b = if name == "println" { Builtin::Println } else { Builtin::Print };
                self.emit(Op::Builtin(b, 1));
            }
            _ => {
                self.emit_trap(format!(
                    "expression kind {expr:?} is not supported by the alpha interpreter"
                ));
            }
        }
    }
}

#[derive(Clone, Copy)]
enum ConstVal {
    Int(i64),
    Float(f64),
    Bool(bool),
}

impl CompiledProgram {
    pub fn compile(file: &BlyxFile) -> Self {
        Self::compile_inner(file, false)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn compile_debug(file: &BlyxFile) -> Self {
        Self::compile_inner(file, true)
    }

    fn compile_inner(file: &BlyxFile, _debug: bool) -> Self {
        let mut fn_defs: Vec<&FnDef> = Vec::new();
        let mut fn_map: HashMap<String, (u32, usize)> = HashMap::new();
        for item in &file.items {
            if let Item::Fn(f) | Item::Function(f) = item {
                let idx = fn_defs.len() as u32;
                fn_map.insert(f.name.clone(), (idx, f.params.len()));
                fn_defs.push(f);
            }
        }

        let main = fn_map.get("main").map(|(i, _)| *i as usize);
        let imports = crate::std_primitives::Imports::from_file(file);
        match collect_consts(file) {
            Ok(consts) => Self::compile_functions(
                fn_defs.into_iter().map(|f| (f, &fn_map, &consts, imports, None)),
                main,
                _debug,
            ),
            Err(const_err) => {
                let mut program = Self {
                    functions: Vec::new(),
                    main_idx: main,
                    strings: Vec::new(),
                    errors: vec![const_err],
                };
                for f in fn_defs {
                    program.functions.push(CompiledFn {
                        name: f.name.clone(),
                        #[cfg(not(target_arch = "wasm32"))]
                        points: Vec::new(),
                        arity: f.params.len() as u32,
                        max_locals: f.params.len() as u32,
                        code: vec![Op::Trap(0)],
                    });
                }
                program
            }
        }
    }

    pub(crate) fn compile_functions<'a>(
        defs: impl ExactSizeIterator<
            Item = (
                &'a FnDef,
                &'a FunctionNames,
                &'a ConstNames,
                crate::std_primitives::Imports,
                Option<&'a std::path::Path>,
            ),
        >,
        main_idx: Option<usize>,
        _debug: bool,
    ) -> Self {
        let mut strings = Vec::new();
        let mut errors = Vec::new();
        let mut functions = Vec::with_capacity(defs.len());
        for (f, scope, consts, imports, source_path) in defs {
            let mut compiler = FnCompiler::new(imports, scope, consts, &mut strings, &mut errors);
            compiler.source_path = source_path;
            #[cfg(not(target_arch = "wasm32"))]
            if _debug {
                compiler.points = Some(Vec::new());
            }
            for p in &f.params {
                compiler.define_local(p.name.clone(), false);
            }
            compiler.compile_block(&f.body);
            compiler.emit(Op::Return);
            functions.push(CompiledFn {
                name: f.name.clone(),
                #[cfg(not(target_arch = "wasm32"))]
                points: compiler.points.unwrap_or_default(),
                arity: f.params.len() as u32,
                max_locals: compiler.max_locals,
                code: compiler.code,
            });
        }

        Self { functions, main_idx, strings, errors }
    }
}

struct Frame {
    fn_idx: usize,
    ip: usize,
    base: usize,
}

#[cfg(target_arch = "wasm32")]
pub(crate) struct Continuation {
    steps_left: u64,
    stack: Vec<Value>,
    frames: Vec<Frame>,
}

pub(crate) type HostFunction<'a> = dyn Fn(&str, &[Value]) -> Result<Value, String> + 'a;

// Each partial covers the same 4,096 elements, independent of machine or worker count.
// Host CPUs can fill independent blocks concurrently. Reduction order stays fixed.
fn parallel_reduce(left: &[f64], right: Option<&[f64]>) -> Result<f64, String> {
    const BLOCK: usize = 4096;
    let blocks = left.len().div_ceil(BLOCK);
    let mut partials = vec![0.0; blocks];
    let calculate = |start: usize, dest: &mut [f64]| {
        for (offset, part) in dest.iter_mut().enumerate() {
            let lo = (start + offset) * BLOCK;
            let hi = (lo + BLOCK).min(left.len());
            *part = if let Some(b) = right {
                simd_dot(&left[lo..hi], &b[lo..hi])
            } else {
                simd_sum(&left[lo..hi])
            };
        }
    };
    #[cfg(not(target_arch = "wasm32"))]
    let workers = if blocks >= 8 {
        std::thread::available_parallelism().map_or(1, usize::from).min(8).min(blocks)
    } else {
        1
    };
    #[cfg(target_arch = "wasm32")]
    let workers = 1;
    if workers == 1 {
        calculate(0, &mut partials);
    } else {
        std::thread::scope(|scope| -> Result<(), String> {
            let width = blocks.div_ceil(workers);
            let mut tasks = Vec::new();
            for (group, dest) in partials.chunks_mut(width).enumerate() {
                tasks.push(
                    std::thread::Builder::new()
                        .spawn_scoped(scope, move || calculate(group * width, dest))
                        .map_err(|e| format!("could not start a numeric worker: {e}"))?,
                );
            }
            for task in tasks {
                task.join().map_err(|_| "numeric worker stopped".to_string())?;
            }
            Ok(())
        })?;
    }
    Ok(partials.into_iter().sum())
}

#[cfg(test)]
mod parallel_reduction_tests {
    use super::parallel_reduce;

    #[test]
    fn covers_empty_short_and_multiple_thread_blocks() {
        for n in [0, 1, 4095, 4096, 4097, 65537] {
            let a: Vec<_> = (0..n).map(|i| (i % 11) as f64).collect();
            let b: Vec<_> = (0..n).map(|i| (i % 7) as f64).collect();
            assert_eq!(parallel_reduce(&a, None).unwrap(), a.iter().sum::<f64>());
            assert_eq!(
                parallel_reduce(&a, Some(&b)).unwrap(),
                a.iter().zip(&b).map(|(x, y)| x * y).sum::<f64>()
            );
        }
    }
}

pub struct Vm<'a> {
    host_function: Option<&'a HostFunction<'a>>,
    program: &'a CompiledProgram,
    output: Box<dyn Write + 'a>,
    #[cfg(not(target_arch = "wasm32"))]
    observer: Option<Box<debug::Observer<'a>>>,
    steps_left: u64,
    stack: Vec<Value>,
    frames: Vec<Frame>,
    #[cfg(target_arch = "wasm32")]
    wake_at: Option<i64>,
}

impl<'a> Vm<'a> {
    pub fn new(program: &'a CompiledProgram, steps: u64, output: impl Write + 'a) -> Self {
        Self {
            program,
            output: Box::new(output),
            #[cfg(not(target_arch = "wasm32"))]
            observer: None,
            steps_left: steps,
            host_function: None,
            stack: Vec::with_capacity(256),
            frames: Vec::with_capacity(MAX_CALL_DEPTH),
            #[cfg(target_arch = "wasm32")]
            wake_at: None,
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub(crate) fn into_pause(self) -> Option<(i64, Continuation)> {
        let deadline = self.wake_at?;
        Some((
            deadline,
            Continuation { steps_left: self.steps_left, stack: self.stack, frames: self.frames },
        ))
    }

    #[cfg(target_arch = "wasm32")]
    pub(crate) fn from_pause(
        program: &'a CompiledProgram,
        paused: Continuation,
        output: impl Write + 'a,
    ) -> Self {
        Self {
            program,
            output: Box::new(output),
            steps_left: paused.steps_left,
            host_function: None,
            stack: paused.stack,
            frames: paused.frames,
            wake_at: None,
        }
    }

    #[inline(always)]
    fn spend(&mut self, count: u64) -> Result<(), String> {
        match self.steps_left.checked_sub(count) {
            Some(rem) => {
                self.steps_left = rem;
                Ok(())
            }
            None => Err(
                "execution step limit exceeded; use --max-steps <positive integer> for a larger budget"
                    .into(),
            ),
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn register_host(&mut self, host: &'a HostFunction<'a>) {
        self.host_function = Some(host);
    }

    pub fn run_main(&mut self) -> Result<Value, String> {
        let Some(main_idx) = self.program.main_idx else {
            return Err("entry function 'main' was not found".into());
        };
        let main_fn = &self.program.functions[main_idx];
        if main_fn.arity != 0 {
            return Err("main() must not require parameters".into());
        }
        self.stack.clear();
        self.frames.clear();
        let res = self.run_function(main_idx);
        if res.is_err() {
            self.frames.clear();
            self.stack.clear();
        }
        res
    }

    fn run_function(&mut self, entry_idx: usize) -> Result<Value, String> {
        self.spend(1)?;
        let entry_locals = self.program.functions[entry_idx].max_locals as usize;
        self.stack.resize(entry_locals, Value::Unit);
        self.frames.push(Frame { fn_idx: entry_idx, ip: 0, base: 0 });

        self.dispatch()
    }

    pub(crate) fn dispatch(&mut self) -> Result<Value, String> {
        let frame = self.frames.last().expect("VM dispatch needs an active frame");
        let mut fn_idx = frame.fn_idx;
        let mut ip = frame.ip;
        let mut base = frame.base;
        let mut code = self.program.functions[fn_idx].code.as_slice();

        loop {
            let op = unsafe { *code.get_unchecked(ip) };
            ip += 1;

            match op {
                #[cfg(not(target_arch = "wasm32"))]
                Op::SourcePoint => {
                    if self.observer.is_some() {
                        let frames = self.debug_frames(fn_idx, ip - 1);
                        self.observer.as_mut().unwrap()(&frames)?;
                    }
                }
                Op::ConstInt(n) => self.stack.push(Value::Int(n)),
                Op::ConstFloat(f) => self.stack.push(Value::Float(f)),
                Op::ConstBool(b) => self.stack.push(Value::Bool(b)),
                Op::ConstStr(id) => {
                    self.stack.push(Value::Str(Rc::clone(&self.program.strings[id as usize])));
                }
                Op::ConstUnit => self.stack.push(Value::Unit),

                Op::LoadLocal(slot) => {
                    let v = self.stack[base + slot as usize].clone();
                    self.stack.push(v);
                }
                Op::InitLocal(slot) => {
                    let v = self.stack.pop().unwrap();
                    self.stack[base + slot as usize] = v;
                }
                Op::AssignLocal(slot) => {
                    let v = self.stack.pop().unwrap();
                    let target = &mut self.stack[base + slot as usize];
                    if std::mem::discriminant(target) != std::mem::discriminant(&v) {
                        return Err(format!(
                            "assignment cannot change its value type\n{}",
                            type_mismatch(target.type_name(), v.type_name())
                        ));
                    }
                    *target = v;
                }
                Op::AddLocalImm(slot, delta) => match &mut self.stack[base + slot as usize] {
                    Value::Int(n) => {
                        *n = n.checked_add(delta).ok_or("integer overflow or division by zero")?;
                    }
                    Value::Float(f) => {
                        *f += delta as f64;
                    }
                    other => return Err(type_mismatch("a number", other.type_name())),
                },
                Op::LoadLocalSubImm(slot, imm) => {
                    let res = match &self.stack[base + slot as usize] {
                        Value::Int(n) => Value::Int(
                            n.checked_sub(imm).ok_or("integer overflow or division by zero")?,
                        ),
                        Value::Float(f) => Value::Float(*f - imm as f64),
                        other => return Err(type_mismatch("a number", other.type_name())),
                    };
                    self.stack.push(res);
                }
                Op::LoadLocalAddImm(slot, imm) => {
                    let res = match &self.stack[base + slot as usize] {
                        Value::Int(n) => Value::Int(
                            n.checked_add(imm).ok_or("integer overflow or division by zero")?,
                        ),
                        Value::Float(f) => Value::Float(*f + imm as f64),
                        other => return Err(type_mismatch("a number", other.type_name())),
                    };
                    self.stack.push(res);
                }
                Op::JumpIfLocalGeImm(slot, imm, target) => {
                    let cond = match &self.stack[base + slot as usize] {
                        Value::Int(n) => *n < imm,
                        Value::Float(f) => *f < imm as f64,
                        other => return Err(type_mismatch("a number", other.type_name())),
                    };
                    if !cond {
                        ip = target as usize;
                    }
                }
                Op::JumpIfLocalGeLocal(a, b, target) => {
                    let cond =
                        match (&self.stack[base + a as usize], &self.stack[base + b as usize]) {
                            (Value::Int(x), Value::Int(y)) => *x < *y,
                            (Value::Float(x), Value::Float(y)) => *x < *y,
                            (Value::Int(x), Value::Float(y)) => (*x as f64) < *y,
                            (Value::Float(x), Value::Int(y)) => *x < (*y as f64),
                            (left, right) => return Err(Value::invalid_numeric_pair(left, right)),
                        };
                    if !cond {
                        ip = target as usize;
                    }
                }

                Op::Pop => {
                    self.stack.pop();
                }
                Op::Dup => {
                    let v = self.stack.last().unwrap().clone();
                    self.stack.push(v);
                }

                Op::Add => {
                    let r = self.stack.pop().unwrap();
                    let l = self.stack.pop().unwrap();
                    let res = match (l, r) {
                        (Value::Int(a), Value::Int(b)) => Value::Int(
                            a.checked_add(b).ok_or("integer overflow or division by zero")?,
                        ),
                        (Value::Float(a), Value::Float(b)) => Value::Float(a + b),
                        (Value::Int(a), Value::Float(b)) => Value::Float(a as f64 + b),
                        (Value::Float(a), Value::Int(b)) => Value::Float(a + b as f64),
                        (left, right) => return Err(Value::invalid_numeric_pair(&left, &right)),
                    };
                    self.stack.push(res);
                }
                Op::Sub => {
                    let r = self.stack.pop().unwrap();
                    let l = self.stack.pop().unwrap();
                    let res = match (l, r) {
                        (Value::Int(a), Value::Int(b)) => Value::Int(
                            a.checked_sub(b).ok_or("integer overflow or division by zero")?,
                        ),
                        (Value::Float(a), Value::Float(b)) => Value::Float(a - b),
                        (Value::Int(a), Value::Float(b)) => Value::Float(a as f64 - b),
                        (Value::Float(a), Value::Int(b)) => Value::Float(a - b as f64),
                        (left, right) => return Err(Value::invalid_numeric_pair(&left, &right)),
                    };
                    self.stack.push(res);
                }
                Op::Mul => {
                    let r = self.stack.pop().unwrap();
                    let l = self.stack.pop().unwrap();
                    let res = match (l, r) {
                        (Value::Int(a), Value::Int(b)) => Value::Int(
                            a.checked_mul(b).ok_or("integer overflow or division by zero")?,
                        ),
                        (Value::Float(a), Value::Float(b)) => Value::Float(a * b),
                        (Value::Int(a), Value::Float(b)) => Value::Float(a as f64 * b),
                        (Value::Float(a), Value::Int(b)) => Value::Float(a * b as f64),
                        (left, right) => return Err(Value::invalid_numeric_pair(&left, &right)),
                    };
                    self.stack.push(res);
                }
                Op::Div => {
                    let r = self.stack.pop().unwrap();
                    let l = self.stack.pop().unwrap();
                    let res = match (l, r) {
                        (Value::Int(a), Value::Int(b)) => Value::Int(
                            a.checked_div(b).ok_or("integer overflow or division by zero")?,
                        ),
                        (Value::Float(a), Value::Float(b)) => Value::Float(a / b),
                        (Value::Int(a), Value::Float(b)) => Value::Float(a as f64 / b),
                        (Value::Float(a), Value::Int(b)) => Value::Float(a / b as f64),
                        (left, right) => return Err(Value::invalid_numeric_pair(&left, &right)),
                    };
                    self.stack.push(res);
                }
                Op::Rem => {
                    let r = self.stack.pop().unwrap();
                    let l = self.stack.pop().unwrap();
                    let res = match (l, r) {
                        (Value::Int(a), Value::Int(b)) => Value::Int(
                            a.checked_rem(b).ok_or("integer overflow or division by zero")?,
                        ),
                        (Value::Float(a), Value::Float(b)) => Value::Float(a % b),
                        (Value::Int(a), Value::Float(b)) => Value::Float(a as f64 % b),
                        (Value::Float(a), Value::Int(b)) => Value::Float(a % b as f64),
                        (left, right) => return Err(Value::invalid_numeric_pair(&left, &right)),
                    };
                    self.stack.push(res);
                }
                Op::BitAnd => {
                    let b = self.stack.pop().unwrap().as_int()?;
                    let a = self.stack.pop().unwrap().as_int()?;
                    self.stack.push(Value::Int(a & b));
                }
                Op::BitOr => {
                    let b = self.stack.pop().unwrap().as_int()?;
                    let a = self.stack.pop().unwrap().as_int()?;
                    self.stack.push(Value::Int(a | b));
                }
                Op::BitXor => {
                    let b = self.stack.pop().unwrap().as_int()?;
                    let a = self.stack.pop().unwrap().as_int()?;
                    self.stack.push(Value::Int(a ^ b));
                }
                Op::Shl => {
                    let b = self.stack.pop().unwrap().as_int()?;
                    let a = self.stack.pop().unwrap().as_int()?;
                    if !(0..64).contains(&b) {
                        return Err("shift count out of range (must be 0..=63)".into());
                    }
                    self.stack.push(Value::Int(a << b));
                }
                Op::Shr => {
                    let b = self.stack.pop().unwrap().as_int()?;
                    let a = self.stack.pop().unwrap().as_int()?;
                    if !(0..64).contains(&b) {
                        return Err("shift count out of range (must be 0..=63)".into());
                    }
                    self.stack.push(Value::Int(a >> b));
                }
                Op::Eq => {
                    let r = self.stack.pop().unwrap();
                    let l = self.stack.pop().unwrap();
                    let eq = match (&l, &r) {
                        (Value::Int(a), Value::Float(b)) => (*a as f64) == *b,
                        (Value::Float(a), Value::Int(b)) => *a == (*b as f64),
                        _ => l == r,
                    };
                    self.stack.push(Value::Bool(eq));
                }
                Op::Ne => {
                    let r = self.stack.pop().unwrap();
                    let l = self.stack.pop().unwrap();
                    let ne = match (&l, &r) {
                        (Value::Int(a), Value::Float(b)) => (*a as f64) != *b,
                        (Value::Float(a), Value::Int(b)) => *a != (*b as f64),
                        _ => l != r,
                    };
                    self.stack.push(Value::Bool(ne));
                }
                Op::Lt => {
                    let r = self.stack.pop().unwrap();
                    let l = self.stack.pop().unwrap();
                    let res = match (l, r) {
                        (Value::Int(a), Value::Int(b)) => a < b,
                        (Value::Float(a), Value::Float(b)) => a < b,
                        (Value::Int(a), Value::Float(b)) => (a as f64) < b,
                        (Value::Float(a), Value::Int(b)) => a < (b as f64),
                        (left, right) => return Err(Value::invalid_numeric_pair(&left, &right)),
                    };
                    self.stack.push(Value::Bool(res));
                }
                Op::Gt => {
                    let r = self.stack.pop().unwrap();
                    let l = self.stack.pop().unwrap();
                    let res = match (l, r) {
                        (Value::Int(a), Value::Int(b)) => a > b,
                        (Value::Float(a), Value::Float(b)) => a > b,
                        (Value::Int(a), Value::Float(b)) => (a as f64) > b,
                        (Value::Float(a), Value::Int(b)) => a > (b as f64),
                        (left, right) => return Err(Value::invalid_numeric_pair(&left, &right)),
                    };
                    self.stack.push(Value::Bool(res));
                }
                Op::Le => {
                    let r = self.stack.pop().unwrap();
                    let l = self.stack.pop().unwrap();
                    let res = match (l, r) {
                        (Value::Int(a), Value::Int(b)) => a <= b,
                        (Value::Float(a), Value::Float(b)) => a <= b,
                        (Value::Int(a), Value::Float(b)) => (a as f64) <= b,
                        (Value::Float(a), Value::Int(b)) => a <= (b as f64),
                        (left, right) => return Err(Value::invalid_numeric_pair(&left, &right)),
                    };
                    self.stack.push(Value::Bool(res));
                }
                Op::Ge => {
                    let r = self.stack.pop().unwrap();
                    let l = self.stack.pop().unwrap();
                    let res = match (l, r) {
                        (Value::Int(a), Value::Int(b)) => a >= b,
                        (Value::Float(a), Value::Float(b)) => a >= b,
                        (Value::Int(a), Value::Float(b)) => (a as f64) >= b,
                        (Value::Float(a), Value::Int(b)) => a >= (b as f64),
                        (left, right) => return Err(Value::invalid_numeric_pair(&left, &right)),
                    };
                    self.stack.push(Value::Bool(res));
                }
                Op::Neg => {
                    let v = self.stack.pop().unwrap().negate()?;
                    self.stack.push(v);
                }
                Op::Not => {
                    let b = self.stack.pop().unwrap().as_bool()?;
                    self.stack.push(Value::Bool(!b));
                }

                Op::Jump(target) => {
                    ip = target as usize;
                }
                Op::LoopJump(target) => {
                    self.spend(1)?;
                    ip = target as usize;
                }
                Op::SaveSp(sp_slot) => {
                    let sp = self.stack.len() as i64;
                    self.stack[base + sp_slot as usize] = Value::Int(sp);
                }
                Op::UnwindBreak(sp_slot, target) => {
                    let val = self.stack.pop().unwrap();
                    let saved_sp = match self.stack[base + sp_slot as usize] {
                        Value::Int(n) => n as usize,
                        _ => unreachable!(),
                    };
                    self.stack.truncate(saved_sp);
                    self.stack.push(val);
                    ip = target as usize;
                }
                Op::UnwindContinue(sp_slot, target) => {
                    self.spend(1)?;
                    let saved_sp = match self.stack[base + sp_slot as usize] {
                        Value::Int(n) => n as usize,
                        _ => unreachable!(),
                    };
                    self.stack.truncate(saved_sp);
                    ip = target as usize;
                }
                Op::JumpIfFalse(target) => {
                    let b = self.stack.pop().unwrap().as_bool()?;
                    if !b {
                        ip = target as usize;
                    }
                }
                Op::JumpIfFalseKeep(target) => {
                    let b = self.stack.last().unwrap().as_bool()?;
                    if !b {
                        ip = target as usize;
                    } else {
                        self.stack.pop();
                    }
                }
                Op::JumpIfTrueKeep(target) => {
                    let b = self.stack.last().unwrap().as_bool()?;
                    if b {
                        ip = target as usize;
                    } else {
                        self.stack.pop();
                    }
                }
                Op::MatchEqJumpIfFalse(target) => {
                    let pat = self.stack.pop().unwrap();
                    let subj = self.stack.last().unwrap();
                    if subj != &pat {
                        ip = target as usize;
                    }
                }
                Op::ForInit { cursor, last, inclusive, exit_pc } => {
                    let end = self.stack.pop().unwrap().as_int()?;
                    let start = self.stack.pop().unwrap().as_int()?;
                    let empty = if inclusive { start > end } else { start >= end };
                    if empty {
                        ip = exit_pc as usize;
                    } else {
                        let final_val = if inclusive { end } else { end - 1 };
                        self.stack[base + cursor as usize] = Value::Int(start);
                        self.stack[base + last as usize] = Value::Int(final_val);
                    }
                }
                Op::ForNext { cursor, last, body_pc } => {
                    self.spend(1)?;
                    let cur = match self.stack[base + cursor as usize] {
                        Value::Int(n) => n,
                        _ => unreachable!(),
                    };
                    let end = match self.stack[base + last as usize] {
                        Value::Int(n) => n,
                        _ => unreachable!(),
                    };
                    if cur < end {
                        self.stack[base + cursor as usize] = Value::Int(cur + 1);
                        ip = body_pc as usize;
                    }
                }
                Op::BuildVector(count) => {
                    let count = count as usize;
                    let start = self.stack.len() - count;
                    let mut nums = Vec::with_capacity(count);
                    for v in &self.stack[start..] {
                        nums.push(v.number()?);
                    }
                    self.stack.truncate(start);
                    self.stack.push(Value::Vector(nums.into()));
                }
                Op::Call(callee_idx, argc) => {
                    self.spend(1)?;
                    if self.frames.len() >= MAX_CALL_DEPTH {
                        return Err(format!(
                            "function call depth limit ({MAX_CALL_DEPTH}) exceeded"
                        ));
                    }
                    // Save current caller IP in top frame
                    let top = self.frames.last_mut().unwrap();
                    top.ip = ip;

                    let callee = &self.program.functions[callee_idx as usize];
                    let new_base = self.stack.len() - argc as usize;
                    let extra_locals = callee.max_locals as usize - argc as usize;
                    if extra_locals > 0 {
                        self.stack.resize(self.stack.len() + extra_locals, Value::Unit);
                    }
                    fn_idx = callee_idx as usize;
                    ip = 0;
                    base = new_base;
                    code = callee.code.as_slice();
                    self.frames.push(Frame { fn_idx, ip: 0, base });
                }
                Op::Return => {
                    let ret_val = self.stack.pop().unwrap();
                    let finished = self.frames.pop().unwrap();
                    self.stack.truncate(finished.base);
                    if let Some(caller) = self.frames.last() {
                        self.stack.push(ret_val);
                        fn_idx = caller.fn_idx;
                        ip = caller.ip;
                        base = caller.base;
                        code = self.program.functions[fn_idx].code.as_slice();
                    } else {
                        return Ok(ret_val);
                    }
                }
                Op::Builtin(builtin, argc) => {
                    let argc = argc as usize;
                    let start = self.stack.len() - argc;
                    let result = self.call_builtin(builtin, start)?;
                    self.stack.truncate(start);
                    self.stack.push(result);
                    #[cfg(target_arch = "wasm32")]
                    if self.wake_at.is_some() {
                        self.frames.last_mut().unwrap().ip = ip;
                        return Ok(Value::Unit);
                    }
                }
                Op::Trap(err_idx) => {
                    return Err(self.program.errors[err_idx as usize].clone());
                }
            }
        }
    }

    fn call_builtin(&mut self, builtin: Builtin, arg_start: usize) -> Result<Value, String> {
        let args = &self.stack[arg_start..];
        match builtin {
            Builtin::Data(primitive) => {
                // Charge before scanning strings so a low VM budget bounds parsing work.
                let bytes: usize = args
                    .iter()
                    .map(|v| match v {
                        Value::Str(s) => s.len(),
                        _ => 0,
                    })
                    .sum();
                self.spend(bytes.div_ceil(64) as u64)?;
                primitive.call(&self.stack[arg_start..])
            }
            Builtin::HostCall => match args {
                [Value::Str(name), inputs @ ..] => {
                    let host = self
                        .host_function
                        .ok_or("host_call requires a registered embedding host")?;
                    host(name, inputs)
                }
                _ => Err("host_call expects a function name as its first argument".into()),
            },
            Builtin::ParallelSum | Builtin::ParallelDot => {
                let (left, right): (&[f64], Option<&[f64]>) = match (builtin, args) {
                    (Builtin::ParallelSum, [Value::Vector(a)]) => (a, None),
                    (Builtin::ParallelDot, [Value::Vector(a), Value::Vector(b)]) if a.len() == b.len() => (a, Some(b)),
                    _ => return Err("parallel_sum expects one vector; parallel_dot expects two equally sized vectors".into()),
                };
                let count = left.len() as u64;
                if count > self.steps_left {
                    return Err("execution step limit exceeded".into());
                }
                let total = parallel_reduce(left, right)?;
                self.spend(count)?;
                Ok(Value::Float(total))
            }
            Builtin::Print => {
                args[0].write_display(&mut *self.output)?;
                Ok(Value::Unit)
            }
            Builtin::Println => {
                args[0].write_display(&mut *self.output)?;
                self.output.write_all(b"\n").map_err(|e| format!("printing failed: {e}"))?;
                Ok(Value::Unit)
            }
            Builtin::Assert => match args {
                [Value::Bool(true)] | [Value::Bool(true), Value::Str(_)] => Ok(Value::Unit),
                [Value::Bool(false)] => Err("assertion failed".into()),
                [Value::Bool(false), Value::Str(msg)] => Err(format!("assertion failed: {msg}")),
                [Value::Bool(_), other] => Err(type_mismatch("str", other.type_name())),
                [cond, ..] => Err(type_mismatch("boolean", cond.type_name())),
                [] => Err("assert! expects one boolean condition and an optional message".into()),
            },
            Builtin::AssertEq => match args {
                [l, r] => {
                    let eq = match (l, r) {
                        (Value::Int(a), Value::Float(b)) => (*a as f64) == *b,
                        (Value::Float(a), Value::Int(b)) => *a == (*b as f64),
                        _ => l == r,
                    };
                    if eq {
                        Ok(Value::Unit)
                    } else {
                        let mut left_buf = Vec::new();
                        let mut right_buf = Vec::new();
                        let _ = l.write_display(&mut left_buf);
                        let _ = r.write_display(&mut right_buf);
                        Err(format!(
                            "assertion failed: left != right ({} != {})",
                            String::from_utf8_lossy(&left_buf),
                            String::from_utf8_lossy(&right_buf),
                        ))
                    }
                }
                _ => Err("assert_eq! expects two expressions".into()),
            },
            Builtin::Len => match args {
                [Value::Vector(v)] => Ok(Value::Int(v.len() as i64)),
                [Value::Str(s)] => Ok(Value::Int(s.len() as i64)),
                _ => Err("invalid arguments to vector function 'len'".into()),
            },
            Builtin::At => match args {
                [Value::Vector(v), Value::Int(i)] => usize::try_from(*i)
                    .ok()
                    .and_then(|idx| v.get(idx))
                    .copied()
                    .map(Value::Float)
                    .ok_or_else(|| {
                        format!("index {i} out of bounds for vector of length {}", v.len())
                    }),
                [Value::Vector(_), index] => Err(type_mismatch("integer", index.type_name())),
                [value, _] => Err(type_mismatch("vector", value.type_name())),
                _ => Err(format!("at expected 2 arguments, got {}", args.len())),
            },
            Builtin::Sum => match args {
                [Value::Vector(v)] => {
                    let n = v.len() as u64;
                    let total = simd_sum(v);
                    self.spend(n)?;
                    Ok(Value::Float(total))
                }
                _ => Err("invalid arguments to vector function 'sum'".into()),
            },
            Builtin::Dot => match args {
                [Value::Vector(a), Value::Vector(b)] => {
                    if a.len() != b.len() {
                        return Err("dot requires vectors of equal length".into());
                    }
                    let n = a.len() as u64;
                    let total = simd_dot(a, b);
                    self.spend(n)?;
                    Ok(Value::Float(total))
                }
                _ => Err("invalid arguments to vector function 'dot'".into()),
            },
            Builtin::SquaredDistance => match args {
                [Value::Vector(a), Value::Vector(b)] => {
                    if a.len() != b.len() {
                        return Err("squared_distance requires vectors of equal length".into());
                    }
                    let n = a.len() as u64;
                    let total = simd_squared_distance(a, b);
                    self.spend(n)?;
                    Ok(Value::Float(total))
                }
                _ => Err("invalid arguments to vector function 'squared_distance'".into()),
            },
            Builtin::CosineSimilarity => match args {
                [Value::Vector(a), Value::Vector(b)] => {
                    if a.len() != b.len() {
                        return Err("cosine_similarity requires vectors of equal length".into());
                    }
                    let n = a.len() as u64;
                    let res = crate::vector_math::scaled_cosine(a, b)?;
                    self.spend(n)?;
                    Ok(Value::Float(res))
                }
                _ => Err("invalid arguments to vector function 'cosine_similarity'".into()),
            },
            Builtin::VecNorm => match args {
                [Value::Vector(v)] => {
                    let n = v.len() as u64;
                    let res = simd_dot(v, v).sqrt();
                    self.spend(n)?;
                    Ok(Value::Float(res))
                }
                _ => Err("invalid arguments to vector function 'vec_norm'".into()),
            },
            Builtin::VecAdd => match args {
                [Value::Vector(a), Value::Vector(b)] => {
                    if a.len() != b.len() {
                        return Err("vec_add requires vectors of equal length".into());
                    }
                    let n = a.len() as u64;
                    let out: Vec<f64> = a.iter().zip(b.iter()).map(|(x, y)| x + y).collect();
                    self.spend(n)?;
                    Ok(Value::Vector(out.into()))
                }
                _ => Err("invalid arguments to vector function 'vec_add'".into()),
            },
            Builtin::VecSub => match args {
                [Value::Vector(a), Value::Vector(b)] => {
                    if a.len() != b.len() {
                        return Err("vec_sub requires vectors of equal length".into());
                    }
                    let n = a.len() as u64;
                    let out: Vec<f64> = a.iter().zip(b.iter()).map(|(x, y)| x - y).collect();
                    self.spend(n)?;
                    Ok(Value::Vector(out.into()))
                }
                _ => Err("invalid arguments to vector function 'vec_sub'".into()),
            },
            Builtin::VecScale => match args {
                [Value::Vector(a), s] => {
                    let scale = s.number()?;
                    let n = a.len() as u64;
                    let out: Vec<f64> = a.iter().map(|x| x * scale).collect();
                    self.spend(n)?;
                    Ok(Value::Vector(out.into()))
                }
                _ => Err("invalid arguments to vector function 'vec_scale'".into()),
            },
            Builtin::ClockNs => {
                if !args.is_empty() {
                    return Err("clock_ns takes 0 arguments".into());
                }
                #[cfg(not(target_arch = "wasm32"))]
                {
                    Ok(Value::Int(crate::host_clock::clock_ns()))
                }
                #[cfg(target_arch = "wasm32")]
                {
                    Ok(Value::Int(super::wasm::now_ns()))
                }
            }
            Builtin::SleepUs => match args {
                [Value::Int(us)] if *us >= 0 => {
                    #[cfg(not(target_arch = "wasm32"))]
                    if *us > 0 {
                        std::thread::sleep(std::time::Duration::from_micros(*us as u64));
                    }
                    #[cfg(target_arch = "wasm32")]
                    if *us > 0 {
                        self.wake_at =
                            Some(super::wasm::now_ns().saturating_add(us.saturating_mul(1_000)));
                    }
                    Ok(Value::Unit)
                }
                _ => Err("sleep_us expects a non-negative integer".into()),
            },
            Builtin::DeadlineWait => match args {
                [Value::Int(target_ns)] => {
                    #[cfg(not(target_arch = "wasm32"))]
                    {
                        Ok(Value::Int(crate::host_clock::deadline_wait(*target_ns)))
                    }
                    #[cfg(target_arch = "wasm32")]
                    {
                        let slack = target_ns.saturating_sub(super::wasm::now_ns());
                        if slack > 0 {
                            self.wake_at = Some(*target_ns);
                        }
                        Ok(Value::Int(slack))
                    }
                }
                _ => Err("deadline_wait expects an i64 target nanosecond timestamp".into()),
            },
        }
    }

    #[cfg(test)]
    pub(crate) fn active_depth(&self) -> usize {
        self.frames.len()
    }

    #[cfg(test)]
    pub(crate) fn stack_len(&self) -> usize {
        self.stack.len()
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// SIMD-accelerated (AVX2+FMA on x86_64) + 4-way unrolled numerical kernels
// ─────────────────────────────────────────────────────────────────────────────

#[inline]
pub fn simd_sum(v: &[f64]) -> f64 {
    #[cfg(all(target_arch = "x86_64", not(target_arch = "wasm32")))]
    {
        if v.len() >= 16 && std::arch::is_x86_feature_detected!("avx2") {
            return unsafe { avx2_sum(v) };
        }
    }
    unrolled_sum(v)
}

#[inline]
fn unrolled_sum(v: &[f64]) -> f64 {
    let mut s0 = 0.0;
    let mut s1 = 0.0;
    let mut s2 = 0.0;
    let mut s3 = 0.0;
    let chunks = v.chunks_exact(4);
    let rem = chunks.remainder();
    for c in chunks {
        s0 += c[0];
        s1 += c[1];
        s2 += c[2];
        s3 += c[3];
    }
    let mut total = (s0 + s1) + (s2 + s3);
    for &x in rem {
        total += x;
    }
    total
}

#[inline]
pub fn simd_dot(a: &[f64], b: &[f64]) -> f64 {
    debug_assert_eq!(a.len(), b.len());
    #[cfg(all(target_arch = "x86_64", not(target_arch = "wasm32")))]
    {
        if a.len() >= 16
            && std::arch::is_x86_feature_detected!("avx2")
            && std::arch::is_x86_feature_detected!("fma")
        {
            return unsafe { avx2_dot(a, b) };
        }
    }
    unrolled_dot(a, b)
}

#[inline]
fn unrolled_dot(a: &[f64], b: &[f64]) -> f64 {
    let mut s0 = 0.0;
    let mut s1 = 0.0;
    let mut s2 = 0.0;
    let mut s3 = 0.0;
    let ca = a.chunks_exact(4);
    let cb = b.chunks_exact(4);
    let ra = ca.remainder();
    let rb = cb.remainder();
    for (x, y) in ca.zip(cb) {
        s0 += x[0] * y[0];
        s1 += x[1] * y[1];
        s2 += x[2] * y[2];
        s3 += x[3] * y[3];
    }
    let mut total = (s0 + s1) + (s2 + s3);
    for (&x, &y) in ra.iter().zip(rb.iter()) {
        total += x * y;
    }
    total
}

#[inline]
pub fn simd_squared_distance(a: &[f64], b: &[f64]) -> f64 {
    debug_assert_eq!(a.len(), b.len());
    #[cfg(all(target_arch = "x86_64", not(target_arch = "wasm32")))]
    {
        if a.len() >= 16
            && std::arch::is_x86_feature_detected!("avx2")
            && std::arch::is_x86_feature_detected!("fma")
        {
            return unsafe { avx2_squared_distance(a, b) };
        }
    }
    unrolled_squared_distance(a, b)
}

#[inline]
fn unrolled_squared_distance(a: &[f64], b: &[f64]) -> f64 {
    let mut s0 = 0.0;
    let mut s1 = 0.0;
    let mut s2 = 0.0;
    let mut s3 = 0.0;
    let ca = a.chunks_exact(4);
    let cb = b.chunks_exact(4);
    let ra = ca.remainder();
    let rb = cb.remainder();
    for (x, y) in ca.zip(cb) {
        let d0 = x[0] - y[0];
        let d1 = x[1] - y[1];
        let d2 = x[2] - y[2];
        let d3 = x[3] - y[3];
        s0 += d0 * d0;
        s1 += d1 * d1;
        s2 += d2 * d2;
        s3 += d3 * d3;
    }
    let mut total = (s0 + s1) + (s2 + s3);
    for (&x, &y) in ra.iter().zip(rb.iter()) {
        let d = x - y;
        total += d * d;
    }
    total
}

#[cfg(all(target_arch = "x86_64", not(target_arch = "wasm32")))]
#[target_feature(enable = "avx2")]
unsafe fn avx2_sum(v: &[f64]) -> f64 {
    use std::arch::x86_64::*;
    unsafe {
        let len = v.len();
        let ptr = v.as_ptr();
        let mut i = 0usize;
        let mut a0 = _mm256_setzero_pd();
        let mut a1 = _mm256_setzero_pd();
        let mut a2 = _mm256_setzero_pd();
        let mut a3 = _mm256_setzero_pd();
        while i + 16 <= len {
            a0 = _mm256_add_pd(a0, _mm256_loadu_pd(ptr.add(i)));
            a1 = _mm256_add_pd(a1, _mm256_loadu_pd(ptr.add(i + 4)));
            a2 = _mm256_add_pd(a2, _mm256_loadu_pd(ptr.add(i + 8)));
            a3 = _mm256_add_pd(a3, _mm256_loadu_pd(ptr.add(i + 12)));
            i += 16;
        }
        let sum256 = _mm256_add_pd(_mm256_add_pd(a0, a1), _mm256_add_pd(a2, a3));
        let mut buf = [0.0f64; 4];
        _mm256_storeu_pd(buf.as_mut_ptr(), sum256);
        let mut total = (buf[0] + buf[1]) + (buf[2] + buf[3]);
        while i < len {
            total += *ptr.add(i);
            i += 1;
        }
        total
    }
}

#[cfg(all(target_arch = "x86_64", not(target_arch = "wasm32")))]
#[target_feature(enable = "avx2,fma")]
unsafe fn avx2_dot(a: &[f64], b: &[f64]) -> f64 {
    use std::arch::x86_64::*;
    unsafe {
        let len = a.len();
        let pa = a.as_ptr();
        let pb = b.as_ptr();
        let mut i = 0usize;
        let mut s0 = _mm256_setzero_pd();
        let mut s1 = _mm256_setzero_pd();
        let mut s2 = _mm256_setzero_pd();
        let mut s3 = _mm256_setzero_pd();
        while i + 16 <= len {
            s0 = _mm256_fmadd_pd(_mm256_loadu_pd(pa.add(i)), _mm256_loadu_pd(pb.add(i)), s0);
            s1 =
                _mm256_fmadd_pd(_mm256_loadu_pd(pa.add(i + 4)), _mm256_loadu_pd(pb.add(i + 4)), s1);
            s2 =
                _mm256_fmadd_pd(_mm256_loadu_pd(pa.add(i + 8)), _mm256_loadu_pd(pb.add(i + 8)), s2);
            s3 = _mm256_fmadd_pd(
                _mm256_loadu_pd(pa.add(i + 12)),
                _mm256_loadu_pd(pb.add(i + 12)),
                s3,
            );
            i += 16;
        }
        let sum256 = _mm256_add_pd(_mm256_add_pd(s0, s1), _mm256_add_pd(s2, s3));
        let mut buf = [0.0f64; 4];
        _mm256_storeu_pd(buf.as_mut_ptr(), sum256);
        let mut total = (buf[0] + buf[1]) + (buf[2] + buf[3]);
        while i < len {
            total += *pa.add(i) * *pb.add(i);
            i += 1;
        }
        total
    }
}

#[cfg(all(target_arch = "x86_64", not(target_arch = "wasm32")))]
#[target_feature(enable = "avx2,fma")]
unsafe fn avx2_squared_distance(a: &[f64], b: &[f64]) -> f64 {
    use std::arch::x86_64::*;
    unsafe {
        let len = a.len();
        let pa = a.as_ptr();
        let pb = b.as_ptr();
        let mut i = 0usize;
        let mut s0 = _mm256_setzero_pd();
        let mut s1 = _mm256_setzero_pd();
        let mut s2 = _mm256_setzero_pd();
        let mut s3 = _mm256_setzero_pd();
        while i + 16 <= len {
            let d0 = _mm256_sub_pd(_mm256_loadu_pd(pa.add(i)), _mm256_loadu_pd(pb.add(i)));
            let d1 = _mm256_sub_pd(_mm256_loadu_pd(pa.add(i + 4)), _mm256_loadu_pd(pb.add(i + 4)));
            let d2 = _mm256_sub_pd(_mm256_loadu_pd(pa.add(i + 8)), _mm256_loadu_pd(pb.add(i + 8)));
            let d3 =
                _mm256_sub_pd(_mm256_loadu_pd(pa.add(i + 12)), _mm256_loadu_pd(pb.add(i + 12)));
            s0 = _mm256_fmadd_pd(d0, d0, s0);
            s1 = _mm256_fmadd_pd(d1, d1, s1);
            s2 = _mm256_fmadd_pd(d2, d2, s2);
            s3 = _mm256_fmadd_pd(d3, d3, s3);
            i += 16;
        }
        let sum256 = _mm256_add_pd(_mm256_add_pd(s0, s1), _mm256_add_pd(s2, s3));
        let mut buf = [0.0f64; 4];
        _mm256_storeu_pd(buf.as_mut_ptr(), sum256);
        let mut total = (buf[0] + buf[1]) + (buf[2] + buf[3]);
        while i < len {
            let d = *pa.add(i) - *pb.add(i);
            total += d * d;
            i += 1;
        }
        total
    }
}
