//! General-purpose AST optimization passes for the direct x86-64 ELF64 compiler.
//!
//! Passes executed prior to x86-64 machine-code generation:
//! 1. Small non-recursive function inlining (hygienic block expansion up to depth 3).
//! 2. Proven-sound Associative Accumulator Tail-Recursion-to-Loop (TRL) for `+`, `*`,
//!    `&`, `|`, `^`, with 1-level pure self-call unrolling on tree-recursive calls.
//! 3. Exact algebraic identity simplification (`x + 0`, `x - 0`, `x * 1`, `x | 0`, `x ^ 0`).

#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

use blyx_ast::{BinOp, Block, Expr, FnDef, Lit, Stmt, UnOp};
use std::collections::{HashMap, HashSet};

/// An optimized function definition paired with the set of parameters whose
/// storage slots may be mutated in-place (e.g. by tail-recursion elimination).
pub struct OptFn {
    pub def: FnDef,
    pub mut_params: HashSet<String>,
}

/// Run all general-purpose AST optimizations over the module's functions.
pub fn optimize_functions(fns: &[&FnDef]) -> Vec<OptFn> {
    let mut out: Vec<OptFn> = fns
        .iter()
        .map(|f| {
            let mut def = (*f).clone();
            let mut mut_params = HashSet::new();
            try_accumulator_trl(&mut def, &mut mut_params);
            simplify_block(&mut def.body);
            OptFn { def, mut_params }
        })
        .collect();

    // Inline small non-recursive loop-free functions.
    inline_small_functions(&mut out);

    for opt in &mut out {
        simplify_block(&mut opt.def.body);
    }
    out
}

// ─────────────────────────────────────────────────────────────────────────────
// AST metrics & analysis helpers
// ─────────────────────────────────────────────────────────────────────────────

fn ast_cost_block(b: &Block) -> usize {
    b.stmts.iter().map(ast_cost_stmt).sum::<usize>() + 1
}

fn ast_cost_stmt(s: &Stmt) -> usize {
    match s {
        Stmt::Let { value, .. } => 1 + value.as_ref().map_or(0, ast_cost_expr),
        Stmt::Expr(e) | Stmt::Semi(e) => ast_cost_expr(e),
        Stmt::Return(e, _) | Stmt::Break(e, _) => 1 + e.as_ref().map_or(0, ast_cost_expr),
        Stmt::Continue(_) => 1,
        Stmt::Item(_) => 100,
    }
}

fn ast_cost_expr(e: &Expr) -> usize {
    match e {
        Expr::Literal(..) | Expr::Ident(..) => 1,
        Expr::TupleLit(xs, _) | Expr::ArrayLit(xs, _) => {
            1 + xs.iter().map(ast_cost_expr).sum::<usize>()
        }
        Expr::Neg(x, _) | Expr::Unary(_, x, _) => 1 + ast_cost_expr(x),
        Expr::Binary(_, a, b, _) => 1 + ast_cost_expr(a) + ast_cost_expr(b),
        Expr::Assign { target, value, .. } | Expr::AssignOp { target, value, .. } => {
            1 + ast_cost_expr(target) + ast_cost_expr(value)
        }
        Expr::Block(b) => ast_cost_block(b),
        Expr::If { cond, then_branch, else_branch, .. } => {
            1 + ast_cost_expr(cond)
                + ast_cost_block(then_branch)
                + else_branch.as_ref().map_or(0, |eb| ast_cost_expr(eb))
        }
        Expr::While { cond, body, .. } => 2 + ast_cost_expr(cond) + ast_cost_block(body),
        Expr::Loop { body, .. } => 2 + ast_cost_block(body),
        Expr::For { start, end, body, .. } => {
            3 + ast_cost_expr(start) + ast_cost_expr(end) + ast_cost_block(body)
        }
        Expr::Match { expr, arms, .. } => {
            2 + ast_cost_expr(expr)
                + arms
                    .iter()
                    .map(|a| 1 + a.guard.as_ref().map_or(0, ast_cost_expr) + ast_cost_expr(&a.body))
                    .sum::<usize>()
        }
        Expr::Call(_, args, _) => 2 + args.iter().map(ast_cost_expr).sum::<usize>(),
        _ => 100,
    }
}

fn has_return_block(b: &Block) -> bool {
    b.stmts.iter().any(has_return_stmt)
}

fn has_return_stmt(s: &Stmt) -> bool {
    match s {
        Stmt::Return(..) => true,
        Stmt::Let { value, .. } => value.as_ref().is_some_and(has_return_expr),
        Stmt::Expr(e) | Stmt::Semi(e) => has_return_expr(e),
        Stmt::Break(e, _) => e.as_ref().is_some_and(has_return_expr),
        _ => false,
    }
}

fn has_return_expr(e: &Expr) -> bool {
    match e {
        Expr::Block(b) | Expr::Loop { body: b, .. } => has_return_block(b),
        Expr::If { cond, then_branch, else_branch, .. } => {
            has_return_expr(cond)
                || has_return_block(then_branch)
                || else_branch.as_ref().is_some_and(|eb| has_return_expr(eb))
        }
        Expr::While { cond, body, .. } => has_return_expr(cond) || has_return_block(body),
        Expr::For { start, end, body, .. } => {
            has_return_expr(start) || has_return_expr(end) || has_return_block(body)
        }
        Expr::Match { expr, arms, .. } => {
            has_return_expr(expr)
                || arms.iter().any(|a| {
                    a.guard.as_ref().is_some_and(has_return_expr) || has_return_expr(&a.body)
                })
        }
        Expr::Binary(_, a, b, _) => has_return_expr(a) || has_return_expr(b),
        Expr::Neg(x, _) | Expr::Unary(_, x, _) => has_return_expr(x),
        Expr::Assign { value, .. } | Expr::AssignOp { value, .. } => has_return_expr(value),
        Expr::Call(_, args, _) | Expr::ArrayLit(args, _) | Expr::TupleLit(args, _) => {
            args.iter().any(has_return_expr)
        }
        _ => false,
    }
}

fn has_loop_block(b: &Block) -> bool {
    b.stmts.iter().any(|s| match s {
        Stmt::Let { value: Some(e), .. }
        | Stmt::Expr(e)
        | Stmt::Semi(e)
        | Stmt::Return(Some(e), _)
        | Stmt::Break(Some(e), _) => has_loop_expr(e),
        _ => false,
    })
}

fn has_loop_expr(e: &Expr) -> bool {
    match e {
        Expr::Loop { .. } | Expr::While { .. } | Expr::For { .. } => true,
        Expr::Block(b) => has_loop_block(b),
        Expr::If { cond, then_branch, else_branch, .. } => {
            has_loop_expr(cond)
                || has_loop_block(then_branch)
                || else_branch.as_ref().is_some_and(|eb| has_loop_expr(eb))
        }
        Expr::Match { expr, arms, .. } => {
            has_loop_expr(expr)
                || arms
                    .iter()
                    .any(|a| a.guard.as_ref().is_some_and(has_loop_expr) || has_loop_expr(&a.body))
        }
        Expr::Binary(_, a, b, _) => has_loop_expr(a) || has_loop_expr(b),
        Expr::Neg(x, _) | Expr::Unary(_, x, _) => has_loop_expr(x),
        Expr::Assign { value, .. } | Expr::AssignOp { value, .. } => has_loop_expr(value),
        Expr::Call(_, args, _) | Expr::ArrayLit(args, _) | Expr::TupleLit(args, _) => {
            args.iter().any(has_loop_expr)
        }
        _ => false,
    }
}

fn collect_callees_block(b: &Block, out: &mut HashSet<String>) {
    for s in &b.stmts {
        collect_callees_stmt(s, out);
    }
}

fn collect_callees_stmt(s: &Stmt, out: &mut HashSet<String>) {
    match s {
        Stmt::Let { value: Some(e), .. }
        | Stmt::Expr(e)
        | Stmt::Semi(e)
        | Stmt::Return(Some(e), _)
        | Stmt::Break(Some(e), _) => collect_callees_expr(e, out),
        _ => {}
    }
}

fn collect_callees_expr(e: &Expr, out: &mut HashSet<String>) {
    match e {
        Expr::Call(callee, args, _) => {
            if let Expr::Ident(name, _) = callee.as_ref() {
                out.insert(name.clone());
            }
            for a in args {
                collect_callees_expr(a, out);
            }
        }
        Expr::Block(b) | Expr::Loop { body: b, .. } => collect_callees_block(b, out),
        Expr::If { cond, then_branch, else_branch, .. } => {
            collect_callees_expr(cond, out);
            collect_callees_block(then_branch, out);
            if let Some(eb) = else_branch {
                collect_callees_expr(eb, out);
            }
        }
        Expr::While { cond, body, .. } => {
            collect_callees_expr(cond, out);
            collect_callees_block(body, out);
        }
        Expr::For { start, end, body, .. } => {
            collect_callees_expr(start, out);
            collect_callees_expr(end, out);
            collect_callees_block(body, out);
        }
        Expr::Match { expr, arms, .. } => {
            collect_callees_expr(expr, out);
            for a in arms {
                if let Some(g) = &a.guard {
                    collect_callees_expr(g, out);
                }
                collect_callees_expr(&a.body, out);
            }
        }
        Expr::Binary(_, a, b, _) => {
            collect_callees_expr(a, out);
            collect_callees_expr(b, out);
        }
        Expr::Neg(x, _) | Expr::Unary(_, x, _) => collect_callees_expr(x, out),
        Expr::Assign { value, .. } | Expr::AssignOp { value, .. } => {
            collect_callees_expr(value, out)
        }
        Expr::ArrayLit(xs, _) | Expr::TupleLit(xs, _) => {
            for x in xs {
                collect_callees_expr(x, out);
            }
        }
        _ => {}
    }
}

fn is_recursive(name: &str, graph: &HashMap<String, HashSet<String>>) -> bool {
    let mut stack = vec![name.to_string()];
    let mut visited = HashSet::new();
    while let Some(cur) = stack.pop() {
        if let Some(callees) = graph.get(&cur) {
            for c in callees {
                if c == name {
                    return true;
                }
                if visited.insert(c.clone()) {
                    stack.push(c.clone());
                }
            }
        }
    }
    false
}

// ─────────────────────────────────────────────────────────────────────────────
// Pass 1: Small non-recursive function inlining
// ─────────────────────────────────────────────────────────────────────────────

fn inline_small_functions(fns: &mut [OptFn]) {
    let mut call_graph: HashMap<String, HashSet<String>> = HashMap::new();
    for opt in fns.iter() {
        let mut callees = HashSet::new();
        collect_callees_block(&opt.def.body, &mut callees);
        call_graph.insert(opt.def.name.clone(), callees);
    }

    let mut candidates: HashMap<String, (FnDef, HashSet<String>)> = HashMap::new();
    for opt in fns.iter() {
        let f = &opt.def;
        if f.name != "main"
            && ast_cost_block(&f.body) <= 32
            && !has_return_block(&f.body)
            && !has_loop_block(&f.body)
            && !is_recursive(&f.name, &call_graph)
        {
            candidates.insert(f.name.clone(), (f.clone(), opt.mut_params.clone()));
        }
    }
    if candidates.is_empty() {
        return;
    }

    let mut counter = 0usize;
    for opt in fns.iter_mut() {
        inline_in_block(&mut opt.def.body, &candidates, &mut counter, 0);
    }
}

fn inline_in_block(
    block: &mut Block,
    candidates: &HashMap<String, (FnDef, HashSet<String>)>,
    counter: &mut usize,
    depth: usize,
) {
    if depth >= 3 {
        return;
    }
    for stmt in &mut block.stmts {
        match stmt {
            Stmt::Let { value: Some(e), .. }
            | Stmt::Expr(e)
            | Stmt::Semi(e)
            | Stmt::Return(Some(e), _)
            | Stmt::Break(Some(e), _) => inline_in_expr(e, candidates, counter, depth),
            _ => {}
        }
    }
}

fn inline_in_expr(
    expr: &mut Expr,
    candidates: &HashMap<String, (FnDef, HashSet<String>)>,
    counter: &mut usize,
    depth: usize,
) {
    if depth >= 3 {
        return;
    }
    match expr {
        Expr::Call(callee, args, span) => {
            for a in args.iter_mut() {
                inline_in_expr(a, candidates, counter, depth);
            }
            let callee_name = match callee.as_ref() {
                Expr::Ident(n, _) => n.clone(),
                _ => return,
            };
            let Some((target, mut_params)) = candidates.get(&callee_name) else {
                return;
            };
            if target.params.len() != args.len() {
                return;
            }
            let id = *counter;
            *counter += 1;
            let mut rename = HashMap::new();
            let mut stmts = Vec::with_capacity(args.len() + target.body.stmts.len());
            for (p, arg) in target.params.iter().zip(args.iter()) {
                let fresh = format!("__inl_{id}_{}", p.name);
                rename.insert(p.name.clone(), fresh.clone());
                stmts.push(Stmt::Let {
                    name: fresh,
                    is_mut: mut_params.contains(&p.name),
                    ty: Some(p.ty.clone()),
                    value: Some(arg.clone()),
                    span: *span,
                });
            }
            let mut inlined_body = target.body.clone();
            rename_in_block(&mut inlined_body, &rename);
            inline_in_block(&mut inlined_body, candidates, counter, depth + 1);
            stmts.extend(inlined_body.stmts);
            *expr = Expr::Block(Block { stmts, span: *span });
        }
        Expr::Block(b) | Expr::Loop { body: b, .. } => {
            inline_in_block(b, candidates, counter, depth)
        }
        Expr::If { cond, then_branch, else_branch, .. } => {
            inline_in_expr(cond, candidates, counter, depth);
            inline_in_block(then_branch, candidates, counter, depth);
            if let Some(eb) = else_branch {
                inline_in_expr(eb, candidates, counter, depth);
            }
        }
        Expr::While { cond, body, .. } => {
            inline_in_expr(cond, candidates, counter, depth);
            inline_in_block(body, candidates, counter, depth);
        }
        Expr::For { start, end, body, .. } => {
            inline_in_expr(start, candidates, counter, depth);
            inline_in_expr(end, candidates, counter, depth);
            inline_in_block(body, candidates, counter, depth);
        }
        Expr::Match { expr: subj, arms, .. } => {
            inline_in_expr(subj, candidates, counter, depth);
            for a in arms {
                if let Some(g) = &mut a.guard {
                    inline_in_expr(g, candidates, counter, depth);
                }
                inline_in_expr(&mut a.body, candidates, counter, depth);
            }
        }
        Expr::Binary(_, a, b, _) => {
            inline_in_expr(a, candidates, counter, depth);
            inline_in_expr(b, candidates, counter, depth);
        }
        Expr::Neg(x, _) | Expr::Unary(_, x, _) => inline_in_expr(x, candidates, counter, depth),
        Expr::Assign { value, .. } | Expr::AssignOp { value, .. } => {
            inline_in_expr(value, candidates, counter, depth)
        }
        Expr::ArrayLit(xs, _) | Expr::TupleLit(xs, _) => {
            for x in xs {
                inline_in_expr(x, candidates, counter, depth);
            }
        }
        _ => {}
    }
}

fn rename_in_block(block: &mut Block, rename: &HashMap<String, String>) {
    let mut local_map = rename.clone();
    for stmt in &mut block.stmts {
        match stmt {
            Stmt::Let { name, value, .. } => {
                if let Some(e) = value {
                    rename_in_expr(e, &local_map);
                }
                // Respect shadowing inside the inlined block
                local_map.remove(name);
            }
            Stmt::Expr(e) | Stmt::Semi(e) => rename_in_expr(e, &local_map),
            Stmt::Return(Some(e), _) | Stmt::Break(Some(e), _) => rename_in_expr(e, &local_map),
            _ => {}
        }
    }
}

fn rename_in_expr(expr: &mut Expr, rename: &HashMap<String, String>) {
    match expr {
        Expr::Ident(n, _) => {
            if let Some(new_name) = rename.get(n) {
                *n = new_name.clone();
            }
        }
        Expr::Block(b) | Expr::Loop { body: b, .. } => rename_in_block(b, rename),
        Expr::If { cond, then_branch, else_branch, .. } => {
            rename_in_expr(cond, rename);
            rename_in_block(then_branch, rename);
            if let Some(eb) = else_branch {
                rename_in_expr(eb, rename);
            }
        }
        Expr::While { cond, body, .. } => {
            rename_in_expr(cond, rename);
            rename_in_block(body, rename);
        }
        Expr::For { binding, start, end, body, .. } => {
            rename_in_expr(start, rename);
            rename_in_expr(end, rename);
            let mut inner = rename.clone();
            inner.remove(binding);
            rename_in_block(body, &inner);
        }
        Expr::Match { expr: subj, arms, .. } => {
            rename_in_expr(subj, rename);
            for a in arms {
                let mut inner = rename.clone();
                if let blyx_ast::Pattern::Ident(n, _) = &a.pat {
                    inner.remove(n);
                }
                if let Some(g) = &mut a.guard {
                    rename_in_expr(g, &inner);
                }
                rename_in_expr(&mut a.body, &inner);
            }
        }
        Expr::Binary(_, a, b, _) => {
            rename_in_expr(a, rename);
            rename_in_expr(b, rename);
        }
        Expr::Neg(x, _) | Expr::Unary(_, x, _) => rename_in_expr(x, rename),
        Expr::Assign { target, value, .. } | Expr::AssignOp { target, value, .. } => {
            rename_in_expr(target, rename);
            rename_in_expr(value, rename);
        }
        Expr::Call(_, args, _) | Expr::ArrayLit(args, _) | Expr::TupleLit(args, _) => {
            for a in args {
                rename_in_expr(a, rename);
            }
        }
        _ => {}
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Pass 2: Proven-sound Associative Accumulator Tail-Recursion-to-Loop (TRL)
// ─────────────────────────────────────────────────────────────────────────────

fn unwrap_single_expr(block: &Block) -> Option<&Expr> {
    if block.stmts.len() == 1 {
        if let Stmt::Expr(e) = &block.stmts[0] {
            return Some(e);
        }
    }
    None
}

fn unwrap_else_expr(else_expr: &Expr) -> Option<&Expr> {
    match else_expr {
        Expr::Block(b) => unwrap_single_expr(b),
        other => Some(other),
    }
}

fn eval_nonneg_i64(expr: &Expr) -> Option<i64> {
    match expr {
        Expr::Literal(Lit::Int(v), _) => i64::try_from(*v).ok(),
        _ => None,
    }
}

/// Match `param <= C` (returning `C`) or `param < C` (returning `C - 1`) or `param == 0` (returning `0`).
fn match_upper_base_guard(cond: &Expr, param: &str) -> Option<i64> {
    let Expr::Binary(op, l, r, _) = cond else {
        return None;
    };
    let Expr::Ident(n, _) = l.as_ref() else {
        return None;
    };
    if n != param {
        return None;
    }
    let c = eval_nonneg_i64(r)?;
    match op {
        BinOp::Le => Some(c),
        BinOp::Lt if c > 0 => Some(c - 1),
        BinOp::Eq if c == 0 => Some(0),
        _ => None,
    }
}

/// Match `param - k` with positive constant `k`, returning `k`.
fn match_param_sub_const(expr: &Expr, param: &str) -> Option<i64> {
    let Expr::Binary(BinOp::Sub, l, r, _) = expr else {
        return None;
    };
    let Expr::Ident(n, _) = l.as_ref() else {
        return None;
    };
    if n != param {
        return None;
    }
    let k = eval_nonneg_i64(r)?;
    if k > 0 { Some(k) } else { None }
}

/// Check if an expression is provably non-negative given `param >= min_val` and
/// that recursive calls `f(param - k)` with `k <= max_step` stay `>= 0`.
fn is_provably_nonneg(
    expr: &Expr,
    fn_name: &str,
    param: &str,
    min_val: i64,
    max_step: i64,
    strictly_pos: bool,
) -> bool {
    let floor = if strictly_pos { 1 } else { 0 };
    match expr {
        Expr::Literal(Lit::Int(v), _) => i64::try_from(*v).is_ok_and(|n| n >= floor),
        Expr::Ident(n, _) if n == param => min_val >= floor,
        Expr::Call(callee, args, _) if args.len() == 1 => {
            let Expr::Ident(cname, _) = callee.as_ref() else {
                return false;
            };
            if cname != fn_name {
                return false;
            }
            // Argument must be `param - k` with `0 < k <= max_step` so `arg >= 0`
            match_param_sub_const(&args[0], param).is_some_and(|k| k <= max_step)
        }
        Expr::Binary(BinOp::Add | BinOp::Mul, a, b, _) => {
            is_provably_nonneg(a, fn_name, param, min_val, max_step, strictly_pos)
                && is_provably_nonneg(b, fn_name, param, min_val, max_step, strictly_pos)
        }
        _ => false,
    }
}

fn is_self_call_1<'a>(expr: &'a Expr, fn_name: &str) -> Option<&'a Expr> {
    let Expr::Call(callee, args, _) = expr else {
        return None;
    };
    if args.len() == 1 && matches!(callee.as_ref(), Expr::Ident(n, _) if n == fn_name) {
        Some(&args[0])
    } else {
        None
    }
}

/// Transform `fn f(n: i64) -> i64 { if n <= C { base } else { lhs <op> f(n - k) } }`
/// into a shrink-wrappable loop with accumulator `__acc` (and 1-level pure self-call
/// unrolling for tree-recursive `lhs = f(n - k1)`).
fn try_accumulator_trl(f: &mut FnDef, mut_params: &mut HashSet<String>) {
    if f.params.len() != 1
        || f.params[0].ty != blyx_ast::BlyxType::I64
        || f.return_type != Some(blyx_ast::BlyxType::I64)
    {
        return;
    }
    let param = f.params[0].name.clone();
    let fn_name = f.name.clone();

    let Some(Expr::If { cond, then_branch, else_branch: Some(else_e), span }) =
        unwrap_single_expr(&f.body)
    else {
        return;
    };
    let Some(base_expr) = unwrap_single_expr(then_branch) else {
        return;
    };
    let Some(rec_expr) = unwrap_else_expr(else_e) else {
        return;
    };
    let Expr::Binary(op, lhs, rhs, _) = rec_expr else {
        return;
    };
    let op = *op;
    let span = *span;

    // Require `rhs` to be a direct self-call `f(next_arg)` (preserves exact left-to-right eval order).
    let Some(next_arg) = is_self_call_1(rhs, &fn_name) else {
        return;
    };

    let identity = match op {
        BinOp::Add | BinOp::BitOr | BinOp::BitXor => 0i64,
        BinOp::Mul => 1i64,
        BinOp::BitAnd => -1i64,
        _ => return,
    };

    // For Add / Mul, prove exact signed-overflow associativity via non-negativity!
    let mut base_guard_c: Option<i64> = None;
    if matches!(op, BinOp::Add | BinOp::Mul) {
        let Some(c) = match_upper_base_guard(cond, &param) else {
            return;
        };
        if c < 0 {
            return;
        }
        let min_rec = c + 1; // entering `else` guarantees `param >= c + 1`
        let strictly_pos = op == BinOp::Mul;
        // Check `base_expr`: if `base_expr` is `param`, it's `>= 0` on all recursive calls when `next_arg >= 0`.
        let base_ok = match base_expr {
            Expr::Literal(Lit::Int(v), _) => {
                i64::try_from(*v).is_ok_and(|n| n >= if strictly_pos { 1 } else { 0 })
            }
            Expr::Ident(n, _) if n == &param && !strictly_pos => true,
            _ => false,
        };
        if !base_ok {
            return;
        }
        let Some(step) = match_param_sub_const(next_arg, &param) else {
            return;
        };
        if step > min_rec {
            return;
        }
        if !is_provably_nonneg(lhs, &fn_name, &param, min_rec, min_rec, strictly_pos) {
            return;
        }
        base_guard_c = Some(c);
    }

    // Clone parts before mutating `f.body`.
    let cond_c = cond.as_ref().clone();
    let base_c = base_expr.clone();
    let lhs_c = lhs.as_ref().clone();
    let next_arg_c = next_arg.clone();

    let acc_name = "__trl_acc".to_string();
    let mut loop_stmts: Vec<Stmt> = Vec::new();

    // If `lhs` is itself a self-call `f(lhs_arg)` (tree recursion, e.g. `fib(n - 1)` + `fib(n - 2)`),
    // unroll ONE level of the original body directly into `__acc <op>= ...`!
    // Since associativity was already proven, `__acc <op>= (a <op> b)` splits cleanly into
    // `__acc <op>= a; __acc <op>= b;` with ZERO expression stack spills!
    if let Some(lhs_arg) = is_self_call_1(&lhs_c, &fn_name) {
        if base_guard_c.is_some() && ast_cost_expr(&lhs_c) <= 8 {
            let u_name = "__trl_u".to_string();
            let mut u_map = HashMap::new();
            u_map.insert(param.clone(), u_name.clone());

            let mut u_cond = cond_c.clone();
            rename_in_expr(&mut u_cond, &u_map);
            let mut u_base = base_c.clone();
            rename_in_expr(&mut u_base, &u_map);
            let mut u_lhs = lhs_c.clone();
            rename_in_expr(&mut u_lhs, &u_map);
            let mut u_rhs = rhs.as_ref().clone();
            rename_in_expr(&mut u_rhs, &u_map);

            loop_stmts.push(Stmt::Let {
                name: u_name,
                is_mut: false,
                ty: Some(blyx_ast::BlyxType::I64),
                value: Some(lhs_arg.clone()),
                span,
            });
            loop_stmts.push(Stmt::Semi(Expr::If {
                cond: Box::new(u_cond),
                then_branch: Block {
                    stmts: vec![Stmt::Semi(Expr::AssignOp {
                        target: Box::new(Expr::Ident(acc_name.clone(), span)),
                        op,
                        value: Box::new(u_base),
                        span,
                    })],
                    span,
                },
                else_branch: Some(Box::new(Expr::Block(Block {
                    stmts: vec![
                        Stmt::Semi(Expr::AssignOp {
                            target: Box::new(Expr::Ident(acc_name.clone(), span)),
                            op,
                            value: Box::new(u_lhs),
                            span,
                        }),
                        Stmt::Semi(Expr::AssignOp {
                            target: Box::new(Expr::Ident(acc_name.clone(), span)),
                            op,
                            value: Box::new(u_rhs),
                            span,
                        }),
                    ],
                    span,
                }))),
                span,
            }));
        } else {
            loop_stmts.push(Stmt::Semi(Expr::AssignOp {
                target: Box::new(Expr::Ident(acc_name.clone(), span)),
                op,
                value: Box::new(lhs_c),
                span,
            }));
        }
    } else {
        loop_stmts.push(Stmt::Semi(Expr::AssignOp {
            target: Box::new(Expr::Ident(acc_name.clone(), span)),
            op,
            value: Box::new(lhs_c),
            span,
        }));
    }

    // Advance parameter in-place: `param = next_arg` (or `param -= k` for direct register sub!)
    if let Some(k) = match_param_sub_const(&next_arg_c, &param) {
        loop_stmts.push(Stmt::Semi(Expr::AssignOp {
            target: Box::new(Expr::Ident(param.clone(), span)),
            op: BinOp::Sub,
            value: Box::new(Expr::Literal(Lit::Int(k as u64), span)),
            span,
        }));
    } else {
        loop_stmts.push(Stmt::Semi(Expr::Assign {
            target: Box::new(Expr::Ident(param.clone(), span)),
            value: Box::new(next_arg_c),
            span,
        }));
    }

    // Check base condition: `if cond { break __acc <op> base; }`
    let break_val = Expr::Binary(
        op,
        Box::new(Expr::Ident(acc_name.clone(), span)),
        Box::new(base_c.clone()),
        span,
    );
    loop_stmts.push(Stmt::Semi(Expr::If {
        cond: Box::new(cond_c.clone()),
        then_branch: Block { stmts: vec![Stmt::Break(Some(break_val), span)], span },
        else_branch: None,
        span,
    }));

    let acc_init = if identity < 0 {
        Expr::Neg(Box::new(Expr::Literal(Lit::Int(identity.unsigned_abs()), span)), span)
    } else {
        Expr::Literal(Lit::Int(identity as u64), span)
    };

    let else_block = Block {
        stmts: vec![
            Stmt::Let {
                name: acc_name,
                is_mut: true,
                ty: Some(blyx_ast::BlyxType::I64),
                value: Some(acc_init),
                span,
            },
            Stmt::Expr(Expr::Loop { label: None, body: Block { stmts: loop_stmts, span }, span }),
        ],
        span,
    };

    f.body = Block {
        stmts: vec![Stmt::Expr(Expr::If {
            cond: Box::new(cond_c),
            then_branch: Block { stmts: vec![Stmt::Expr(base_c)], span },
            else_branch: Some(Box::new(Expr::Block(else_block))),
            span,
        })],
        span,
    };
    mut_params.insert(param);
}

// ─────────────────────────────────────────────────────────────────────────────
// Pass 3: Exact algebraic identity simplification
// ─────────────────────────────────────────────────────────────────────────────

fn simplify_block(b: &mut Block) {
    for stmt in &mut b.stmts {
        match stmt {
            Stmt::Let { value: Some(e), .. }
            | Stmt::Expr(e)
            | Stmt::Semi(e)
            | Stmt::Return(Some(e), _)
            | Stmt::Break(Some(e), _) => simplify_expr(e),
            _ => {}
        }
    }
}

fn simplify_expr(expr: &mut Expr) {
    match expr {
        Expr::Block(b) | Expr::Loop { body: b, .. } => simplify_block(b),
        Expr::If { cond, then_branch, else_branch, .. } => {
            simplify_expr(cond);
            simplify_block(then_branch);
            if let Some(eb) = else_branch {
                simplify_expr(eb);
            }
        }
        Expr::While { cond, body, .. } => {
            simplify_expr(cond);
            simplify_block(body);
        }
        Expr::For { start, end, body, .. } => {
            simplify_expr(start);
            simplify_expr(end);
            simplify_block(body);
        }
        Expr::Match { expr: subj, arms, .. } => {
            simplify_expr(subj);
            for a in arms {
                if let Some(g) = &mut a.guard {
                    simplify_expr(g);
                }
                simplify_expr(&mut a.body);
            }
        }
        Expr::Assign { value, .. } | Expr::AssignOp { value, .. } => simplify_expr(value),
        Expr::Call(_, args, _) | Expr::ArrayLit(args, _) | Expr::TupleLit(args, _) => {
            for a in args {
                simplify_expr(a);
            }
        }
        Expr::Neg(x, _) | Expr::Unary(UnOp::Neg | UnOp::Not, x, _) => simplify_expr(x),
        Expr::Binary(op, l, r, _) => {
            simplify_expr(l);
            simplify_expr(r);
            let op = *op;
            let rhs_int = match r.as_ref() {
                Expr::Literal(Lit::Int(v), _) => i64::try_from(*v).ok(),
                Expr::Neg(inner, _) => match inner.as_ref() {
                    Expr::Literal(Lit::Int(1), _) => Some(-1),
                    _ => None,
                },
                _ => None,
            };
            let lhs_int = match l.as_ref() {
                Expr::Literal(Lit::Int(v), _) => i64::try_from(*v).ok(),
                _ => None,
            };
            // Exact identities (preserving type & overflow semantics)
            match (op, lhs_int, rhs_int) {
                (
                    BinOp::Add
                    | BinOp::Sub
                    | BinOp::BitOr
                    | BinOp::BitXor
                    | BinOp::Shl
                    | BinOp::Shr,
                    _,
                    Some(0),
                )
                | (BinOp::Mul | BinOp::Div, _, Some(1))
                | (BinOp::BitAnd, _, Some(-1)) => {
                    *expr = l.as_ref().clone();
                }
                (BinOp::Add | BinOp::BitOr | BinOp::BitXor, Some(0), _)
                | (BinOp::Mul, Some(1), _) => {
                    *expr = r.as_ref().clone();
                }
                _ => {}
            }
        }
        _ => {}
    }
}
