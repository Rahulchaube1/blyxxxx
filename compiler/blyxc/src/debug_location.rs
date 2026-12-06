//! Original user locations shared by the bytecode debugger and direct ELF emitter.
use blyx_ast::{Expr, Span, Stmt};

fn expression_span(e: &Expr) -> Span {
    use Expr::*;
    match e {
        Block(b) => b.span,
        Binary(_, left, _, _) | Call(left, _, _) => expression_span(left),
        Assign { target, .. } | AssignOp { target, .. } => expression_span(target),
        Literal(_, s)
        | Ident(_, s)
        | Try(_, s)
        | TupleLit(_, s)
        | ArrayLit(_, s)
        | Neg(_, s)
        | Return(_, s)
        | Unary(_, _, s) => *s,
        If { span, .. }
        | While { span, .. }
        | For { span, .. }
        | Generate { span, .. }
        | Reason { span, .. }
        | Orchestrate { span, .. }
        | TaskExpr { span, .. }
        | Match { span, .. }
        | Loop { span, .. }
        | Break { span, .. }
        | Continue { span, .. }
        | Closure { span, .. }
        | Range { span, .. }
        | Cast { span, .. }
        | StructLit { span, .. }
        | ArrayRepeat { span, .. }
        | MacroCall { span, .. }
        | Reference { span, .. }
        | Deref { span, .. }
        | Path { span, .. }
        | As { span, .. } => *span,
    }
}

pub fn statement_span(stmt: &Stmt) -> Option<Span> {
    Some(match stmt {
        Stmt::Let { span, .. }
        | Stmt::Break(_, span)
        | Stmt::Continue(span)
        | Stmt::Return(_, span) => *span,
        Stmt::Expr(e) | Stmt::Semi(e) => expression_span(e),
        Stmt::Item(_) => return None,
    })
}
