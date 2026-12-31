//! `mochila import ~/.config/opencode`: the setup someone has in OpenCode, or a project's
//! `.opencode` and `opencode.json`.

use std::sync::LazyLock;

use regex::{Captures, Regex};
use serde_json::{Map, Value};

use super::import::{command_argv, mcp_servers};
use crate::core::diagnostics::Result;
use crate::js;
use crate::kit::env_refs::braces;
use crate::kit::frontmatter;
use crate::kit::import::{
    Setup, SetupDir, SetupSource, files_with_ext, named_objects, read_config, rewrite_strings,
};

pub const SETUP: SetupSource = SetupSource {
    user: &[".config/opencode"],
    project: Some(".opencode"),
    home_file: None,
    read,
};

fn read(at: &SetupDir, setup: &mut Setup) -> Result<()> {
    let agents_md = if at.user {
        at.within("AGENTS.md")
    } else {
        at.beside("AGENTS.md")
    };
    setup.instructions(&[agents_md], Vec::new())?;
    setup.skills(&at.dir)?;
    setup.skills(&at.beside(".agents"))?;
    // The singular names are older ones OpenCode still reads.
    for sub in ["agents", "agent"] {
        setup.agents(&at.within(sub))?;
    }
    for sub in ["commands", "command"] {
        setup.commands(&at.within(sub))?;
    }

    // OpenCode merges every one of these; the later ones win.
    let mut files = vec![at.within("opencode.json"), at.within("opencode.jsonc")];
    if !at.user {
        files.splice(
            0..0,
            [at.beside("opencode.json"), at.beside("opencode.jsonc")],
        );
    }
    let mut servers = Map::new();
    for file in files {
        let Some(mut config) = read_config(&file)? else {
            continue;
        };
        rewrite_strings(&mut config, &references);
        servers.extend(mcp_servers(Some(&config)));
        inline_agents(&config, setup);
        inline_commands(&config, setup);
        for (key, what) in [("instructions", "instruction files"), ("plugin", "plugins")] {
            if js::truthy(js::prop(Some(&config), key)) {
                setup.warn(format!("the {what} opencode.json lists aren't imported"));
            }
        }
    }
    for (name, cfg) in servers {
        if let Value::Object(cfg) = cfg {
            setup.server(&name, claude_shape(cfg));
        }
    }
    if ["plugins", "plugin"].iter().any(|sub| {
        [".js", ".ts"]
            .iter()
            .any(|ext| files_with_ext(&at.within(sub), ext).is_ok_and(|files| !files.is_empty()))
    }) {
        setup.warn("OpenCode's plugins are JavaScript it runs itself; not imported");
    }
    Ok(())
}

/// `{env:NAME}` as `${NAME}`.
fn references(text: &str) -> String {
    static ENV: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\{env:([A-Za-z_]\w*)\}").unwrap());
    ENV.replace_all(text, |c: &Captures| braces(&c[1]))
        .into_owned()
}

/// Sub-agents written in opencode.json rather than in files of their own.
fn inline_agents(config: &Value, setup: &mut Setup) {
    for (name, mut fields) in named_objects(Some(config), "agent") {
        match fields.shift_remove("prompt") {
            Some(Value::String(prompt)) if !prompt.contains("{file:") => {
                setup.agent(&name, fields, &format!("{prompt}\n"));
            }
            // Without one, the entry only adjusts an agent defined elsewhere.
            None => {}
            Some(_) => setup.warn(format!(
                "agent {name}'s prompt is in a file opencode.json names; not imported"
            )),
        }
    }
}

fn inline_commands(config: &Value, setup: &mut Setup) {
    for (name, mut fields) in named_objects(Some(config), "command") {
        if let Some(Value::String(template)) = fields.shift_remove("template") {
            let md = frontmatter::render(&Value::Object(fields), &format!("{template}\n"));
            setup.command(&name, md);
        }
    }
}

/// An `mcp` entry with its argv split into a command and arguments, and `environment` as
/// `env`.
fn claude_shape(mut cfg: Map<String, Value>) -> Map<String, Value> {
    cfg.shift_remove("type");
    let mut argv = command_argv(cfg.shift_remove("command").as_ref()).into_iter();
    if let Some(command) = argv.next() {
        cfg.insert("command".into(), command);
        cfg.insert("args".into(), argv.collect());
    }
    if let Some(env) = cfg.shift_remove("environment") {
        cfg.insert("env".into(), env);
    }
    cfg
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_local_servers_argv_is_a_command_and_its_arguments() {
        let cfg = json!({
            "type": "local", "command": ["npx", "-y", "srv"], "environment": { "A": "1" }, "timeout": 5
        });
        assert_eq!(
            Value::Object(claude_shape(cfg.as_object().unwrap().clone())),
            json!({ "timeout": 5, "command": "npx", "args": ["-y", "srv"], "env": { "A": "1" } })
        );
    }

    #[test]
    fn its_references_become_plain_ones() {
        assert_eq!(references("Bearer {env:TOKEN}"), "Bearer ${TOKEN}");
    }
}
