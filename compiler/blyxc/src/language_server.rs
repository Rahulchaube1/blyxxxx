use crate::{diagnostics, protocol};
use blyx_ast::Item;
use blyx_lexer::{BlyxLexer, Token, TokenKind as K};
use blyx_parser::BlyxParser;
use serde_json::{Value as Json, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use url::Url;

type Documents = BTreeMap<String, Document>;
const MAX_FILES: usize = 5000;

#[derive(Clone)]
struct Symbol {
    name: String,
    token: usize,
    start: usize,
    end: usize,
    detail: String,
    function: bool,
    public: bool,
}

struct Document {
    text: String,
    lines: Vec<usize>,
    tokens: Vec<Token>,
    symbols: Vec<Symbol>,
    imports: Vec<String>,
    errors: Vec<blyx_parser::ParseError>,
}

impl Document {
    fn parse(text: String, uri: &str) -> Self {
        let tokens: Vec<_> = BlyxLexer::new(&text)
            .tokenize()
            .into_iter()
            .filter(|t| !matches!(t.kind, K::DocComment(_)))
            .collect();
        let mut parser = BlyxParser::with_tokens(tokens.clone());
        let ast = parser.parse_file(uri);
        let n = tokens.len();
        let mut stack = Vec::new();
        let mut edge = vec![n; n];
        let mut block_end = vec![n; n];
        for (i, t) in tokens.iter().enumerate() {
            if matches!(t.kind, K::LBrace | K::LParen | K::LBrack) {
                stack.push(i);
            }
            if matches!(t.kind, K::RBrace | K::RParen | K::RBrack) {
                if let Some(open) = stack.pop() {
                    edge[open] = i;
                }
            }
        }
        let mut blocks = Vec::new();
        for i in 0..n {
            while blocks.last().is_some_and(|end| *end < i) {
                blocks.pop();
            }
            if tokens[i].kind == K::LBrace {
                blocks.push(edge[i]);
            }
            block_end[i] = blocks.last().copied().unwrap_or(n);
        }
        let index = |byte: usize| tokens.partition_point(|t| t.span.start < byte);
        let name_at = |i: usize| {
            tokens
                .get(i)
                .and_then(|t| if let K::Ident(name) = &t.kind { Some(name.as_str()) } else { None })
        };
        let mut symbols = Vec::new();
        let mut imports = Vec::new();
        for item in &ast.items {
            match item {
                Item::Fn(f) | Item::Function(f) => {
                    let first = index(f.span.start);
                    let open = index(f.body.span.start);
                    if name_at(first + 1) != Some(&f.name) || open >= n {
                        continue;
                    }
                    symbols.push(Symbol {
                        name: f.name.clone(),
                        token: first + 1,
                        start: 0,
                        end: n,
                        detail: text[f.span.start..f.body.span.start].trim().to_owned(),
                        function: true,
                        public: f.is_pub,
                    });
                    for p in &f.params {
                        let i = index(p.span.start);
                        if name_at(i) != Some(&p.name) {
                            continue;
                        }
                        let mut end = i + 1;
                        let mut nesting = 0i32;
                        while end < open {
                            match tokens[end].kind {
                                K::RParen | K::Comma if nesting == 0 => break,
                                K::Lt | K::LParen | K::LBrack => nesting += 1,
                                K::Gt | K::RParen | K::RBrack => nesting -= 1,
                                _ => {}
                            }
                            end += 1;
                        }
                        symbols.push(Symbol {
                            name: p.name.clone(),
                            token: i,
                            start: open,
                            end: edge[open],
                            detail: text[tokens[i].span.start..tokens[end - 1].span.end].to_owned(),
                            function: false,
                            public: false,
                        });
                    }
                }
                Item::Use(u) if !u.path.starts_with("std::") => {
                    if let Some(url) = Url::parse(uri).ok().and_then(|base| {
                        if let Ok(src) = base.to_file_path() {
                            Url::from_file_path(crate::modules::import_path(&src, &u.path)).ok()
                        } else {
                            base.join(&(u.path.replace("::", "/") + ".blyx")).ok()
                        }
                    }) {
                        imports.push(url.to_string());
                    }
                }
                _ => {}
            }
        }
        for (i, t) in tokens.iter().enumerate() {
            if !matches!(t.kind, K::Let | K::For) {
                continue;
            }
            let name_idx = i + 1 + usize::from(tokens.get(i + 1).is_some_and(|t| t.kind == K::Mut));
            let Some(name) = name_at(name_idx) else { continue };
            if t.kind == K::For {
                if let Some(open) =
                    (name_idx + 1..block_end[i].min(n)).find(|j| tokens[*j].kind == K::LBrace)
                {
                    symbols.push(Symbol {
                        name: name.to_owned(),
                        token: name_idx,
                        start: open,
                        end: edge[open],
                        detail: format!("{name}: i64"),
                        function: false,
                        public: false,
                    });
                }
                continue;
            }
            let mut end = name_idx + 1;
            let mut eq = None;
            while end < block_end[i].min(n) {
                match tokens[end].kind {
                    K::Semi => break,
                    K::Eq if eq.is_none() => eq = Some(end),
                    K::LParen | K::LBrace | K::LBrack if edge[end] < n => end = edge[end],
                    _ => {}
                }
                end += 1;
            }
            let detail_end = eq.unwrap_or(end).saturating_sub(1);
            let inferred = eq.and_then(|p| tokens.get(p + 1)).and_then(|t| match &t.kind {
                K::IntLit(_) => Some("i64"),
                K::FloatLit(_) => Some("f64"),
                K::True | K::False | K::BoolLit(_) => Some("bool"),
                K::StringLit(_) => Some("str"),
                _ => None,
            });
            let detail = if detail_end == name_idx {
                inferred.map_or_else(|| format!("let {name}"), |ty| format!("let {name}: {ty}"))
            } else {
                text[t.span.start..tokens[detail_end].span.end].trim().to_owned()
            };
            symbols.push(Symbol {
                name: name.to_owned(),
                token: name_idx,
                start: end,
                end: block_end[i],
                detail,
                function: false,
                public: false,
            });
        }
        let mut lines = vec![0];
        lines.extend(text.match_indices('\n').map(|(i, _)| i + 1));
        Self { text, lines, tokens, symbols, imports, errors: parser.errors().to_vec() }
    }

    fn position(&self, offset: usize) -> Json {
        let line = self.lines.partition_point(|s| *s <= offset).saturating_sub(1);
        json!({"line":line,"character":self.text[self.lines[line]..offset].encode_utf16().count()})
    }

    fn range(&self, t: &Token) -> Json {
        json!({"start":self.position(t.span.start),"end":self.position(t.span.end)})
    }

    fn token(&self, position: &Json) -> Option<usize> {
        let line = usize::try_from(position["line"].as_u64()?).ok()?;
        let start = *self.lines.get(line)?;
        let wanted = position["character"].as_u64()? as usize;
        let mut utf16 = 0;
        let mut byte = start;
        for ch in self.text[start..].chars().take_while(|c| *c != '\n') {
            if utf16 >= wanted {
                break;
            }
            utf16 += ch.len_utf16();
            byte += ch.len_utf8();
        }
        if wanted != utf16 {
            return None;
        }
        let i = self.tokens.partition_point(|t| t.span.end <= byte);
        self.tokens
            .get(i)
            .filter(|t| t.span.start <= byte && matches!(t.kind, K::Ident(_)))
            .map(|_| i)
    }

    fn report(&self) -> Vec<Json> {
        self.errors.iter().map(|e| {
            let message = match diagnostics::hint(&self.text, e) {
                Some(hint) => format!("{}\nhelp: {hint}", e.message),
                None => e.message.clone(),
            };
            json!({"range":{"start":self.position(e.span.start),"end":self.position(e.span.end)},
                "severity":1,"code":diagnostics::code(e),"source":"blyx","message":message})
        }).collect()
    }
}

fn resolve<'a>(docs: &'a Documents, uri: &str, i: usize) -> Option<(&'a str, &'a Symbol)> {
    let (uri, doc) = docs.get_key_value(uri)?;
    let token = doc.tokens.get(i)?;
    let K::Ident(name) = &token.kind else { return None };
    if let Some(s) = doc.symbols.iter().find(|s| s.token == i) {
        return Some((uri, s));
    }
    let prev = i.checked_sub(1).and_then(|p| doc.tokens.get(p)).map(|t| &t.kind);
    let next = doc.tokens.get(i + 1).map(|t| &t.kind);
    if matches!(prev, Some(K::Dot | K::Use | K::ColonColon | K::Colon | K::Arrow))
        || matches!(next, Some(K::ColonColon | K::Colon))
    {
        return None;
    }
    if let Some(s) = doc
        .symbols
        .iter()
        .filter(|s| s.name == *name && s.start <= i && i < s.end)
        .max_by_key(|s| (!s.function, s.start, s.token))
    {
        return Some((uri, s));
    }
    let mut found = None;
    for module in &doc.imports {
        if let Some((uri, other)) = docs.get_key_value(module) {
            for s in other.symbols.iter().filter(|s| s.public && s.name == *name) {
                if found.is_some() {
                    return None;
                }
                found = Some((uri.as_str(), s));
            }
        }
    }
    found
}

fn load_imports(docs: &mut Documents, open: &BTreeSet<String>, uri: &str, roots: &[PathBuf]) {
    let imports = docs.get(uri).map(|d| d.imports.clone()).unwrap_or_default();
    for u in imports {
        if open.contains(&u) {
            continue;
        }
        let path = Url::parse(&u)
            .ok()
            .and_then(|u| u.to_file_path().ok())
            .and_then(|p| p.canonicalize().ok());
        let Some(p) = path.filter(|p| {
            roots.iter().any(|f| p.starts_with(f))
                && p.metadata().is_ok_and(|m| m.len() <= 2 * 1024 * 1024)
        }) else {
            docs.remove(&u);
            continue;
        };
        match fs::read_to_string(p) {
            Ok(text) if docs.get(&u).is_none_or(|d| d.text != text) => {
                docs.insert(u.clone(), Document::parse(text, &u));
            }
            Err(_) => {
                docs.remove(&u);
            }
            _ => {}
        }
    }
}

fn all_sources(dir: &Path, paths: &mut Vec<PathBuf>) -> Result<(), String> {
    for item in fs::read_dir(dir).map_err(|e| e.to_string())? {
        let item = item.map_err(|e| e.to_string())?;
        let p = item.path();
        let k = item.file_type().map_err(|e| e.to_string())?;
        if k.is_dir() {
            if item.file_name().to_string_lossy().starts_with('.')
                || matches!(item.file_name().to_str(), Some("node_modules" | "target"))
            {
                continue;
            }
            all_sources(&p, paths)?;
        } else if k.is_file() && p.extension().is_some_and(|e| e == "blyx") {
            paths.push(p);
            if paths.len() > MAX_FILES {
                return Err(
                    "workspace too large for an atomic public rename; open the project folder"
                        .into(),
                );
            }
        }
    }
    Ok(())
}

fn rename(
    docs: &mut Documents,
    open: &BTreeSet<String>,
    roots: &[PathBuf],
    uri: &str,
    i: usize,
    new: &str,
) -> Result<Json, String> {
    let mut lexer = BlyxLexer::new(new);
    if !matches!(lexer.next_token().kind,K::Ident(s) if s==new) || lexer.next_token().kind != K::Eof
    {
        return Err("expected a valid Blyx identifier".into());
    }
    let (origin, s) = resolve(docs, uri, i).ok_or("no supported symbol at cursor")?;
    let origin = origin.to_owned();
    let symbol = s.clone();
    if symbol.function && symbol.name == "main" {
        return Err("main is the program entry point".into());
    }
    let mut range_docs = vec![origin.clone()];
    if symbol.public {
        if roots.is_empty() {
            return Err("open a workspace folder to rename a public function".into());
        }
        let mut paths = Vec::new();
        for root in roots {
            all_sources(root, &mut paths)?;
        }
        for p in paths {
            let u = Url::from_file_path(&p).map_err(|_| "invalid workspace path")?.to_string();
            if !open.contains(&u) {
                if p.metadata().map_err(|e| e.to_string())?.len() > 2 * 1024 * 1024 {
                    return Err("source too large for a complete workspace rename".into());
                }
                let text = fs::read_to_string(p).map_err(|e| e.to_string())?;
                docs.insert(u.clone(), Document::parse(text, &u));
            }
        }
        range_docs = docs.keys().cloned().collect();
    }
    let mut changes = BTreeMap::<String, Vec<Json>>::new();
    for u in &range_docs {
        let doc = &docs[u];
        let mut locations = Vec::new();
        for (index, t) in doc.tokens.iter().enumerate() {
            if !matches!(&t.kind,K::Ident(name) if name==&symbol.name) {
                continue;
            }
            if resolve(docs, u, index)
                .is_some_and(|(owner, s)| owner == origin && s.token == symbol.token)
            {
                locations.push(doc.range(t));
            }
        }
        if locations.is_empty() {
            continue;
        }
        // Refuse a rename which might capture an existing declaration or reference.
        if new != symbol.name && doc.tokens.iter().any(|t| matches!(&t.kind,K::Ident(n) if n==new))
        {
            return Err(format!("'{new}' is already used in {u}; choose a fresh name"));
        }
        changes.insert(
            u.to_owned(),
            locations.into_iter().map(|range| json!({"range":range,"newText":new})).collect(),
        );
    }
    Ok(json!({"changes":changes}))
}

pub fn serve() -> io::Result<()> {
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    let mut docs = Documents::new();
    let mut open = BTreeSet::new();
    let mut roots = Vec::new();
    let mut shutdown = false;
    while let Some(msg) = protocol::read(&mut input)? {
        let id = &msg["id"];
        let p = &msg["params"];
        let method = msg["method"].as_str().unwrap_or("");
        let uri = p["textDocument"]["uri"].as_str().unwrap_or("");
        let result: Result<Json, (i32, String)> = match method {
            "initialize" => {
                let folders = p["workspaceFolders"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|f| f["uri"].as_str())
                    .chain(p["rootUri"].as_str());
                roots = folders
                    .filter_map(|s| Url::parse(s).ok()?.to_file_path().ok()?.canonicalize().ok())
                    .collect();
                roots.sort();
                roots.dedup();
                Ok(
                    json!({"capabilities":{"positionEncoding":"utf-16","textDocumentSync":{"openClose":true,"change":1},"hoverProvider":true,"definitionProvider":true,"renameProvider":{"prepareProvider":true}},"serverInfo":{"name":"Blyx","version":env!("CARGO_PKG_VERSION")}}),
                )
            }
            "shutdown" => {
                shutdown = true;
                Ok(Json::Null)
            }
            "exit" => {
                return if shutdown {
                    Ok(())
                } else {
                    Err(io::Error::other("exit before shutdown"))
                };
            }
            _ if shutdown => Err((-32600, "server has shut down".into())),
            "textDocument/didOpen" | "textDocument/didChange" => {
                let text = if method.ends_with("didOpen") {
                    p["textDocument"]["text"].as_str()
                } else {
                    p["contentChanges"]
                        .as_array()
                        .and_then(|c| c.last())
                        .and_then(|c| c["text"].as_str())
                };
                if let Some(text) = text {
                    let doc = Document::parse(text.to_owned(), uri);
                    protocol::send(
                        &mut output,
                        json!({"jsonrpc":"2.0","method":"textDocument/publishDiagnostics","params":{"uri":uri,"version":p["textDocument"]["version"],"diagnostics":doc.report()}}),
                    )?;
                    docs.insert(uri.to_owned(), doc);
                    open.insert(uri.to_owned());
                    load_imports(&mut docs, &open, uri, &roots);
                }
                continue;
            }
            "textDocument/didClose" => {
                docs.remove(uri);
                open.remove(uri);
                protocol::send(
                    &mut output,
                    json!({"jsonrpc":"2.0","method":"textDocument/publishDiagnostics","params":{"uri":uri,"diagnostics":[]}}),
                )?;
                continue;
            }
            "textDocument/hover"
            | "textDocument/definition"
            | "textDocument/prepareRename"
            | "textDocument/rename" => {
                load_imports(&mut docs, &open, uri, &roots);
                match docs.get(uri).and_then(|d|d.token(&p["position"])){
                    Some(i) if method.ends_with("/rename")=>rename(&mut docs,&open,&roots,uri,i,p["newName"].as_str().unwrap_or("")).map_err(|e|(-32602,e)),
                    Some(i)=>Ok(resolve(&docs,uri,i).map_or(Json::Null,|(owner,s)|match method{
                        "textDocument/hover"=>json!({"contents":{"kind":"plaintext","value":s.detail},"range":docs[uri].range(&docs[uri].tokens[i])}),
                        "textDocument/definition"=>json!({"uri":owner,"range":docs[owner].range(&docs[owner].tokens[s.token])}),
                        _ if s.function && s.name=="main"=>Json::Null,
                        _=>json!({"range":docs[uri].range(&docs[uri].tokens[i]),"placeholder":s.name})
                    })),
                    None=>Ok(Json::Null)
                }
            }
            _ if id.is_null() => continue,
            _ => Err((-32601, format!("unknown method: {method}"))),
        };
        if id.is_null() {
            continue;
        }
        let reply = match result {
            Ok(value) => json!({"jsonrpc":"2.0","id":id,"result":value}),
            Err((code, message)) => {
                json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
            }
        };
        protocol::send(&mut output, reply)?;
    }
    Ok(())
}
