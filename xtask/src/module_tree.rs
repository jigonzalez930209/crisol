//! `cargo xtask check` guard: every `.rs` file under `src/` is reached by the module tree.
//!
//! Cargo compiles only the files named by `mod` declarations. A leftover file is dead
//! code that still looks current, so the check walks the declarations from `src/lib.rs`
//! and fails when a file is never named.

use std::collections::BTreeSet;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use crate::util;

pub fn run() -> Result<(), Box<dyn Error>> {
    let root = util::root();
    let mut sources = vec![root.join("src")];
    if let Ok(entries) = fs::read_dir(root.join("crates")) {
        for entry in entries.flatten() {
            let source = entry.path().join("src");
            if source.join("lib.rs").is_file() {
                sources.push(source);
            }
        }
    }
    sources.sort();
    sources.dedup();

    let mut total = 0;
    let mut unreachable = Vec::new();
    for source in sources {
        if !source.is_dir() {
            continue;
        }
        let mut roots = Vec::new();
        for root_file in ["lib.rs", "main.rs"] {
            let candidate = source.join(root_file);
            if candidate.is_file() {
                roots.push(candidate);
            }
        }
        roots.extend(util::files_with_extension(&source.join("bin"), "rs")?);
        if roots.is_empty() {
            unreachable.push(format!(
                "{} has no lib.rs, main.rs, or bin target",
                util::relative(&root, &source)
            ));
            continue;
        }
        let mut reached = BTreeSet::new();
        for entry in roots {
            walk(&entry, &mut reached)?;
        }
        total += reached.len();
        for file in util::files_with_extension(&source, "rs")? {
            let path = fs::canonicalize(&file)?;
            if !reached.contains(&path) {
                unreachable.push(util::relative(&root, &file));
            }
        }
    }

    if unreachable.is_empty() {
        println!("module-tree: PASS ({total} files reached from each crate's lib.rs)");
        Ok(())
    } else {
        for file in &unreachable {
            eprintln!("module-tree: {file} is not reached by any `mod` declaration");
        }
        Err(format!("module-tree: {} unreachable source file(s)", unreachable.len()).into())
    }
}

fn walk(file: &Path, reached: &mut BTreeSet<PathBuf>) -> Result<(), Box<dyn Error>> {
    let canonical = fs::canonicalize(file)?;
    if !reached.insert(canonical) {
        return Ok(());
    }
    let text = fs::read_to_string(file)?;
    if text.contains("#[path") {
        return Err(format!(
            "{} uses #[path]; the module-tree guard does not follow it",
            file.display()
        )
        .into());
    }
    let directory = module_directory(file);
    for name in external_modules(&text) {
        let flat = directory.join(format!("{name}.rs"));
        let nested = directory.join(&name).join("mod.rs");
        let next = if flat.is_file() {
            flat
        } else if nested.is_file() {
            nested
        } else {
            return Err(format!(
                "{} declares `mod {name};` but neither {} nor {} exists",
                file.display(),
                flat.display(),
                nested.display()
            )
            .into());
        };
        walk(&next, reached)?;
    }
    Ok(())
}

/// The directory a file's external child modules are resolved against.
fn module_directory(file: &Path) -> PathBuf {
    let parent = file.parent().unwrap_or_else(|| Path::new("."));
    let stem = file.file_stem().and_then(|stem| stem.to_str()).unwrap_or("");
    if stem == "lib" || stem == "main" || stem == "mod" {
        parent.to_path_buf()
    } else {
        parent.join(stem)
    }
}

/// The names declared as `mod name;` (inline `mod name {` is not external).
fn external_modules(text: &str) -> Vec<String> {
    let stripped = strip_comments_and_literals(text);
    let tokens = tokens(&stripped);
    let mut names = Vec::new();
    let mut index = 0;
    while index < tokens.len() {
        if tokens[index] == "mod" {
            let Some(name) = tokens.get(index + 1) else { break };
            if name.chars().all(is_identifier) {
                if tokens.get(index + 2).is_some_and(|token| token == ";") {
                    names.push(name.clone());
                }
                index += 3;
                continue;
            }
        }
        index += 1;
    }
    names
}

fn tokens(text: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut word = String::new();
    for character in text.chars() {
        if is_identifier(character) {
            word.push(character);
        } else {
            if !word.is_empty() {
                tokens.push(std::mem::take(&mut word));
            }
            if !character.is_whitespace() {
                tokens.push(character.to_string());
            }
        }
    }
    if !word.is_empty() {
        tokens.push(word);
    }
    tokens
}

fn is_identifier(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_'
}

/// Replace comments and literals with spaces, keeping newlines, so `// mod dead;` and
/// `"mod dead;"` never count as declarations.
fn strip_comments_and_literals(text: &str) -> String {
    let characters: Vec<char> = text.chars().collect();
    let mut output = String::with_capacity(text.len());
    let mut index = 0;
    while index < characters.len() {
        let character = characters[index];
        let next = characters.get(index + 1).copied();
        if character == '/' && next == Some('/') {
            while index < characters.len() && characters[index] != '\n' {
                output.push(' ');
                index += 1;
            }
        } else if character == '/' && next == Some('*') {
            let mut depth = 1;
            output.push_str("  ");
            index += 2;
            while index < characters.len() && depth > 0 {
                if characters[index] == '/' && characters.get(index + 1) == Some(&'*') {
                    depth += 1;
                    output.push_str("  ");
                    index += 2;
                } else if characters[index] == '*' && characters.get(index + 1) == Some(&'/') {
                    depth -= 1;
                    output.push_str("  ");
                    index += 2;
                } else {
                    output.push(if characters[index] == '\n' { '\n' } else { ' ' });
                    index += 1;
                }
            }
        } else if character == '"' {
            output.push(' ');
            index += 1;
            while index < characters.len() {
                let current = characters[index];
                output.push(if current == '\n' { '\n' } else { ' ' });
                index += 1;
                if current == '\\' {
                    if index < characters.len() {
                        output.push(' ');
                        index += 1;
                    }
                } else if current == '"' {
                    break;
                }
            }
        } else if character == '\'' {
            // A lifetime (`'a`) is not a character literal; only skip when it closes.
            if let Some(end) = characters[index + 1..].iter().position(|value| *value == '\'')
                && end <= 2
            {
                for offset in 0..=end + 1 {
                    output.push(if characters[index + offset] == '\n' { '\n' } else { ' ' });
                }
                index += end + 2;
                continue;
            }
            output.push(character);
            index += 1;
        } else {
            output.push(character);
            index += 1;
        }
    }
    output
}
