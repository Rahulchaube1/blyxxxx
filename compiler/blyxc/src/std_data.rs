//! Shared by the hosted VM and generated native applications. Indexes count Unicode scalars.
use std::borrow::Cow;

pub fn unicode_len(text: &str) -> i64 {
    text.chars().count() as i64
}

pub fn unicode_slice(text: &str, start: i64, count: i64) -> Result<&str, &'static str> {
    if start < 0 || count < 0 {
        return Err("negative Unicode index or count");
    }
    let start = usize::try_from(start).map_err(|_| "Unicode slice out of range")?;
    let count = usize::try_from(count).map_err(|_| "Unicode slice out of range")?;
    let end = start.checked_add(count).ok_or("Unicode slice out of range")?;
    let mut begin = None;
    for (i, (byte, _)) in text.char_indices().chain(std::iter::once((text.len(), '\0'))).enumerate()
    {
        if i == start {
            begin = Some(byte);
        }
        if i == end {
            return Ok(&text[begin.unwrap()..byte]);
        }
    }
    Err("Unicode slice out of range")
}

pub struct Csv {
    pub rows: i64,
    pub width: Option<i64>,
    pub cell: Option<String>,
}

// Scan and validate all records. Only the requested field is materialized.
pub fn csv(text: &str, wanted_row: i64, wanted_col: i64) -> Result<Csv, &'static str> {
    let bytes = text.as_bytes();
    let mut result = Csv { rows: 0, width: None, cell: None };
    if bytes.is_empty() {
        return Ok(result);
    }
    let mut pos = 0;
    let mut column = 0;
    loop {
        let quoted = bytes.get(pos) == Some(&b'"');
        let (start, end);
        if quoted {
            pos += 1;
            start = pos;
            loop {
                match bytes.get(pos) {
                    Some(b'"') if bytes.get(pos + 1) == Some(&b'"') => pos += 2,
                    Some(b'"') => {
                        end = pos;
                        pos += 1;
                        break;
                    }
                    None => return Err("unterminated quoted CSV field"),
                    _ => pos += 1,
                }
            }
        } else {
            start = pos;
            while let Some(&b) = bytes.get(pos) {
                if matches!(b, b',' | b'\r' | b'\n') {
                    break;
                }
                if b == b'"' {
                    return Err("quote inside an unquoted CSV field");
                }
                pos += 1;
            }
            end = pos;
        }
        if result.rows == wanted_row && column == wanted_col {
            let raw = &text[start..end];
            result.cell = Some(if quoted { raw.replace("\"\"", "\"") } else { raw.to_owned() });
        }
        column += 1;
        match bytes.get(pos) {
            Some(b',') => {
                pos += 1;
                continue;
            }
            Some(b'\r') if bytes.get(pos + 1) == Some(&b'\n') => pos += 2,
            Some(b'\n') => pos += 1,
            None => {}
            _ => return Err("expected a comma, LF or CRLF after the CSV field"),
        }
        if result.rows == wanted_row {
            result.width = Some(column);
        }
        result.rows += 1;
        if pos == bytes.len() {
            return Ok(result);
        }
        column = 0;
    }
}

pub struct Json<'a> {
    pub raw: &'a str,
    kind: JsonKind<'a>,
}
enum JsonKind<'a> {
    Null,
    Bool,
    Number,
    String(Cow<'a, str>),
    Array(Vec<Json<'a>>),
    Object(Vec<(Cow<'a, str>, Json<'a>)>),
}
impl<'a> Json<'a> {
    pub fn name(&self) -> &'static str {
        match self.kind {
            JsonKind::Null => "null",
            JsonKind::Bool => "boolean",
            JsonKind::Number => "number",
            JsonKind::String(_) => "string",
            JsonKind::Array(_) => "array",
            JsonKind::Object(_) => "object",
        }
    }
    pub fn string(&self) -> Result<&str, &'static str> {
        if let JsonKind::String(s) = &self.kind { Ok(s) } else { Err("expected a JSON string") }
    }
    pub fn pointer(&self, path: &str) -> Result<&Self, &'static str> {
        if path.is_empty() {
            return Ok(self);
        }
        let mut value = self;
        for segment in path.strip_prefix('/').ok_or("JSON pointer must start with /")?.split('/') {
            let key = if segment.contains('~') {
                let mut key = String::new();
                let mut chars = segment.chars();
                while let Some(c) = chars.next() {
                    if c == '~' {
                        key.push(match chars.next() {
                            Some('0') => '~',
                            Some('1') => '/',
                            _ => return Err("invalid JSON pointer escape"),
                        })
                    } else {
                        key.push(c)
                    }
                }
                Cow::Owned(key)
            } else {
                Cow::Borrowed(segment)
            };
            value = match &value.kind {
                JsonKind::Object(fields) => {
                    fields.iter().rev().find(|(name, _)| name == &key).map(|(_, v)| v)
                }
                JsonKind::Array(values)
                    if key == "0"
                        || (!key.starts_with('0') && key.bytes().all(|v| v.is_ascii_digit())) =>
                {
                    key.parse::<usize>().ok().and_then(|n| values.get(n))
                }
                _ => None,
            }
            .ok_or("JSON pointer has no matching value")?;
        }
        Ok(value)
    }
}

struct Reader<'a> {
    src: &'a str,
    pos: usize,
    values: usize,
}
impl<'a> Reader<'a> {
    fn peek(&self) -> Option<u8> {
        self.src.as_bytes().get(self.pos).copied()
    }
    fn take(&mut self, byte: u8) -> bool {
        if self.peek() == Some(byte) {
            self.pos += 1;
            true
        } else {
            false
        }
    }
    fn whitespace(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.pos += 1;
        }
    }
    fn literal(&mut self, word: &str) -> Result<(), &'static str> {
        if self.src.as_bytes()[self.pos..].starts_with(word.as_bytes()) {
            self.pos += word.len();
            Ok(())
        } else {
            Err("invalid JSON literal")
        }
    }
    fn digits(&mut self) -> Result<(), &'static str> {
        let initial = self.pos;
        while self.peek().is_some_and(|b| b.is_ascii_digit()) {
            self.pos += 1;
        }
        if self.pos == initial { Err("expected a JSON digit") } else { Ok(()) }
    }
    fn number(&mut self) -> Result<(), &'static str> {
        self.take(b'-');
        if !self.take(b'0') {
            self.digits()?;
        }
        if self.take(b'.') {
            self.digits()?;
        }
        if self.take(b'e') || self.take(b'E') {
            if !self.take(b'+') {
                self.take(b'-');
            }
            self.digits()?;
        }
        Ok(())
    }
    fn hex(&mut self) -> Result<u16, &'static str> {
        let mut out = 0;
        for _ in 0..4 {
            let b = self.peek().ok_or("incomplete Unicode escape")?;
            let digit = (b as char).to_digit(16).ok_or("invalid Unicode escape")? as u16;
            self.pos += 1;
            out = (out << 4) | digit;
        }
        Ok(out)
    }
    fn escaped(&mut self) -> Result<char, &'static str> {
        let b = self.peek().ok_or("unfinished JSON escape")?;
        self.pos += 1;
        Ok(match b {
            b'"' => '"',
            b'\\' => '\\',
            b'/' => '/',
            b'b' => '\x08',
            b'f' => '\x0c',
            b'n' => '\n',
            b'r' => '\r',
            b't' => '\t',
            b'u' => {
                let hi = self.hex()? as u32;
                let scalar = if (0xD800..=0xDBFF).contains(&hi) {
                    self.literal("\\u")?;
                    let lo = self.hex()? as u32;
                    if !(0xDC00..=0xDFFF).contains(&lo) {
                        return Err("unpaired Unicode surrogate");
                    }
                    0x10000 + ((hi - 0xD800) << 10) + (lo - 0xDC00)
                } else {
                    hi
                };
                char::from_u32(scalar).ok_or("unpaired Unicode surrogate")?
            }
            _ => return Err("invalid JSON escape"),
        })
    }
    fn string(&mut self) -> Result<Cow<'a, str>, &'static str> {
        if !self.take(b'"') {
            return Err("expected a JSON object key");
        }
        let mut start = self.pos;
        let mut decoded: Option<String> = None;
        loop {
            match self.peek() {
                None => return Err("unterminated JSON string"),
                Some(b'"') => {
                    let fragment = &self.src[start..self.pos];
                    self.pos += 1;
                    return Ok(match decoded {
                        Some(mut acc) => {
                            acc.push_str(fragment);
                            Cow::Owned(acc)
                        }
                        None => Cow::Borrowed(fragment),
                    });
                }
                Some(b'\\') => {
                    let acc = decoded.get_or_insert_with(String::new);
                    acc.push_str(&self.src[start..self.pos]);
                    self.pos += 1;
                    acc.push(self.escaped()?);
                    start = self.pos;
                }
                Some(b) if b < 0x20 => return Err("unescaped control character in JSON string"),
                _ => self.pos += 1,
            }
        }
    }
    fn value(&mut self, depth: usize) -> Result<Json<'a>, &'static str> {
        if depth > 96 || self.values >= 65536 {
            return Err("JSON input exceeds its nesting or value limit");
        }
        self.values += 1;
        self.whitespace();
        let start = self.pos;
        let kind = match self.peek() {
            Some(b'n') => {
                self.literal("null")?;
                JsonKind::Null
            }
            Some(b't') => {
                self.literal("true")?;
                JsonKind::Bool
            }
            Some(b'f') => {
                self.literal("false")?;
                JsonKind::Bool
            }
            Some(b'-' | b'0'..=b'9') => {
                self.number()?;
                JsonKind::Number
            }
            Some(b'"') => JsonKind::String(self.string()?),
            Some(b'[') => {
                self.pos += 1;
                self.whitespace();
                let mut items = Vec::new();
                if !self.take(b']') {
                    loop {
                        items.push(self.value(depth + 1)?);
                        self.whitespace();
                        if self.take(b']') {
                            break;
                        }
                        if !self.take(b',') {
                            return Err("expected , or ] in JSON array");
                        }
                    }
                }
                JsonKind::Array(items)
            }
            Some(b'{') => {
                self.pos += 1;
                self.whitespace();
                let mut fields = Vec::new();
                if !self.take(b'}') {
                    loop {
                        self.whitespace();
                        let key = self.string()?;
                        self.whitespace();
                        if !self.take(b':') {
                            return Err("expected : after JSON key");
                        }
                        fields.push((key, self.value(depth + 1)?));
                        self.whitespace();
                        if self.take(b'}') {
                            break;
                        }
                        if !self.take(b',') {
                            return Err("expected , or } in JSON object");
                        }
                    }
                }
                JsonKind::Object(fields)
            }
            _ => return Err("expected a JSON value"),
        };
        Ok(Json { raw: &self.src[start..self.pos], kind })
    }
}
pub fn json(text: &str) -> Result<Json<'_>, &'static str> {
    if text.len() > 8 * 1024 * 1024 {
        return Err("JSON text exceeds 8 MiB");
    }
    let mut r = Reader { src: text, pos: 0, values: 0 };
    let value = r.value(0)?;
    r.whitespace();
    if r.pos == text.len() { Ok(value) } else { Err("trailing content after JSON value") }
}

pub fn csv_rows(text: &str) -> Result<i64, &'static str> {
    Ok(csv(text, -1, -1)?.rows)
}
pub fn csv_columns(text: &str, row: i64) -> Result<i64, &'static str> {
    csv(text, row, -1)?.width.ok_or("CSV row out of range")
}
pub fn csv_cell(text: &str, row: i64, column: i64) -> Result<String, &'static str> {
    csv(text, row, column)?.cell.ok_or("CSV row or column out of range")
}
