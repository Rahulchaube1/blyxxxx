use super::*;
use blyx_ast::Span;
use std::collections::{BTreeSet, HashSet};

pub(super) type Observer<'a> = dyn FnMut(&[DebugFrame]) -> Result<(), String> + 'a;

pub(super) struct SourcePoint {
    pc: usize,
    span: Span,
    locals: Vec<(String, u32)>,
}

#[derive(Clone)]
pub struct DebugVariable {
    pub name: String,
    pub value: String,
    pub ty: &'static str,
}

#[derive(Clone)]
pub struct DebugFrame {
    pub function: String,
    pub span: Span,
    pub locals: Vec<DebugVariable>,
}

impl FnCompiler<'_> {
    pub(super) fn record_statement(&mut self, stmt: &Stmt) {
        let Some(points) = &mut self.points else { return };
        let Some(span) = crate::source_location::statement_span(stmt) else { return };
        let mut seen = HashSet::new();
        let locals = self
            .scopes
            .iter()
            .rev()
            .flat_map(|s| s.iter().rev())
            .filter(|s| seen.insert(s.name.as_str()))
            .map(|s| (s.name.clone(), s.slot))
            .collect();
        points.push(SourcePoint { pc: self.code.len(), span, locals });
        self.emit(Op::SourcePoint);
    }
}

impl CompiledProgram {
    pub fn breakable_lines(&self) -> BTreeSet<usize> {
        self.functions.iter().flat_map(|f| f.points.iter().map(|p| p.span.line)).collect()
    }
}

impl<'a> Vm<'a> {
    pub fn set_observer(&mut self, observer: impl FnMut(&[DebugFrame]) -> Result<(), String> + 'a) {
        self.observer = Some(Box::new(observer));
    }
    pub(super) fn debug_frames(&self, current: usize, pc: usize) -> Vec<DebugFrame> {
        let mut result = Vec::new();
        for (depth, frame) in self.frames.iter().rev().enumerate() {
            let (func, ip) = if depth == 0 {
                (&self.program.functions[current], pc)
            } else {
                (&self.program.functions[frame.fn_idx], frame.ip.saturating_sub(1))
            };
            let index = func.points.partition_point(|p| p.pc <= ip);
            let Some(p) = index.checked_sub(1).and_then(|i| func.points.get(i)) else { continue };
            let locals = p
                .locals
                .iter()
                .map(|(name, slot)| {
                    let v = &self.stack[frame.base + *slot as usize];
                    let (ty, value) = match v {
                        Value::Unit => ("unit", "()".to_owned()),
                        Value::Int(n) => ("i64", n.to_string()),
                        Value::Float(n) => ("f64", n.to_string()),
                        Value::Bool(b) => ("bool", b.to_string()),
                        Value::Str(s) => {
                            ("str", format!("{:?}", s.chars().take(256).collect::<String>()))
                        }
                        Value::Vector(v) => (
                            "vector",
                            if v.len() > 16 {
                                format!("{:?} … ({} entries)", &v[..16], v.len())
                            } else {
                                format!("{v:?}")
                            },
                        ),
                    };
                    DebugVariable { name: name.clone(), ty, value }
                })
                .collect();
            result.push(DebugFrame { function: func.name.clone(), span: p.span, locals });
        }
        result
    }
}
