//! `mochila import ~/.copilot`: the setup someone has in Copilot CLI, or a project's
//! `.github` and `.mcp.json`.

use std::sync::LazyLock;

use regex::{Captures, Regex};
use serde_json::{Value, json};

use super::import::canonical_hooks;
use crate::core::diagnostics::Result;
use crate::core::fsx::exists;
use crate::js;
use crate::kit::env_refs::braces;
use crate::kit::import::{
    Setup, SetupDir, SetupSource, files_with_ext, hook_groups, named_objects, read_config,
    rewrite_strings,
};
use crate::path;

pub const SETUP: SetupSource = SetupSource {
    user: &[".copilot"],
    project: Some(".github"),
    home_file: None,
    read,
};

fn read(at: &SetupDir, setup: &mut Setup) -> Result<()> {
    let mut instructions = vec![at.within("copilot-instructions.md")];
    if !at.user {
        instructions.insert(0, at.beside("AGENTS.md"));
    }
    setup.instructions(&instructions, Vec::new())?;
    setup.skills(&at.beside(".agents"))?;
    setup.skills(&at.dir)?;
    setup.agents(&at.within("agents"))?;

    let mut groups = Vec::new();
    let mut own_input = false;
    let hooks = at.within("hooks");
    for file in files_with_ext(&hooks, ".json")? {
        let config = read_config(&path::join2(&hooks, &file))?;
        if let Some(events) = js::prop(config.as_ref(), "hooks").and_then(Value::as_object) {
            own_input |= events.keys().any(|e| e.starts_with(char::is_lowercase));
            let events = canonical_hooks(events, setup.parts(), str::to_string);
            groups.extend(hook_groups(Some(&Value::Object(events))));
        }
    }
    if own_input {
        setup.warn(
            "hook scripts for Copilot's camelCase events read Copilot's JSON on stdin; check them before other harnesses run them",
        );
    }
    setup.hooks(groups);

    // A project's .github/mcp.json counts only without a .mcp.json.
    let servers = if at.user {
        at.within("mcp-config.json")
    } else {
        let shared = at.beside(".mcp.json");
        if exists(&shared) {
            shared
        } else {
            at.within("mcp.json")
        }
    };
    let mut config = read_config(&servers)?;
    if let Some(config) = &mut config {
        rewrite_strings(config, &references);
    }
    for (name, mut cfg) in named_objects(config.as_ref(), "mcpServers") {
        // Every tool, which is what the other harnesses offer anyway.
        if cfg.get("tools") == Some(&json!(["*"])) {
            cfg.shift_remove("tools");
        }
        setup.server(&name, cfg);
    }
    if !files_with_ext(&at.within("instructions"), ".instructions.md")?.is_empty() {
        setup.warn(
            "instructions/ holds instructions for some files only; make them skills to share them",
        );
    }
    Ok(())
}

/// `$NAME`, which Copilot also reads, as `${NAME}`.
fn references(text: &str) -> String {
    static BARE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\$([A-Za-z_]\w*)").unwrap());
    BARE.replace_all(text, |c: &Captures| braces(&c[1]))
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bare_reference_gets_braces_and_a_braced_one_keeps_them() {
        assert_eq!(references("$TOKEN ${KEY}"), "${TOKEN} ${KEY}");
    }
}
