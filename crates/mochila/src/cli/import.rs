//! `mochila import`: turn a harness's plugin, marketplace or setup into a mochila source.

use serde_json::{Value, json};

use super::{exit, log};
use crate::adapters;
use crate::core::diagnostics::Result;
use crate::core::import::ImportKind;

pub(super) fn import(dir: &str, from: &str, out: &str, namespace: Option<&str>) -> Result<()> {
    let registry = adapters::registry();
    let Some(adapter) = registry.get(from) else {
        log::error(&format!("unknown source harness \"{from}\""));
        exit(1);
    };
    let namespace = namespace.filter(|n| !n.is_empty());
    let res = crate::core::import::import_native_plugin(dir, adapter, out, namespace)?;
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
