//! `mochila import ~/.codex`: the setup someone has in Codex, or a project's `.codex`.

use serde_json::{Map, Value, json};

use super::import::agent_parts;
use crate::core::config_doc::ConfigDoc;
use crate::core::diagnostics::Result;
use crate::core::fsx::exists;
use crate::js;
use crate::kit::config::ConfigFormat;
use crate::kit::env_refs::braces;
use crate::kit::import::{
    Setup, SetupDir, SetupSource, files_with_ext, hook_groups, named_objects, read_config,
    read_file,
};
use crate::path;

pub const SETUP: SetupSource = SetupSource {
    user: &[".codex"],
    project: Some(".codex"),
    home_file: None,
    read,
};

fn read(at: &SetupDir, setup: &mut Setup) -> Result<()> {
    // An AGENTS.override.md replaces the AGENTS.md beside it.
    let instructions = |name: &str| {
        if at.user {
            at.within(name)
        } else {
            at.beside(name)
        }
    };
    let mut agents_md = instructions("AGENTS.override.md");
    if !exists(&agents_md) {
        agents_md = instructions("AGENTS.md");
    }
    setup.instructions(&[agents_md], Vec::new())?;
    setup.skills(&at.beside(".agents"))?;
    setup.skills(&at.dir)?;
    let agents = at.within("agents");
    for file in files_with_ext(&agents, ".toml")? {
        let toml_file = path::join2(&agents, &file);
        let text = String::from_utf8_lossy(&read_file(&toml_file)?).into_owned();
        let (fields, body) = agent_parts(&toml_file, &text)?;
        setup.agent(file.trim_end_matches(".toml"), fields, &body);
    }
    let config_file = at.within("config.toml");
    let config = if exists(&config_file) {
        let text = String::from_utf8_lossy(&read_file(&config_file)?).into_owned();
        let doc = ConfigDoc::open(ConfigFormat::Toml, Some(&text), &config_file)?;
        let get = |key: &str| Some((key.to_string(), doc.get(&[key.to_string()])?));
        let keys = ["mcp_servers", "hooks"].into_iter().filter_map(get);
        Some(Value::Object(keys.collect()))
    } else {
        None
    };
    // Codex runs the hooks in both files.
    let hooks = read_config(&at.within("hooks.json"))?;
    let mut groups = hook_groups(js::prop(hooks.as_ref(), "hooks"));
    groups.extend(hook_groups(js::prop(config.as_ref(), "hooks")));
    setup.hooks(groups);
    for (name, cfg) in named_objects(config.as_ref(), "mcp_servers") {
        setup.server(&name, claude_shape(cfg));
    }
    Ok(())
}

/// A `[mcp_servers.<name>]` table with the variables Codex keeps in fields of their own
/// (`codex_mcp_table` writes them) as references.
fn claude_shape(mut cfg: Map<String, Value>) -> Map<String, Value> {
    let mut env = take_object(&mut cfg, "env");
    for var in take_list(&mut cfg, "env_vars") {
        // A plain name, or a table that also says where the variable comes from.
        if let Some(name) = var.as_str().or_else(|| var.get("name")?.as_str()) {
            env.insert(name.into(), braces(name).into());
        }
    }
    let mut headers = take_object(&mut cfg, "http_headers");
    for (header, var) in take_object(&mut cfg, "env_http_headers") {
        if let Some(name) = var.as_str() {
            headers.insert(header, braces(name).into());
        }
    }
    if let Some(Value::String(name)) = cfg.shift_remove("bearer_token_env_var") {
        let token = format!("Bearer {}", braces(&name));
        headers.insert("Authorization".into(), token.into());
    }
    if !env.is_empty() {
        cfg.insert("env".into(), json!(env));
    }
    if !headers.is_empty() {
        cfg.insert("headers".into(), json!(headers));
    }
    cfg
}

fn take_object(cfg: &mut Map<String, Value>, key: &str) -> Map<String, Value> {
    match cfg.shift_remove(key) {
        Some(Value::Object(map)) => map,
        _ => Map::new(),
    }
}

fn take_list(cfg: &mut Map<String, Value>, key: &str) -> Vec<Value> {
    match cfg.shift_remove(key) {
        Some(Value::Array(list)) => list,
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::codex::config::codex_mcp_table;
    use crate::kit::config::McpLaunch;

    #[test]
    fn a_table_codex_was_given_reads_back_as_it_was() {
        let headers =
            json!({ "Authorization": "Bearer ${TOKEN}", "X-Key": "${KEY}", "X-Team": "core" });
        let launch = McpLaunch::Remote {
            transport: "http",
            url: "https://x.test/mcp".into(),
            headers: headers.as_object().unwrap().clone(),
        };
        let table = codex_mcp_table(&launch).unwrap();

        let read = claude_shape(table.as_object().unwrap().clone());

        assert_eq!(
            Value::Object(read),
            json!({ "url": "https://x.test/mcp", "headers": headers })
        );
    }

    #[test]
    fn a_forwarded_variable_is_a_reference_to_itself() {
        let cfg = json!({ "command": "srv", "env_vars": ["TOKEN", { "name": "REGION" }] });

        let read = claude_shape(cfg.as_object().unwrap().clone());

        assert_eq!(
            Value::Object(read),
            json!({ "command": "srv", "env": { "TOKEN": "${TOKEN}", "REGION": "${REGION}" } })
        );
    }
}
