//! `mochila import --from agent-plugins`: an Agent Plugins package back into mochila's model.
//! Codex, Cursor, Copilot and Claude Code plugins can hold the portable files too, so their
//! importers read `mcp.json` through here.

use serde_json::Value;

use crate::core::diagnostics::Result;
use crate::js;
use crate::kit::import::{
    Components, ImportOptions, ImportResult, description, dir_name, from_plugin_root, is_dir,
    owner, read_json, run_config_server, scalar_string, subdirs_with,
};
use crate::path;

/// Manifest fields with no place in `mochila.yaml`, kept as this target's `native` fields.
const NATIVE_FIELDS: [&str; 5] = [
    "license",
    "homepage",
    "repository",
    "keywords",
    "extensions",
];

/// A root `plugin.json` that says it is an Agent Plugins manifest, of any version. Other
/// harnesses keep their own manifests at the same path.
pub fn manifest(dir: &str) -> Option<Value> {
    read_json(&path::join2(dir, "plugin.json")).filter(|m| {
        m.get("$schema")
            .and_then(Value::as_str)
            .is_some_and(|s| s.starts_with("https://agent-plugins.org/schemas/"))
    })
}

/// Add the servers of an Agent Plugins package's `mcp.json`, with the plugin files they run,
/// and say so when it has hooks. Does nothing for any other plugin.
pub fn add_portable_files(dir: &str, namespace: &str, parts: &mut Components) -> Result<()> {
    if manifest(dir).is_none() {
        return Ok(());
    }
    warn_hooks(dir, parts);
    let config = read_json(&path::join2(dir, "mcp.json"));
    let Some(Value::Object(servers)) = js::prop(config.as_ref(), "mcpServers") else {
        return Ok(());
    };
    for (name, portable) in servers.iter().filter(|(_, c)| c.is_object()) {
        let server = run_config_server(namespace, name, &canonical(dir, name, portable, parts));
        parts.add_mcp_server(name, &server);
        parts.ship_server_files(dir, name, &server)?;
    }
    Ok(())
}

fn warn_hooks(dir: &str, parts: &mut Components) {
    if crate::core::fsx::exists(&path::join2(dir, "hooks.json")) {
        parts.warn(
            "hooks.json is not imported: Agent Plugins hooks read and answer in their own JSON, not Claude Code's",
        );
    }
}

/// A server with its plugin files reached through `${CLAUDE_PLUGIN_ROOT}`, mochila's spelling.
/// A portable server starts in the plugin's directory, so a relative path to one of the
/// plugin's files means that file.
fn canonical(dir: &str, name: &str, portable: &Value, parts: &mut Components) -> Value {
    let mut config = portable.clone();
    let cwd = portable.get("cwd").and_then(Value::as_str).unwrap_or("./");
    let at_root = ["./", "${PLUGIN_ROOT}", "${PLUGIN_ROOT}/"].contains(&cwd);
    if !at_root {
        parts.warn(format!(
            "MCP server {name} starts in {cwd}, which mochila can't carry; it will start in the agent's directory"
        ));
    }
    let rooted = |text: &str| {
        from_plugin_root(text, &["PLUGIN_ROOT"], false)
            .replace("${PLUGIN_DATA}", "${CLAUDE_PLUGIN_DATA}")
    };
    if let Some(Value::String(command)) = config.get_mut("command")
        && let Some(rel) = command.strip_prefix("./")
    {
        *command = format!("${{CLAUDE_PLUGIN_ROOT}}/{rel}");
    }
    for arg in config
        .get_mut("args")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        if let Value::String(text) = arg {
            let rel = path::normalize(text);
            let own_file = at_root
                && !path::is_absolute(text)
                && !rel.starts_with("..")
                && std::fs::metadata(path::join2(dir, &rel)).is_ok_and(|m| m.is_file());
            *text = if own_file {
                format!("${{CLAUDE_PLUGIN_ROOT}}/{rel}")
            } else {
                rooted(text)
            };
        }
    }
    for value in config
        .get_mut("env")
        .and_then(Value::as_object_mut)
        .into_iter()
        .flat_map(|env| env.values_mut())
    {
        if let Value::String(text) = value {
            *text = rooted(text);
        }
    }
    config
}

/// Reverse-compile an Agent Plugins package. The format has no marketplace.
pub fn import_agent_plugins(dir: &str, opts: &ImportOptions) -> Result<Option<ImportResult>> {
    let Some(manifest) = manifest(dir) else {
        return Ok(None);
    };
    let namespace = opts.namespace();
    let mut parts = Components::default();
    parts.add_skills(dir)?;
    // A package mochila built keeps each original server.json.
    if subdirs_with(&path::join2(dir, "mcp"), "server.json")?.is_empty() {
        add_portable_files(dir, namespace, &mut parts)?;
    } else {
        warn_hooks(dir, &mut parts);
        parts.add_verbatim_mcp(dir)?;
    }
    for field in NATIVE_FIELDS {
        if let Some(value) = manifest.get(field) {
            parts.add_native("agent-plugins", field, value.clone());
        }
    }
    let namespaces = manifest.get("extensions").and_then(Value::as_object);
    for extension in namespaces.into_iter().flat_map(|e| e.keys()) {
        if is_dir(&path::join2(dir, extension)) {
            parts.warn(format!(
                "{extension}/ holds one client's own files; not imported"
            ));
        }
    }

    let manifest = Some(&manifest);
    let name = scalar_string(js::prop(manifest, "name")).unwrap_or_else(|| dir_name(dir));
    let version = scalar_string(js::prop(manifest, "version")).unwrap_or_else(|| "0.1.0".into());
    let owner = owner(js::prop(manifest, "author"), &name, namespace);
    Ok(Some(parts.into_plugin(
        &name,
        version,
        owner,
        description(manifest),
    )))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn temp_dir() -> String {
        crate::core::fsx::mkdtemp(&path::join2(
            &crate::core::fsx::tmpdir(),
            "mochila-agent-plugins-",
        ))
        .unwrap()
    }

    #[test]
    fn a_plugin_json_without_the_schema_is_another_harness_s() {
        let dir = temp_dir();
        crate::core::fsx::write(&path::join2(&dir, "plugin.json"), br#"{"name":"x"}"#).unwrap();

        let found = manifest(&dir);
        std::fs::remove_dir_all(&dir).unwrap();

        assert_eq!(found, None);
    }

    #[test]
    fn a_relative_path_to_a_plugin_file_goes_through_the_root() {
        let dir = temp_dir();
        crate::core::fsx::write(&path::join2(&dir, "srv/main.py"), b"").unwrap();
        let portable = json!({
            "type": "stdio",
            "command": "python3",
            "args": ["srv/main.py", "--mode", "fast", "${PLUGIN_DATA}/db"]
        });

        let config = canonical(&dir, "s", &portable, &mut Components::default());
        std::fs::remove_dir_all(&dir).unwrap();

        assert_eq!(
            config["args"],
            json!([
                "${CLAUDE_PLUGIN_ROOT}/srv/main.py",
                "--mode",
                "fast",
                "${CLAUDE_PLUGIN_DATA}/db"
            ])
        );
    }
}
