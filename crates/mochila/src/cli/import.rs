//! `mochila import`: turn a harness's plugin, marketplace or setup into a mochila source.

use serde_json::{Value, json};

use super::{exit, log};
use crate::adapters;
use crate::core::diagnostics::{Error, Result};
use crate::core::fsx::exists;
use crate::core::import::{ImportKind, import_native_plugin, import_setup};
use crate::path;

pub(super) fn import(
    dir: &str,
    from: Option<&str>,
    out: &str,
    namespace: Option<&str>,
) -> Result<()> {
    let registry = adapters::registry();
    let configs = adapters::config_adapters();
    let from = from.unwrap_or_else(|| {
        // A config dir's own name says whose it is; a home directory holds several.
        let named = configs.iter().find(|a| {
            let at = a.setup().open(dir);
            at.is_some_and(|at| path::resolve1(dir) != at.root)
        });
        named.map_or("claude", |a| a.target())
    });
    let config = configs.iter().find(|a| a.target() == from);
    let adapter = registry.get(from);
    if config.is_none() && adapter.is_none() {
        log::error(&format!("unknown source harness \"{from}\""));
        exit(1);
    }
    let namespace = namespace.filter(|n| !n.is_empty());
    let setup = config.and_then(|a| Some((a, a.setup().open(dir)?)));
    let res = match (setup, adapter) {
        (Some((config, at)), _) => import_setup(&at, config.as_ref(), out, namespace)?,
        (None, Some(adapter)) => {
            import_native_plugin(dir, adapter, out, namespace).map_err(|e| {
                let project = config.and_then(|a| a.setup().project);
                match project
                    .map(|sub| path::join2(dir, sub))
                    .filter(|d| exists(d))
                {
                    Some(setup) => Error::msg(format!("{e}; for the setup there, pass {setup}")),
                    None => e,
                }
            })?
        }
        (None, None) => {
            let places = config.map(|a| a.setup().user[0]).unwrap_or_default();
            log::error(&format!(
                "{dir} isn't {from}'s config; pass ~/{places}, or ~ for your own"
            ));
            exit(1);
        }
    };
    let is_plugin = res.kind != ImportKind::Marketplace;
    let is_setup = res.kind == ImportKind::Setup;
    let mut data = json!({
        "kind": res.kind.as_str(),
        "name": res.name,
        "manifest": res.manifest_path,
        "out": res.out_dir,
    });
    if is_plugin {
        data["files"] = json!(res.file_count);
        if is_setup {
            data["warnings"] = json!(res.warnings);
            let keys = res.keys.iter();
            data["keys"] = keys
                .map(|k| json!({ "name": k.name, "server": k.server }))
                .collect();
        }
    } else {
        let plugins: Vec<Value> = res
            .plugins
            .iter()
            .map(|p| json!({ "name": p.name, "out": p.out_dir, "files": p.file_count }))
            .collect();
        data["plugins"] = json!(plugins);
        data["remote"] = json!(res.remote);
        data["warnings"] = json!(res.warnings);
    }
    log::data(&data);
    for warning in &res.warnings {
        log::warn(&format!("! {warning}"));
    }
    log::info(&format!(
        "Imported {} \"{}\" -> {}",
        res.kind.as_str(),
        res.name,
        res.manifest_path
    ));
    if is_plugin {
        log::info(&format!("  {} component file(s)", res.file_count));
    }
    for p in &res.plugins {
        log::info(&format!(
            "  plugin \"{}\" -> {} ({} component file(s))",
            p.name, p.out_dir, p.file_count
        ));
    }
    for source in &res.remote {
        log::info(&format!(
            "  plugin {source} is remote: kept as a reference, not imported"
        ));
    }
    if !res.keys.is_empty() {
        log::info("  keys left out of these files; set each one before you apply:");
        for key in &res.keys {
            log::info(&format!("    {}  ({})", key.name, key.server));
        }
    }
    let next = if is_setup {
        format!("mochila apply {} --dry-run", res.out_dir)
    } else {
        format!("mochila build {}", res.out_dir)
    };
    log::info(&format!("  next: {next}"));
    Ok(())
}
