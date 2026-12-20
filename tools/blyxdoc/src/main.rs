use clap::Parser;
use std::fs;
use std::path::{Path, PathBuf};
use std::process;

#[derive(Parser, Debug)]
#[command(
    name = "blyxdoc",
    version,
    about = "Documentation generator for the Blyx programming language"
)]
struct Cli {
    /// Input .blyx file or directory containing .blyx source files
    input: PathBuf,

    /// Output directory for generated Markdown documentation
    #[arg(short = 'o', long = "output", default_value = "docs-out")]
    output: PathBuf,

    /// Print generated Markdown to stdout instead of writing files
    #[arg(long)]
    stdout: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub struct DocItem {
    pub kind: String,
    pub signature: String,
    pub docs: Vec<String>,
    pub line: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ModuleDoc {
    pub module_docs: Vec<String>,
    pub items: Vec<DocItem>,
}

fn item_kind(trimmed: &str) -> Option<&'static str> {
    let rest = trimmed.strip_prefix("pub ").unwrap_or(trimmed);
    let rest = rest.strip_prefix("async ").unwrap_or(rest);
    for (prefix, kind) in [
        ("fn ", "fn"),
        ("struct ", "struct"),
        ("enum ", "enum"),
        ("actor ", "actor"),
        ("trait ", "trait"),
        ("type ", "type"),
    ] {
        if rest.starts_with(prefix) {
            return Some(kind);
        }
    }
    None
}

fn clean_signature(trimmed: &str) -> String {
    let sig = trimmed.split('{').next().unwrap_or(trimmed).trim();
    sig.trim_end_matches(';').trim().to_string()
}

pub fn extract_docs(source: &str) -> ModuleDoc {
    let mut module_docs = Vec::new();
    let mut items = Vec::new();
    let mut pending_docs: Vec<String> = Vec::new();

    for (idx, line) in source.lines().enumerate() {
        let trimmed = line.trim();
        if let Some(doc) = trimmed.strip_prefix("//!") {
            module_docs.push(doc.trim_start().to_string());
            continue;
        }
        if let Some(doc) = trimmed.strip_prefix("///") {
            pending_docs.push(doc.trim_start().to_string());
            continue;
        }
        if trimmed.is_empty() {
            pending_docs.clear();
            continue;
        }
        if let Some(kind) = item_kind(trimmed) {
            items.push(DocItem {
                kind: kind.to_string(),
                signature: clean_signature(trimmed),
                docs: std::mem::take(&mut pending_docs),
                line: idx + 1,
            });
        } else {
            pending_docs.clear();
        }
    }

    ModuleDoc { module_docs, items }
}

pub fn render_markdown(title: &str, doc: &ModuleDoc) -> String {
    let mut out = format!("# `{title}`\n\n");
    if !doc.module_docs.is_empty() {
        out.push_str(&doc.module_docs.join("\n"));
        out.push_str("\n\n");
    }
    if doc.items.is_empty() {
        out.push_str("_No documented declarations found._\n");
        return out;
    }
    out.push_str("## Declarations\n\n");
    for item in &doc.items {
        out.push_str(&format!("### `{}`\n\n", item.signature));
        out.push_str(&format!("- **Kind:** `{}` (line {})\n\n", item.kind, item.line));
        if !item.docs.is_empty() {
            out.push_str(&item.docs.join("\n"));
            out.push_str("\n\n");
        }
    }
    out
}

fn collect_blyx_files(root: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    if root.is_file() {
        if root.extension().and_then(|e| e.to_str()) == Some("blyx") {
            out.push(root.to_path_buf());
        }
        return Ok(());
    }
    for entry in fs::read_dir(root)? {
        let path = entry?.path();
        if path.is_dir() {
            collect_blyx_files(&path, out)?;
        } else if path.extension().and_then(|e| e.to_str()) == Some("blyx") {
            out.push(path);
        }
    }
    Ok(())
}

fn main() {
    let cli = Cli::parse();
    let mut files = Vec::new();
    if let Err(e) = collect_blyx_files(&cli.input, &mut files) {
        eprintln!("blyxdoc: failed to read '{}': {e}", cli.input.display());
        process::exit(1);
    }
    files.sort();
    if files.is_empty() {
        eprintln!("blyxdoc: no .blyx files found under '{}'", cli.input.display());
        process::exit(1);
    }

    if !cli.stdout {
        if let Err(e) = fs::create_dir_all(&cli.output) {
            eprintln!("blyxdoc: failed to create '{}': {e}", cli.output.display());
            process::exit(1);
        }
    }

    let mut index_lines = vec!["# Blyx API Documentation\n".to_string()];

    for file in &files {
        let source = match fs::read_to_string(file) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("blyxdoc: failed to read '{}': {e}", file.display());
                process::exit(1);
            }
        };
        let rel = file.strip_prefix(&cli.input).unwrap_or(file);
        let title = if rel.as_os_str().is_empty() {
            file.file_name().and_then(|n| n.to_str()).unwrap_or("module.blyx").to_string()
        } else {
            rel.display().to_string()
        };
        let md = render_markdown(&title, &extract_docs(&source));
        if cli.stdout {
            print!("{md}");
        } else {
            let safe_name = title.replace(['/', '\\'], "_").replace(".blyx", ".md");
            let dest = cli.output.join(&safe_name);
            if let Err(e) = fs::write(&dest, &md) {
                eprintln!("blyxdoc: failed to write '{}': {e}", dest.display());
                process::exit(1);
            }
            index_lines.push(format!("- [`{title}`]({safe_name})"));
        }
    }

    if !cli.stdout {
        let index_path = cli.output.join("INDEX.md");
        if let Err(e) = fs::write(&index_path, index_lines.join("\n") + "\n") {
            eprintln!("blyxdoc: failed to write '{}': {e}", index_path.display());
            process::exit(1);
        }
        println!("blyxdoc: generated {} doc file(s) in {}", files.len(), cli.output.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_module_and_item_docs() {
        let src = r#"//! Vector math helpers.
/// Computes the dot product of two vectors.
pub fn dot(a: Vec<f64>, b: Vec<f64>) -> f64 {
    return 0.0;
}

/// 2D point record.
struct Point { x: f64, y: f64 }
"#;
        let doc = extract_docs(src);
        assert_eq!(doc.module_docs, vec!["Vector math helpers."]);
        assert_eq!(doc.items.len(), 2);
        assert_eq!(doc.items[0].kind, "fn");
        assert_eq!(doc.items[0].signature, "pub fn dot(a: Vec<f64>, b: Vec<f64>) -> f64");
        assert_eq!(doc.items[0].docs, vec!["Computes the dot product of two vectors."]);
        assert_eq!(doc.items[1].kind, "struct");
        assert_eq!(doc.items[1].signature, "struct Point");

        let md = render_markdown("math.blyx", &doc);
        assert!(md.contains("# `math.blyx`"));
        assert!(md.contains("Vector math helpers."));
        assert!(md.contains("### `pub fn dot(a: Vec<f64>, b: Vec<f64>) -> f64`"));
    }
}
