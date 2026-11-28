//! `cargo xtask new-extension`: scaffold a typed WebAssembly extension.

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use crate::util;

pub fn extension(mut arguments: impl Iterator<Item = String>) -> Result<(), Box<dyn Error>> {
    let Some(destination) = arguments.next() else {
        return Err("new-extension needs a destination directory".into());
    };
    let mut name = None;
    let mut title = None;
    let mut id = None;
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--name" => name = Some(arguments.next().ok_or("--name needs a value")?),
            "--title" => title = Some(arguments.next().ok_or("--title needs a value")?),
            "--id" => id = Some(arguments.next().ok_or("--id needs a value")?),
            other => return Err(format!("unknown option `{other}`").into()),
        }
    }
    let destination = PathBuf::from(destination);
    if destination.exists() {
        return Err(format!("{} already exists", destination.display()).into());
    }
    let crate_name = name.unwrap_or_else(|| sanitize(&destination));
    let title = title.unwrap_or_else(|| title_case(&crate_name));
    let id = id.unwrap_or_else(|| format!("com.example.{crate_name}"));
    let root = util::root();
    let template = root.join("templates/extension");
    if !template.is_dir() {
        return Err(format!("template not found at {}", template.display()).into());
    }
    let sdk = fs::canonicalize(root.join("crates/crisol-extension-sdk"))?;
    let sdk = sdk.to_string_lossy().replace('\\', "/");
    copy_tree(&template, &destination)?;
    replace_tree(
        &destination,
        &[
            ("__EXTENSION_NAME__", &crate_name),
            ("__EXTENSION_TITLE__", &title),
            ("__EXTENSION_ID__", &id),
            ("__SDK_PATH__", &sdk),
        ],
    )?;
    println!("Created {} ({title})", destination.display());
    println!("Next: cargo build --target wasm32-unknown-unknown --release");
    Ok(())
}

fn sanitize(path: &Path) -> String {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("extension")
        .to_ascii_lowercase();
    let mut out = String::new();
    for character in name.chars() {
        if character.is_ascii_alphanumeric() {
            out.push(character);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    let trimmed = out.trim_matches('-');
    if trimmed.is_empty() {
        "extension".to_owned()
    } else {
        trimmed.to_owned()
    }
}

fn title_case(name: &str) -> String {
    name.split(['-', '_'])
        .filter(|word| !word.is_empty())
        .map(|word| {
            let mut chars = word.chars();
            chars
                .next()
                .map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn copy_tree(source: &Path, destination: &Path) -> Result<(), Box<dyn Error>> {
    fs::create_dir_all(destination)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let target = destination.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

fn replace_tree(directory: &Path, replacements: &[(&str, &str)]) -> Result<(), Box<dyn Error>> {
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            replace_tree(&path, replacements)?;
            continue;
        }
        let Ok(text) = fs::read_to_string(&path) else { continue };
        let mut replaced = text;
        for (from, to) in replacements {
            replaced = replaced.replace(from, to);
        }
        fs::write(&path, replaced)?;
    }
    Ok(())
}
