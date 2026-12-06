use blyx_parser::ParseError;
use std::io::{self, IsTerminal};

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
        _ => None,
    }
}

pub fn render(path: &str, source: &str, error: &ParseError) {
    let span = error.span;
    let line = source.lines().nth(span.line.saturating_sub(1)).unwrap_or("");
    let offset = span.column.saturating_sub(1);
    let padding: String =
        line.chars().take(offset).map(|c| if c == '\t' { '\t' } else { ' ' }).collect();
    let width = source
        .get(span.start..span.end)
        .unwrap_or("")
        .lines()
        .next()
        .unwrap_or("")
        .chars()
        .count()
        .max(1);
    let (red, end) = if io::stderr().is_terminal() && std::env::var_os("NO_COLOR").is_none() {
        ("\x1b[1;31m", "\x1b[0m")
    } else {
        ("", "")
    };
    eprintln!(
        "{red}error[{}]{end}: {}\n --> {path}:{}:{}\n  |\n{} | {line}\n  | {padding}{red}{}{end}",
        code(error),
        error.message,
        span.line,
        span.column,
        span.line,
        "^".repeat(width)
    );
    if let Some(hint) = &error.hint {
        eprintln!("  help: {hint}");
    }
}
