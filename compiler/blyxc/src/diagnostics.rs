use blyx_parser::ParseError;
use std::borrow::Cow;
use std::fmt::Write;
use std::io::{self, IsTerminal};
use unicode_width::UnicodeWidthStr;

pub use crate::diagnostic_hints::{type_mismatch, unknown_name};

pub fn code(error: &ParseError) -> &'static str {
    error.code.unwrap_or_else(|| {
        if error.message.starts_with("Unterminated") {
            "E0002"
        } else if error.message.contains("numeric literal") {
            "E0003"
        } else {
            "E0001"
        }
    })
}

pub fn explain(code: &str) -> Option<&'static str> {
    match code {
        "E0001" => Some(
            "E0001 — Invalid syntax. Check the marked token and the preceding expression for a missing delimiter, binding name or semicolon.",
        ),
        "E0002" => Some(
            "E0002 — Unclosed literal or comment. Close the matching quote or each nested /* block */ before the end of the source.",
        ),
        "E0003" => Some(
            "E0003 — Invalid numeric literal. Check the number's base, digits, suffix and range.",
        ),
        "E0101" => Some(
            "E0101 — Unresolved name. Check the spelling and lexical scope. A local must be declared before use. An imported function must be public. Write the output macros as print!(value) or println!(value).",
        ),
        "E0102" => Some(
            "E0102 — Incompatible value type. Conditions and logical operators require bool values. Use a comparison such as count != 0 when appropriate. Numeric operations require numbers, and vector indexes require whole integers.",
        ),
        _ => None,
    }
}

pub fn hint<'a>(source: &str, error: &'a ParseError) -> Option<Cow<'a, str>> {
    if let Some(hint) = &error.hint {
        return Some(Cow::Borrowed(hint));
    }
    if error.message == "Expected an item" {
        let word = source.get(error.span.start..error.span.end)?;
        if word.chars().all(|c| c.is_ascii_alphabetic()) {
            let keyword = crate::diagnostic_hints::nearest(
                word,
                [
                    "fn", "struct", "enum", "trait", "impl", "actor", "task", "use", "mod",
                    "const", "type", "pub", "async",
                ],
            )?;
            return Some(Cow::Owned(format!("did you mean `{keyword}`?")));
        }
    }
    None
}

// Expand tabs identically in the printed source and marker. Escape control characters
// from the source before emitting any terminal output.
fn visible(s: &str) -> String {
    let mut out = String::new();
    let mut width = 0;
    for (index, part) in s.split('\t').enumerate() {
        if index > 0 {
            let spaces = 4 - width % 4;
            out.extend(std::iter::repeat_n(' ', spaces));
            width += spaces;
        }
        let previous = out.len();
        for ch in part.chars() {
            if ch.is_control() {
                out.extend(ch.escape_default());
            } else {
                out.push(ch);
            }
        }
        width += out[previous..].width();
    }
    out
}

pub fn format(path: &str, source: &str, error: &ParseError, color: bool) -> String {
    let (red, reset) = if color { ("\x1b[1;31m", "\x1b[0m") } else { ("", "") };
    let mut out = format!("{red}error[{}]{reset}: {}", code(error), error.message);
    let start = error.span.start;
    let end = error.span.end;
    let Some(mark) = source.get(start..end) else {
        let _ = write!(out, "\n --> {path}:{}:{}", error.span.line, error.span.column);
        return out;
    };
    let prefix = &source[..start];
    let first = 1 + prefix.bytes().filter(|b| *b == b'\n').count();
    let first_start = prefix.rfind('\n').map_or(0, |i| i + 1);
    let column = 1 + source[first_start..start].chars().count();
    let exclusive_line = first + mark.bytes().filter(|b| *b == b'\n').count();
    let last = exclusive_line - usize::from(mark.ends_with('\n'));
    let digits = last.to_string().len();
    let _ = write!(out, "\n --> {path}:{first}:{column}");
    if exclusive_line != first {
        let end_column = 1 + source[..end].rsplit('\n').next().unwrap_or("").chars().count();
        let _ = write!(out, "..{exclusive_line}:{end_column}");
    }
    let mut offset = first_start;
    for (index, raw) in source[first_start..].split('\n').take(last - first + 1).enumerate() {
        let number = first + index;
        if number < first + 2 || last - number < 2 || last - first <= 4 {
            let line = raw.strip_suffix('\r').unwrap_or(raw);
            let lo = start.saturating_sub(offset).min(line.len());
            let hi = end.saturating_sub(offset).min(line.len());
            let pad = visible(&line[..lo]).width();
            let width = visible(&line[..hi]).width().saturating_sub(pad).max(1);
            let _ = write!(
                out,
                "\n{number:>digits$} | {}\n{:digits$} | {:pad$}{red}{}{reset}",
                visible(line),
                "",
                "",
                "^".repeat(width)
            );
        } else if number == first + 2 {
            let _ = write!(out, "\n{:digits$} | …", "");
        }
        offset += raw.len() + 1;
    }
    if let Some(hint) = hint(source, error) {
        let _ = write!(out, "\n  help: {hint}");
    }
    out
}

pub fn render(path: &str, source: &str, error: &ParseError) {
    let color = io::stderr().is_terminal() && std::env::var_os("NO_COLOR").is_none();
    eprintln!("{}", format(path, source, error, color));
}
