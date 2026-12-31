//! `mochila fmt`: tidy a plugin's files, or any Markdown file.

use std::collections::BTreeSet;

use serde_json::json;

use super::{exit, log};
use crate::core::compile::lint;
use crate::core::diagnostics::{Error, Result};
use crate::core::fmt::format_file;
use crate::core::fsx;
use crate::kit::import::{is_dir, read_file};
use crate::path;

pub(super) fn fmt(paths: &[String], check: bool) -> Result<()> {
    let mut files = BTreeSet::new();
    for p in paths {
        if is_dir(p) {
            files.extend(plugin_files(p)?);
        } else if p.ends_with(".md") {
            files.insert(p.clone());
        } else {
            return Err(Error::msg(format!(
                "{p} is neither a plugin directory nor a Markdown file"
            )));
        }
    }
    let mut changed = Vec::new();
    for file in &files {
        let contents = read_file(file).map_err(|e| Error::msg(format!("{file}: {e}")))?;
        if let Some(formatted) = format_file(file, &contents) {
            if !check {
                fsx::write(file, &formatted)?;
            }
            changed.push(file);
        }
    }
    log::data(&json!({ "files": files.len(), "changed": changed }));
    for file in &changed {
        log::info(&format!("  {file}"));
    }
    let verb = if check { "would change" } else { "formatted" };
    log::info(&format!(
        "{verb} {} of {} file(s)",
        changed.len(),
        files.len()
    ));
    if check && !changed.is_empty() {
        exit(1);
    }
    Ok(())
}

/// A plugin's Markdown, and the JSON mochila itself reads. Other JSON in a skill is the
/// skill's own data.
fn plugin_files(dir: &str) -> Result<Vec<String>> {
    let (plugin, _) = lint(dir)?;
    let mut files = Vec::new();
    for component in &plugin.plugin.components {
        let json = matches!(component.kind(), "mcp" | "hook");
        for rel in plugin.files(component.reference()) {
            if rel.ends_with(".md") || json && rel.ends_with(".json") {
                files.push(path::join2(dir, &rel));
            }
        }
    }
    Ok(files)
}
