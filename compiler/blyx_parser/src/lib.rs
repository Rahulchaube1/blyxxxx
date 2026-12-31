use blyx_ast::*;
use blyx_lexer::{BlyxLexer, LexError, Span, Token, TokenKind};

#[derive(Debug, Clone)]
pub struct ParseError {
    pub message: String,
    pub span: Span,
    pub hint: Option<String>,
    pub code: Option<&'static str>,
}
pub type ParseResult<T> = Result<T, Vec<ParseError>>;

pub struct BlyxParser {
    tokens: Vec<Token>,
    pos: usize,
    errors: Vec<ParseError>,
}

impl BlyxParser {
    pub fn new(input: &str) -> Self {
        Self::with_tokens(BlyxLexer::new(input).tokenize())
    }
    pub fn with_file(input: &str, file: &str) -> Self {
        Self::with_tokens(BlyxLexer::with_file(input, file).tokenize())
    }
    pub fn with_tokens(mut tokens: Vec<Token>) -> Self {
        // Callers that assemble tokens themselves may omit the EOF sentinel.
        // A token stores only its starting line and column, so anchor a synthetic
        // EOF at the last known location. The lexer supplies the exact position.
        if !matches!(tokens.last().map(|t| &t.kind), Some(TokenKind::Eof)) {
            let span = tokens.last().map_or(Span::new(0, 0, 1, 1), |t| t.span);
            tokens.push(Token::new(TokenKind::Eof, span));
        }
        let mut errors = Vec::new();
        tokens.retain(|token| match token.kind {
            TokenKind::DocComment(_) => false,
            TokenKind::Error(cause) => {
                errors.push(ParseError {
                    message: cause.message().into(),
                    span: token.span,
                    hint: None,
                    code: None,
                });
                // An invalid literal occupies an expression slot during recovery. A comment doesn't.
                cause != LexError::UnterminatedBlockComment
            }
            _ => true,
        });
        Self { tokens, pos: 0, errors }
    }
    pub fn errors(&self) -> &[ParseError] {
        &self.errors
    }
    pub fn has_errors(&self) -> bool {
        !self.errors.is_empty()
    }
    fn peek(&self) -> &Token {
        self.tokens.get(self.pos).or_else(|| self.tokens.last()).expect("parser requires EOF token")
    }
    fn advance(&mut self) -> Token {
        let t = self.peek().clone();
        if !self.is_at_end() {
            self.pos += 1;
        }
        t
    }
    fn is_at_end(&self) -> bool {
        self.peek().kind == TokenKind::Eof
    }
    fn check(&self, kind: &TokenKind) -> bool {
        self.peek().kind == *kind
    }
    fn match_token(&mut self, kind: &TokenKind) -> bool {
        if self.check(kind) {
            self.advance();
            true
        } else {
            false
        }
    }
    fn error_at(&mut self, span: Span, message: impl Into<String>) {
        self.errors.push(ParseError { message: message.into(), span, hint: None, code: None });
    }
    fn error(&mut self, message: impl Into<String>) {
        self.error_at(self.peek().span, message);
    }
    fn expect(&mut self, kind: &TokenKind, message: &str) -> Option<Token> {
        if self.check(kind) {
            Some(self.advance())
        } else {
            self.error(message);
            None
        }
    }

    pub fn parse_file(&mut self, _path: &str) -> BlyxFile {
        let mut items = Vec::new();
        while !self.is_at_end() {
            if let Some(item) = self.parse_item() {
                items.push(item);
            } else {
                self.sync_item();
            }
        }
        BlyxFile { items }
    }
    fn sync_item(&mut self) {
        if !self.is_at_end() {
            self.advance();
        }
        while !self.is_at_end() {
            match self.peek().kind {
                TokenKind::Fn
                | TokenKind::Struct
                | TokenKind::Enum
                | TokenKind::Trait
                | TokenKind::Impl
                | TokenKind::Actor
                | TokenKind::Task
                | TokenKind::Pub
                | TokenKind::Use
                | TokenKind::Mod
                | TokenKind::Const
                | TokenKind::Type => return,
                _ => {
                    self.advance();
                }
            }
        }
    }
    fn sync_stmt(&mut self) {
        while !self.is_at_end() {
            if self.match_token(&TokenKind::Semi) {
                return;
            }
            if matches!(
                self.peek().kind,
                TokenKind::RBrace
                    | TokenKind::Let
                    | TokenKind::Return
                    | TokenKind::Break
                    | TokenKind::Continue
                    | TokenKind::If
                    | TokenKind::While
                    | TokenKind::For
                    | TokenKind::Loop
            ) {
                return;
            }
            self.advance();
        }
    }

    fn parse_item(&mut self) -> Option<Item> {
        let is_pub = self.match_token(&TokenKind::Pub);
        let is_async = self.match_token(&TokenKind::Async);
        match self.peek().kind {
            TokenKind::Fn => self.parse_fn(is_pub, is_async).map(Item::Fn),
            TokenKind::Struct => self.parse_struct(is_pub).map(Item::Struct),
            TokenKind::Enum => self.parse_enum(is_pub).map(Item::Enum),
            TokenKind::Trait => self.parse_trait(is_pub).map(Item::Trait),
            TokenKind::Impl => self.parse_impl().map(Item::Impl),
            TokenKind::Actor => self.parse_actor(is_pub).map(Item::Actor),
            TokenKind::Task => self.parse_task_item(is_pub).map(Item::Task),
            TokenKind::Use => self.parse_use(is_pub).map(Item::Use),
            TokenKind::Mod => self.parse_mod(is_pub).map(Item::Mod),
            TokenKind::Const => self.parse_const(is_pub).map(Item::Const),
            TokenKind::Type => self.parse_type_alias(is_pub).map(Item::TypeAlias),
            _ => {
                self.error("Expected an item");
                None
            }
        }
    }
    fn parse_fn(&mut self, is_pub: bool, is_async: bool) -> Option<FnDef> {
        let span = self.advance().span;
        let name = self.parse_ident()?;
        let generics = self.parse_generics();
        self.expect(&TokenKind::LParen, "Expected '(' after function name")?;
        let params = self.parse_params();
        self.expect(&TokenKind::RParen, "Expected ')' after parameters")?;
        let return_type =
            if self.match_token(&TokenKind::Arrow) { Some(self.parse_type()) } else { None };
        let body = self.parse_block()?;
        Some(FnDef { name, generics, params, return_type, body, is_pub, is_async, span })
    }
    fn parse_params(&mut self) -> Vec<Param> {
        let mut v = Vec::new();
        while !self.check(&TokenKind::RParen) && !self.is_at_end() {
            if let Some(p) = self.parse_param() {
                v.push(p)
            }
            if !self.match_token(&TokenKind::Comma) {
                break;
            }
        }
        v
    }
    fn parse_param(&mut self) -> Option<Param> {
        let span = self.peek().span;
        let name = self.parse_ident()?;
        self.expect(&TokenKind::Colon, "Expected ':' after parameter name")?;
        let ty = self.parse_type();
        Some(Param { name, ty, span })
    }
    fn parse_generics(&mut self) -> Vec<GenericParam> {
        let mut v = Vec::new();
        if !self.match_token(&TokenKind::Lt) {
            return v;
        }
        while !self.check(&TokenKind::Gt) && !self.is_at_end() {
            let span = self.peek().span;
            if let Some(name) = self.parse_ident() {
                let mut bounds = Vec::new();
                if self.match_token(&TokenKind::Colon) {
                    if let Some(b) = self.parse_ident() {
                        bounds.push(b)
                    }
                }
                v.push(GenericParam { name, bounds, span })
            } else {
                self.sync_stmt();
                break;
            }
            if !self.match_token(&TokenKind::Comma) {
                break;
            }
        }
        self.expect(&TokenKind::Gt, "Expected '>' after generic parameters");
        v
    }
    fn parse_type(&mut self) -> BlyxType {
        let name = match self.peek().kind.clone() {
            TokenKind::Ident(n) => {
                self.advance();
                n
            }
            TokenKind::SelfKw => {
                self.advance();
                return BlyxType::SelfType;
            }
            _ => {
                self.error("Expected a type");
                return BlyxType::Inferred;
            }
        };
        match name.as_str() {
            "u8" => BlyxType::U8,
            "u16" => BlyxType::U16,
            "u32" => BlyxType::U32,
            "u64" => BlyxType::U64,
            "u128" => BlyxType::U128,
            "i8" => BlyxType::I8,
            "i16" => BlyxType::I16,
            "i32" => BlyxType::I32,
            "i64" => BlyxType::I64,
            "i128" => BlyxType::I128,
            "f16" => BlyxType::F16,
            "f32" => BlyxType::F32,
            "f64" => BlyxType::F64,
            "bool" => BlyxType::Bool,
            "char" => BlyxType::Char,
            "str" => BlyxType::Str,
            "String" => BlyxType::String,
            "usize" => BlyxType::Usize,
            "isize" => BlyxType::Isize,
            "unit" => BlyxType::Unit,
            _ => BlyxType::Named(name, Vec::new()),
        }
    }
    fn parse_struct(&mut self, is_pub: bool) -> Option<StructDef> {
        let span = self.advance().span;
        let name = self.parse_ident()?;
        let mut fields = Vec::new();
        if self.match_token(&TokenKind::LBrace) {
            while !self.check(&TokenKind::RBrace) && !self.is_at_end() {
                if let Some(f) = self.parse_param() {
                    fields.push(f)
                }
                if !self.match_token(&TokenKind::Comma) {
                    break;
                }
            }
            self.expect(&TokenKind::RBrace, "Expected '}' after struct fields");
        }
        Some(StructDef { name, fields, is_pub, span })
    }
    fn parse_enum(&mut self, is_pub: bool) -> Option<EnumDef> {
        let span = self.advance().span;
        let name = self.parse_ident()?;
        let mut variants = Vec::new();
        if self.match_token(&TokenKind::LBrace) {
            while !self.check(&TokenKind::RBrace) && !self.is_at_end() {
                if let Some(v) = self.parse_ident() {
                    variants.push(v)
                } else {
                    break;
                }
                if !self.match_token(&TokenKind::Comma) {
                    break;
                }
            }
            self.expect(&TokenKind::RBrace, "Expected '}' after enum variants");
        }
        Some(EnumDef { name, variants, is_pub, span })
    }
    fn parse_trait(&mut self, is_pub: bool) -> Option<TraitDef> {
        let span = self.advance().span;
        let name = self.parse_ident()?;
        let mut methods = Vec::new();
        if self.match_token(&TokenKind::LBrace) {
            while !self.check(&TokenKind::RBrace) && !self.is_at_end() {
                if self.check(&TokenKind::Fn) {
                    if let Some(m) = self.parse_fn(false, false) {
                        methods.push(m)
                    }
                } else {
                    self.error("Expected trait method");
                    self.sync_stmt()
                }
            }
            self.expect(&TokenKind::RBrace, "Expected '}' after trait");
        }
        Some(TraitDef { name, methods, is_pub, span })
    }
    fn parse_impl(&mut self) -> Option<ImplBlock> {
        let span = self.advance().span;
        let first = self.parse_ident()?;
        let (trait_name, target_type) = if self.match_token(&TokenKind::For) {
            (Some(first), self.parse_ident()?)
        } else {
            (None, first)
        };
        let mut methods = Vec::new();
        if self.match_token(&TokenKind::LBrace) {
            while !self.check(&TokenKind::RBrace) && !self.is_at_end() {
                if self.check(&TokenKind::Fn) {
                    if let Some(m) = self.parse_fn(false, false) {
                        methods.push(m)
                    }
                } else {
                    self.error("Expected method in impl");
                    self.sync_stmt()
                }
            }
            self.expect(&TokenKind::RBrace, "Expected '}' after impl");
        }
        Some(ImplBlock { target_type, trait_name, methods, span })
    }
    fn parse_actor(&mut self, is_pub: bool) -> Option<ActorDef> {
        let span = self.advance().span;
        let name = self.parse_ident()?;
        let mut fields = Vec::new();
        if self.match_token(&TokenKind::LBrace) {
            while !self.check(&TokenKind::RBrace) && !self.is_at_end() {
                if self.check(&TokenKind::Fn) {
                    break;
                }
                if let Some(f) = self.parse_param() {
                    fields.push(f)
                } else {
                    break;
                }
                if !self.match_token(&TokenKind::Comma) {
                    break;
                }
            }
            self.expect(&TokenKind::RBrace, "Expected '}' after actor");
        }
        Some(ActorDef { name, fields, methods: Vec::new(), is_pub, span })
    }
    fn parse_task_item(&mut self, is_pub: bool) -> Option<TaskDef> {
        let span = self.advance().span;
        let name = self.parse_ident()?;
        self.expect(&TokenKind::LParen, "Expected '(' after task name")?;
        let params = self.parse_params();
        self.expect(&TokenKind::RParen, "Expected ')' after task parameters")?;
        let return_type =
            if self.match_token(&TokenKind::Arrow) { Some(self.parse_type()) } else { None };
        let body = self.parse_block()?;
        Some(TaskDef { name, params, return_type, body, is_pub, span })
    }
    fn parse_use(&mut self, _is_pub: bool) -> Option<UsePath> {
        let span = self.advance().span;
        let mut path = String::new();
        loop {
            match self.peek().kind.clone() {
                TokenKind::Ident(s) => {
                    if !path.is_empty() {
                        path.push_str("::")
                    }
                    path.push_str(&s);
                    self.advance();
                }
                _ => break,
            }
            if !self.match_token(&TokenKind::ColonColon) {
                break;
            }
        }
        self.match_token(&TokenKind::Semi);
        Some(UsePath { path, span })
    }
    fn parse_mod(&mut self, _is_pub: bool) -> Option<ModDef> {
        let span = self.advance().span;
        let name = self.parse_ident()?;
        self.match_token(&TokenKind::Semi);
        Some(ModDef { name, body: None, span })
    }
    fn parse_const(&mut self, _is_pub: bool) -> Option<ConstDef> {
        let span = self.advance().span;
        let name = self.parse_ident()?;
        self.expect(&TokenKind::Colon, "Expected ':' after const name")?;
        let ty = self.parse_type();
        self.expect(&TokenKind::Eq, "Expected '=' in const declaration")?;
        let value = self.parse_expr(0);
        self.match_token(&TokenKind::Semi);
        Some(ConstDef { name, ty, value, span })
    }
    fn parse_type_alias(&mut self, _is_pub: bool) -> Option<TypeAlias> {
        let span = self.advance().span;
        let name = self.parse_ident()?;
        self.expect(&TokenKind::Eq, "Expected '=' in type alias")?;
        let ty = self.parse_type();
        self.match_token(&TokenKind::Semi);
        Some(TypeAlias { name, ty, span })
    }
    fn parse_ident(&mut self) -> Option<String> {
        match self.peek().kind.clone() {
            TokenKind::Ident(n) => {
                self.advance();
                Some(n)
            }
            _ => {
                self.error("Expected identifier");
                None
            }
        }
    }
    fn parse_block(&mut self) -> Option<Block> {
        let span = self.peek().span;
        self.expect(&TokenKind::LBrace, "Expected '{'")?;
        let mut stmts = Vec::new();
        while !self.check(&TokenKind::RBrace) && !self.is_at_end() {
            if let Some(s) = self.parse_stmt() { stmts.push(s) } else { self.sync_stmt() }
        }
        self.expect(&TokenKind::RBrace, "Expected '}'")?;
        Some(Block { stmts, span })
    }
    fn parse_stmt(&mut self) -> Option<Stmt> {
        if self.match_token(&TokenKind::Let) {
            let span = self.peek().span;
            let is_mut = self.match_token(&TokenKind::Mut);
            let name = match self.parse_ident() {
                Some(n) => n,
                None => {
                    self.error("Expected identifier after 'let'");
                    return None;
                }
            };
            let ty =
                if self.match_token(&TokenKind::Colon) { Some(self.parse_type()) } else { None };
            let value =
                if self.match_token(&TokenKind::Eq) { Some(self.parse_expr(0)) } else { None };
            if value.is_none() && ty.is_none() {
                self.error_at(span, "Expected a type or initializer in let declaration")
            }
            self.match_token(&TokenKind::Semi);
            return Some(Stmt::Let { name, is_mut, ty, value, span });
        }
        if self.match_token(&TokenKind::Return) {
            let span = self.previous_span();
            let value = if self.check(&TokenKind::Semi) || self.check(&TokenKind::RBrace) {
                None
            } else {
                Some(self.parse_expr(0))
            };
            self.match_token(&TokenKind::Semi);
            return Some(Stmt::Return(value, span));
        }
        if self.match_token(&TokenKind::Break) {
            let span = self.previous_span();
            let value = if self.check(&TokenKind::Semi) || self.check(&TokenKind::RBrace) {
                None
            } else {
                Some(self.parse_expr(0))
            };
            self.match_token(&TokenKind::Semi);
            return Some(Stmt::Break(value, span));
        }
        if self.match_token(&TokenKind::Continue) {
            let span = self.previous_span();
            self.match_token(&TokenKind::Semi);
            return Some(Stmt::Continue(span));
        }
        let expr = self.parse_expr(0);
        if self.match_token(&TokenKind::Semi) {
            Some(Stmt::Semi(expr))
        } else {
            if !self.check(&TokenKind::RBrace)
                && !self.is_at_end()
                && !matches!(
                    expr,
                    Expr::Block(_)
                        | Expr::If { .. }
                        | Expr::While { .. }
                        | Expr::For { .. }
                        | Expr::Loop { .. }
                        | Expr::Match { .. }
                )
            {
                self.error("Expected ';' between expressions");
            }
            Some(Stmt::Expr(expr))
        }
    }
    fn previous_span(&self) -> Span {
        self.tokens.get(self.pos.saturating_sub(1)).map(|t| t.span).unwrap_or_default()
    }
    fn parse_expr(&mut self, min_prec: u8) -> Expr {
        let mut left = self.parse_prefix();
        loop {
            let (op, prec) = match self.binary_operator() {
                Some(x) => x,
                None => break,
            };
            if prec < min_prec {
                break;
            }
            self.advance();
            let right = self.parse_expr(prec + 1);
            left = Expr::Binary(op, Box::new(left), Box::new(right), self.previous_span())
        }
        // Assignment has lower precedence than every binary operator and is right-associative.
        if min_prec == 0 {
            let op = match self.peek().kind {
                TokenKind::Eq => Some(None),
                TokenKind::PlusEq => Some(Some(BinOp::Add)),
                TokenKind::MinusEq => Some(Some(BinOp::Sub)),
                TokenKind::StarEq => Some(Some(BinOp::Mul)),
                TokenKind::SlashEq => Some(Some(BinOp::Div)),
                TokenKind::PercentEq => Some(Some(BinOp::Rem)),
                TokenKind::AmpEq => Some(Some(BinOp::BitAnd)),
                TokenKind::PipeEq => Some(Some(BinOp::BitOr)),
                TokenKind::CaretEq => Some(Some(BinOp::BitXor)),
                TokenKind::LtLtEq => Some(Some(BinOp::Shl)),
                TokenKind::GtGtEq => Some(Some(BinOp::Shr)),
                _ => None,
            };
            if let Some(op) = op {
                let span = self.advance().span;
                if !matches!(left, Expr::Ident(_, _)) {
                    self.error_at(span, "Assignment target must be a variable");
                }
                let value = Box::new(self.parse_expr(0));
                left = match op {
                    Some(op) => Expr::AssignOp { target: Box::new(left), op, value, span },
                    None => Expr::Assign { target: Box::new(left), value, span },
                };
            }
        }
        left
    }
    fn binary_operator(&self) -> Option<(BinOp, u8)> {
        Some(match self.peek().kind {
            TokenKind::PipePipe => (BinOp::Or, 1),
            TokenKind::AmpAmp => (BinOp::And, 2),
            TokenKind::EqEq => (BinOp::Eq, 3),
            TokenKind::BangEq => (BinOp::Ne, 3),
            TokenKind::Lt => (BinOp::Lt, 4),
            TokenKind::Gt => (BinOp::Gt, 4),
            TokenKind::LtEq => (BinOp::Le, 4),
            TokenKind::GtEq => (BinOp::Ge, 4),
            TokenKind::Pipe => (BinOp::BitOr, 5),
            TokenKind::Caret => (BinOp::BitXor, 6),
            TokenKind::Amp => (BinOp::BitAnd, 7),
            TokenKind::LtLt => (BinOp::Shl, 8),
            TokenKind::GtGt => (BinOp::Shr, 8),
            TokenKind::Plus => (BinOp::Add, 9),
            TokenKind::Minus => (BinOp::Sub, 9),
            TokenKind::Star => (BinOp::Mul, 10),
            TokenKind::Slash => (BinOp::Div, 10),
            TokenKind::Percent => (BinOp::Rem, 10),
            _ => return None,
        })
    }
    fn parse_prefix(&mut self) -> Expr {
        let t = self.peek().clone();
        match t.kind {
            TokenKind::Error(_) => {
                self.advance();
                Expr::default()
            }
            TokenKind::InvalidNumber => {
                self.error("Invalid or out-of-range numeric literal");
                self.advance();
                Expr::default()
            }
            TokenKind::IntLit(v) => {
                self.advance();
                Expr::Literal(Lit::Int(v), t.span)
            }
            TokenKind::FloatLit(v) => {
                self.advance();
                Expr::Literal(Lit::Float(v), t.span)
            }
            TokenKind::StringLit(s) => {
                self.advance();
                Expr::Literal(Lit::String(s), t.span)
            }
            TokenKind::CharLit(c) => {
                self.advance();
                Expr::Literal(Lit::Char(c), t.span)
            }
            TokenKind::BoolLit(value) => {
                self.advance();
                Expr::Literal(Lit::Bool(value), t.span)
            }
            TokenKind::Ident(n) => {
                self.advance();
                self.parse_postfix(Expr::Ident(n, t.span))
            }
            TokenKind::LParen => self.parse_paren_or_tuple(),
            TokenKind::LBrack => self.parse_array(),
            TokenKind::Minus => {
                self.advance();
                Expr::Neg(Box::new(self.parse_expr(11)), t.span)
            }
            TokenKind::Bang => {
                self.advance();
                Expr::Unary(UnOp::Not, Box::new(self.parse_expr(11)), t.span)
            }
            TokenKind::If => self.parse_if(),
            TokenKind::While => self.parse_while(),
            TokenKind::For => self.parse_for(),
            TokenKind::Match => self.parse_match(),
            TokenKind::Loop => self.parse_loop(),
            TokenKind::Generate => self.parse_ai_call(true),
            TokenKind::Reason => self.parse_ai_call(false),
            TokenKind::Orchestrate => self.parse_orchestrate(),
            TokenKind::Pipe => self.parse_closure(false),
            TokenKind::Async => {
                self.advance();
                if self.check(&TokenKind::Pipe) {
                    self.parse_closure(true)
                } else {
                    self.error("Expected closure after 'async'");
                    Expr::default()
                }
            }
            TokenKind::LBrace => self.parse_block().map(Expr::Block).unwrap_or_default(),
            _ => {
                self.error("Expected expression");
                self.advance();
                Expr::default()
            }
        }
    }
    fn parse_postfix(&mut self, mut expr: Expr) -> Expr {
        loop {
            if self.match_token(&TokenKind::LParen) {
                let mut args = Vec::new();
                while !self.check(&TokenKind::RParen) && !self.is_at_end() {
                    args.push(self.parse_expr(0));
                    if !self.match_token(&TokenKind::Comma) {
                        break;
                    }
                }
                let span = self.peek().span;
                self.expect(&TokenKind::RParen, "Expected ')' after arguments");
                expr = Expr::Call(Box::new(expr), args, span)
            } else if self.match_token(&TokenKind::Bang) {
                let span = self.previous_span();
                let name = match expr {
                    Expr::Ident(n, _) => n,
                    _ => "macro".into(),
                };
                // Built-in print and assertion macros use ordinary expression arguments, not lossy token counts.
                if matches!(name.as_str(), "print" | "println" | "assert" | "assert_eq") {
                    self.expect(&TokenKind::LParen, "Expected '(' after built-in macro");
                    let mut args = Vec::new();
                    while !self.check(&TokenKind::RParen) && !self.is_at_end() {
                        args.push(self.parse_expr(0));
                        if !self.match_token(&TokenKind::Comma) {
                            break;
                        }
                    }
                    self.expect(&TokenKind::RParen, "Expected ')' after macro arguments");
                    expr = Expr::Call(Box::new(Expr::Ident(format!("{name}!"), span)), args, span);
                    continue;
                }
                let args = if self.match_token(&TokenKind::LParen) {
                    let mut depth = 1usize;
                    let start = self.pos;
                    while !self.is_at_end() && depth > 0 {
                        if self.check(&TokenKind::LParen) {
                            depth += 1
                        } else if self.check(&TokenKind::RParen) {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        }
                        self.advance();
                    }
                    let count = self.pos.saturating_sub(start);
                    self.match_token(&TokenKind::RParen);
                    format!("{} tokens", count)
                } else {
                    String::new()
                };
                expr = Expr::MacroCall { name, bang: true, args, span }
            } else {
                break;
            }
        }
        expr
    }
    fn parse_paren_or_tuple(&mut self) -> Expr {
        let span = self.advance().span;
        if self.match_token(&TokenKind::RParen) {
            return Expr::TupleLit(Vec::new(), span);
        }
        let first = self.parse_expr(0);
        if self.match_token(&TokenKind::Comma) {
            let mut v = vec![first];
            while !self.check(&TokenKind::RParen) && !self.is_at_end() {
                v.push(self.parse_expr(0));
                if !self.match_token(&TokenKind::Comma) {
                    break;
                }
            }
            self.expect(&TokenKind::RParen, "Expected ')' after tuple");
            Expr::TupleLit(v, span)
        } else {
            self.expect(&TokenKind::RParen, "Expected ')'");
            first
        }
    }
    fn parse_array(&mut self) -> Expr {
        let span = self.advance().span;
        let mut v = Vec::new();
        while !self.check(&TokenKind::RBrack) && !self.is_at_end() {
            v.push(self.parse_expr(0));
            if !self.match_token(&TokenKind::Comma) {
                break;
            }
        }
        self.expect(&TokenKind::RBrack, "Expected ']' after array");
        Expr::ArrayLit(v, span)
    }
    fn parse_if(&mut self) -> Expr {
        let span = self.advance().span;
        let cond = self.parse_expr(0);
        let then_branch = self.parse_block().unwrap_or_default();
        let else_branch = if self.match_token(&TokenKind::Else) {
            if self.check(&TokenKind::If) {
                Some(Box::new(self.parse_if()))
            } else {
                Some(Box::new(Expr::Block(self.parse_block().unwrap_or_default())))
            }
        } else {
            None
        };
        Expr::If { cond: Box::new(cond), then_branch, else_branch, span }
    }
    fn parse_while(&mut self) -> Expr {
        let span = self.advance().span;
        let cond = self.parse_expr(0);
        let body = self.parse_block().unwrap_or_default();
        Expr::While { cond: Box::new(cond), body, span }
    }
    fn parse_for(&mut self) -> Expr {
        let span = self.advance().span;
        let binding = self.parse_ident().unwrap_or_default();
        self.expect(&TokenKind::In, "Expected 'in' after for loop variable");
        let start = self.parse_expr(0);
        let inclusive = if self.match_token(&TokenKind::DotDotEq) {
            true
        } else {
            self.expect(&TokenKind::DotDot, "Expected '..' or '..=' in for range");
            false
        };
        let end = self.parse_expr(0);
        let body = self.parse_block().unwrap_or_default();
        Expr::For { binding, start: Box::new(start), end: Box::new(end), inclusive, body, span }
    }
    fn parse_loop(&mut self) -> Expr {
        let span = self.advance().span;
        let body = self.parse_block().unwrap_or_default();
        Expr::Loop { body, label: None, span }
    }
    fn parse_match(&mut self) -> Expr {
        let span = self.advance().span;
        let value = self.parse_expr(0);
        self.expect(&TokenKind::LBrace, "Expected '{' after match expression");
        let mut arms = Vec::new();
        while !self.check(&TokenKind::RBrace) && !self.is_at_end() {
            let arm_span = self.peek().span;
            let pat = self.parse_pattern();
            let guard =
                if self.match_token(&TokenKind::If) { Some(self.parse_expr(0)) } else { None };
            self.expect(&TokenKind::FatArrow, "Expected '=>' in match arm");
            let body = self.parse_expr(0);
            arms.push(MatchArm { pat, guard, body, span: arm_span });
            if !self.match_token(&TokenKind::Comma) {
                break;
            }
        }
        self.expect(&TokenKind::RBrace, "Expected '}' after match arms");
        Expr::Match { expr: Box::new(value), arms, span }
    }
    fn parse_pattern(&mut self) -> Pattern {
        let t = self.peek().clone();
        match t.kind {
            TokenKind::Minus => {
                self.advance();
                match self.peek().kind.clone() {
                    TokenKind::IntLit(v) => {
                        self.advance();
                        let val = if v == (1u64 << 63) {
                            i64::MIN
                        } else if let Ok(pos) = i64::try_from(v) {
                            -pos
                        } else {
                            self.error("Negative integer pattern exceeds i64 range");
                            0
                        };
                        Pattern::NegInt(val, t.span)
                    }
                    _ => {
                        self.error("Expected integer literal after '-' in match pattern");
                        Pattern::Wildcard(t.span)
                    }
                }
            }
            TokenKind::IntLit(v) => {
                self.advance();
                Pattern::Literal(Lit::Int(v), t.span)
            }
            TokenKind::FloatLit(v) => {
                self.advance();
                Pattern::Literal(Lit::Float(v), t.span)
            }
            TokenKind::StringLit(s) => {
                self.advance();
                Pattern::Literal(Lit::String(s), t.span)
            }
            TokenKind::CharLit(c) => {
                self.advance();
                Pattern::Literal(Lit::Char(c), t.span)
            }
            TokenKind::BoolLit(value) => {
                self.advance();
                Pattern::Literal(Lit::Bool(value), t.span)
            }
            TokenKind::Ident(n) => {
                self.advance();
                if n == "_" { Pattern::Wildcard(t.span) } else { Pattern::Ident(n, t.span) }
            }
            TokenKind::LParen => {
                self.advance();
                let mut p = Vec::new();
                while !self.check(&TokenKind::RParen) && !self.is_at_end() {
                    p.push(self.parse_pattern());
                    if !self.match_token(&TokenKind::Comma) {
                        break;
                    }
                }
                self.expect(&TokenKind::RParen, "Expected ')' after pattern");
                Pattern::Tuple(p, t.span)
            }
            _ => {
                self.error("Expected match pattern");
                self.advance();
                Pattern::Wildcard(t.span)
            }
        }
    }
    fn parse_ai_call(&mut self, generate: bool) -> Expr {
        let span = self.advance().span;
        self.expect(&TokenKind::LParen, "Expected '(' after AI operation");
        let first = self.parse_expr(0);
        let second =
            if self.match_token(&TokenKind::Comma) { Some(self.parse_expr(0)) } else { None };
        self.expect(&TokenKind::RParen, "Expected ')' after AI operation");
        if generate {
            let prompt = second.unwrap_or_else(|| Expr::default());
            Expr::Generate { model: Box::new(first), prompt: Box::new(prompt), span }
        } else {
            Expr::Reason { context: Box::new(first), span }
        }
    }
    fn parse_orchestrate(&mut self) -> Expr {
        let span = self.advance().span;
        self.expect(&TokenKind::LParen, "Expected '(' after orchestrate");
        let mut agents = Vec::new();
        while !self.check(&TokenKind::RParen) && !self.is_at_end() {
            agents.push(self.parse_expr(0));
            if !self.match_token(&TokenKind::Comma) {
                break;
            }
        }
        self.expect(&TokenKind::RParen, "Expected ')' after orchestrate");
        Expr::Orchestrate { agents, task: Box::new(Expr::default()), span }
    }
    fn parse_closure(&mut self, is_async: bool) -> Expr {
        let span = self.peek().span;
        self.expect(&TokenKind::Pipe, "Expected '|'");
        let mut params = Vec::new();
        while !self.check(&TokenKind::Pipe) && !self.is_at_end() {
            let pspan = self.peek().span;
            if let Some(n) = self.parse_ident() {
                params.push(ClosureParam { name: n, ty: None, span: pspan })
            }
            if !self.match_token(&TokenKind::Comma) {
                break;
            }
        }
        self.expect(&TokenKind::Pipe, "Expected closing '|' in closure");
        let body = Box::new(self.parse_expr(0));
        Expr::Closure { params, body, is_async, is_move: false, span }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_documented_module_and_public_functions() {
        let src = "//! Module guide\n/// Adds two numbers\npub fn add(x: i64, y: i64) { x + y }\n/// Entry point\nfn main() { println(add(1, 2)); }";
        let mut parser = BlyxParser::new(src);
        let file = parser.parse_file("doc.blyx");
        assert!(parser.errors().is_empty(), "{:?}", parser.errors());
        assert_eq!(file.items.len(), 2);
    }

    #[test]
    fn surfaces_lexical_errors_at_the_opening_delimiter_even_in_recovery() {
        for (src, error, line, column) in [
            ("fn main() {}\n  /* outer /* inner */", LexError::UnterminatedBlockComment, 2, 3),
            ("fn main() {\n let λ = 'a; }", LexError::UnterminatedChar, 2, 10),
            ("fn main() {\n let x = \"hi", LexError::UnterminatedString, 2, 10),
            ("fn main() { custom!('xy'); }", LexError::InvalidCharLength, 1, 21),
        ] {
            let mut parser = BlyxParser::new(src);
            parser.parse_file("broken.blyx");
            assert!(
                parser.errors().iter().any(|e| e.message == error.message()
                    && (e.span.line, e.span.column) == (line, column)),
                "{:?}",
                parser.errors()
            );
        }
    }
    #[test]
    fn test_parse_fn() {
        let mut p = BlyxParser::new("fn main() {}");
        let a = p.parse_file("test.blyx");
        assert_eq!(p.errors().len(), 0);
        assert_eq!(a.items.len(), 1)
    }
    #[test]
    fn test_parse_async_fn() {
        let mut p = BlyxParser::new("async fn foo() {}");
        p.parse_file("test.blyx");
        assert_eq!(p.errors().len(), 0)
    }
    #[test]
    fn test_parse_struct() {
        let mut p = BlyxParser::new("struct Foo { x: i32 }");
        p.parse_file("test.blyx");
        assert_eq!(p.errors().len(), 0)
    }
    #[test]
    fn test_parse_actor() {
        let mut p = BlyxParser::new("actor Worker {}");
        p.parse_file("test.blyx");
        assert_eq!(p.errors().len(), 0)
    }
    #[test]
    fn test_parse_generate() {
        let mut p = BlyxParser::new("fn foo() { generate(m, p); }");
        p.parse_file("test.blyx");
        assert_eq!(p.errors().len(), 0)
    }
    #[test]
    fn test_parse_reason() {
        let mut p = BlyxParser::new("fn foo() { reason(ctx); }");
        p.parse_file("test.blyx");
        assert_eq!(p.errors().len(), 0)
    }
    #[test]
    fn test_parse_task() {
        let mut p = BlyxParser::new("task do_work() {}");
        p.parse_file("test.blyx");
        assert_eq!(p.errors().len(), 0)
    }
    #[test]
    fn test_parse_match() {
        let mut p = BlyxParser::new("fn foo() { match x { 1 => 2 } }");
        p.parse_file("test.blyx");
        assert_eq!(p.errors().len(), 0)
    }
    #[test]
    fn test_parse_closures() {
        let mut p = BlyxParser::new("fn foo() { let f = |x| x + 1; }");
        p.parse_file("test.blyx");
        assert_eq!(p.errors().len(), 0)
    }
    #[test]
    fn test_parse_let() {
        let mut p = BlyxParser::new("fn foo() { let mut x: i32 = 5; }");
        p.parse_file("test.blyx");
        assert_eq!(p.errors().len(), 0)
    }
    #[test]
    fn accepts_manually_supplied_tokens_without_an_eof_sentinel() {
        let mut empty = BlyxParser::with_tokens(Vec::new());
        assert!(empty.parse_file("empty.blyx").items.is_empty());
        assert!(!empty.has_errors());
        for (source, items, valid) in
            [("/// docs", 0, true), ("fn f() {}", 1, true), ("fn", 0, false)]
        {
            let mut tokens = BlyxLexer::new(source).tokenize();
            assert_eq!(tokens.pop().unwrap().kind, TokenKind::Eof);
            let mut parser = BlyxParser::with_tokens(tokens);
            assert_eq!(parser.parse_file("tokens.blyx").items.len(), items);
            assert_eq!(!parser.has_errors(), valid);
        }
    }
    #[test]
    fn test_parse_binary() {
        let mut p = BlyxParser::new("fn foo() { 1 + 2 * 3; }");
        p.parse_file("test.blyx");
        assert_eq!(p.errors().len(), 0)
    }
    #[test]
    fn test_parse_macro() {
        let mut p = BlyxParser::new("fn foo() { println!(\"hello\"); }");
        p.parse_file("test.blyx");
        assert_eq!(p.errors().len(), 0)
    }
    #[test]
    fn test_parse_if() {
        let mut p = BlyxParser::new("fn foo() { if true {} else {} }");
        p.parse_file("test.blyx");
        assert_eq!(p.errors().len(), 0)
    }
    #[test]
    fn test_parse_while() {
        let mut p = BlyxParser::new("fn foo() { while true {} }");
        p.parse_file("test.blyx");
        assert_eq!(p.errors().len(), 0)
    }
    #[test]
    fn test_error_recovery() {
        let mut p = BlyxParser::new("fn foo() { let = ; } fn bar() {}");
        let a = p.parse_file("test.blyx");
        assert!(p.errors().len() > 0);
        assert_eq!(a.items.len(), 2)
    }
}

#[cfg(test)]
mod paren_or_tuple_tests {
    use super::*;

    fn parse_expression(source: &str) -> Expr {
        let mut parser = BlyxParser::new(source);
        let expr = parser.parse_expr(0);
        assert!(!parser.has_errors(), "{source}: {:?}", parser.errors());
        assert!(parser.is_at_end(), "unconsumed tokens in {source}");
        expr
    }

    #[test]
    fn empty_parentheses_form_an_empty_tuple() {
        assert!(matches!(parse_expression("()"), Expr::TupleLit(items, _) if items.is_empty()));
    }

    #[test]
    fn parentheses_without_a_comma_preserve_the_inner_expression() {
        assert!(matches!(parse_expression("(x)"), Expr::Ident(name, _) if name == "x"));
    }

    #[test]
    fn a_comma_after_one_element_forms_a_singleton_tuple() {
        let Expr::TupleLit(items, _) = parse_expression("(x,)") else {
            panic!("expected a singleton tuple");
        };
        assert!(matches!(items.as_slice(), [Expr::Ident(name, _)] if name == "x"));
    }

    #[test]
    fn nested_tuple_with_trailing_comma_preserves_element_order() {
        let Expr::TupleLit(items, _) = parse_expression("((1, 2), 3,)") else {
            panic!("expected an outer tuple");
        };
        let [Expr::TupleLit(inner, _), Expr::Literal(Lit::Int(3), _)] = items.as_slice() else {
            panic!("expected the inner tuple followed by 3");
        };
        assert!(matches!(
            inner.as_slice(),
            [Expr::Literal(Lit::Int(1), _), Expr::Literal(Lit::Int(2), _)]
        ));
    }
}

#[cfg(test)]
mod assignment_tests {
    use super::*;

    #[test]
    fn preserves_mutability_semicolons_and_assignment_precedence() {
        let mut parser = BlyxParser::new("fn main() { let mut x = 0; x = 2 + 3 * 4; x }");
        let file = parser.parse_file("test.blyx");
        assert!(!parser.has_errors(), "{:?}", parser.errors());
        let Item::Fn(function) = &file.items[0] else {
            panic!("expected function");
        };
        assert!(matches!(&function.body.stmts[0], Stmt::Let { is_mut: true, .. }));
        let Stmt::Semi(Expr::Assign { value, .. }) = &function.body.stmts[1] else {
            panic!("expected assignment statement");
        };
        assert!(
            matches!(value.as_ref(), Expr::Binary(BinOp::Add, _, right, _) if matches!(right.as_ref(), Expr::Binary(BinOp::Mul, _, _, _)))
        );
        assert!(matches!(&function.body.stmts[2], Stmt::Expr(Expr::Ident(_, _))));
    }

    #[test]
    fn rejects_invalid_targets_and_missing_expression_separators() {
        for source in ["fn main() { 1 = 2; }", "fn main() { (a + b) += 2; }", "fn main() { 1 2 }"] {
            let mut parser = BlyxParser::new(source);
            parser.parse_file("test.blyx");
            assert!(parser.has_errors(), "{source}");
        }
    }

    #[test]
    fn parses_nested_if_else_chains_and_vector_literals() {
        let src = r#"
fn score(x: i64) -> i64 {
    let v = [1.0, 2.0, 3.0];
    if x < 0 {
        return -1;
    } else if x == 0 {
        return 0;
    } else {
        return 1;
    }
}
"#;
        let mut parser = BlyxParser::new(src);
        let file = parser.parse_file("nested.blyx");
        assert!(!parser.has_errors(), "{:?}", parser.errors());
        assert_eq!(file.items.len(), 1);
    }

    #[test]
    fn parses_struct_enum_and_match_arms_cleanly() {
        let src = r#"
struct Sample { value: f64 }
enum Mode { Fast, Safe }
fn classify(n: i64) -> i64 {
    match n {
        0 => 10,
        1 => 20,
        _ => 30,
    }
}
"#;
        let mut parser = BlyxParser::new(src);
        let file = parser.parse_file("decl.blyx");
        assert!(!parser.has_errors(), "{:?}", parser.errors());
        assert_eq!(file.items.len(), 3);
    }
}
