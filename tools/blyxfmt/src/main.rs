use std::env;
use std::fs;
use std::process;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() || args.iter().any(|a| a == "-h" || a == "--help") {
        println!("Usage: blyxfmt [--check] <file.blyx> [file2.blyx ...]");
        return;
    }

    let check_only = args.iter().any(|a| a == "--check");
    let files: Vec<&String> = args.iter().filter(|a| *a != "--check").collect();
    if files.is_empty() {
        eprintln!("Error: no input files provided");
        process::exit(2);
    }

    let mut had_error = false;
    let mut needs_format = false;

    for file_path in files {
        let content = match fs::read_to_string(file_path) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("Error reading {}: {}", file_path, e);
                had_error = true;
                continue;
            }
        };

        let formatted = format_code(&content);

        if content != formatted {
            if check_only {
                eprintln!("Needs formatting: {}", file_path);
                needs_format = true;
            } else {
                match fs::write(file_path, &formatted) {
                    Ok(_) => println!("Formatted {}", file_path),
                    Err(e) => {
                        eprintln!("Error writing {}: {}", file_path, e);
                        had_error = true;
                    }
                }
            }
        } else if !check_only {
            println!("{} is already formatted", file_path);
        }
    }

    if had_error || needs_format {
        process::exit(1);
    }
}

/// Inserts a single space between control-flow keywords (`if`, `while`, `for`,
/// `match`, `return`) and an immediately following `(`, while ignoring
/// identifiers (such as `modify(x)`), string literals, and `//` comments.
fn format_keyword_spacing(line: &str) -> String {
    const KEYWORDS: &[&str] = &["if", "while", "for", "match", "return"];
    let bytes = line.as_bytes();
    let mut out = String::with_capacity(line.len() + 4);
    let mut i = 0;
    let mut in_string = false;
    let mut escaped = false;

    while i < bytes.len() {
        let b = bytes[i];
        if in_string {
            out.push(b as char);
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_string = false;
            }
            i += 1;
            continue;
        }

        if b == b'"' {
            in_string = true;
            out.push('"');
            i += 1;
            continue;
        }

        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            out.push_str(&line[i..]);
            break;
        }

        let prev_is_ident = i > 0 && (bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
        let mut matched = false;
        if !prev_is_ident {
            for kw in KEYWORDS {
                if line[i..].starts_with(kw) {
                    let after = i + kw.len();
                    if after < bytes.len() && bytes[after] == b'(' {
                        out.push_str(kw);
                        out.push(' ');
                        out.push('(');
                        i = after + 1;
                        matched = true;
                        break;
                    }
                }
            }
        }

        if !matched {
            let ch = line[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
    }

    out
}

pub fn format_code(code: &str) -> String {
    let mut use_stmts = Vec::new();
    let mut other_lines = Vec::new();

    for line in code.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("use ") && !trimmed.starts_with("//") {
            use_stmts.push(trimmed.to_string());
        } else {
            other_lines.push(line);
        }
    }

    use_stmts.sort();
    use_stmts.dedup();

    // Trim leading blank lines from body so imports and body have consistent spacing.
    let first_non_empty = other_lines
        .iter()
        .position(|l| !l.trim().is_empty())
        .unwrap_or(other_lines.len());
    let body_lines = &other_lines[first_non_empty..];

    let mut result = String::new();
    for u in &use_stmts {
        result.push_str(u);
        result.push('\n');
    }
    if !use_stmts.is_empty() && !body_lines.is_empty() {
        result.push('\n');
    }

    let mut prev_blank = false;
    for line in body_lines {
        let expanded = line.replace('\t', "    ");
        let trimmed_end = expanded.trim_end();
        if trimmed_end.is_empty() {
            if !prev_blank {
                result.push('\n');
                prev_blank = true;
            }
            continue;
        }
        prev_blank = false;

        let spaces_count = trimmed_end.chars().take_while(|c| *c == ' ').count();
        let normalized_indent = " ".repeat((spaces_count / 4) * 4);
        let formatted_body = format_keyword_spacing(trimmed_end.trim_start());

        result.push_str(&normalized_indent);
        result.push_str(&formatted_body);
        result.push('\n');
    }

    let trimmed = result.trim_end();
    if trimmed.is_empty() {
        String::new()
    } else {
        format!("{}\n", trimmed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_identifiers_strings_and_comments() {
        let src = r#"fn main() {
    let x = modify(10)
    let s = "if(true) while(false)"
    // for(i) return(0)
    if(x > 0) {
        return(x)
    }
}
"#;
        let out = format_code(src);
        assert!(out.contains("modify(10)"));
        assert!(out.contains("\"if(true) while(false)\""));
        assert!(out.contains("// for(i) return(0)"));
        assert!(out.contains("if (x > 0)"));
        assert!(out.contains("return (x)"));
        assert_eq!(out, format_code(&out), "formatter must be idempotent");
    }

    #[test]
    fn sorts_and_deduplicates_imports_idempotently() {
        let src = "use std::json\nuse std::csv\nuse std::json\n\n\nfn main() {\n\tprint(1)\n}\n";
        let expected = "use std::csv\nuse std::json\n\nfn main() {\n    print(1)\n}\n";
        let once = format_code(src);
        assert_eq!(once, expected);
        assert_eq!(format_code(&once), expected);
    }

    #[test]
    fn handles_empty_and_whitespace_only_files() {
        assert_eq!(format_code(""), "");
        assert_eq!(format_code("   \n\t\n"), "");
    }
}
