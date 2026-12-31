//! `mochila import ~/.gemini`: the setup someone has in Antigravity, or a project's
//! `.agents`.

use serde_json::Value;

use super::translate::canonical_hook;
use crate::core::diagnostics::Result;
use crate::core::fsx::exists;
use crate::kit::import::{Setup, SetupDir, SetupSource, named_objects, read_config};

pub const SETUP: SetupSource = SetupSource {
    user: &[".gemini/config", ".gemini"],
    project: Some(".agents"),
    home_file: None,
    read,
};

fn read(at: &SetupDir, setup: &mut Setup) -> Result<()> {
    let places = if at.user {
        [".gemini/GEMINI.md", ".gemini/AGENTS.md"]
    } else {
        ["AGENTS.md", "GEMINI.md"]
    };
    setup.instructions(&places.map(|p| at.beside(p)), Vec::new())?;
    setup.skills(&at.dir)?;
    setup.skills(&at.beside(".agents"))?;
    setup.agents(&at.within("agents"))?;
    read_hooks(at, setup)?;
    let config = read_config(&at.within("mcp_config.json"))?;
    for (name, mut cfg) in named_objects(config.as_ref(), "mcpServers") {
        if let Some(url) = cfg.shift_remove("serverUrl") {
            cfg.insert("url".into(), url);
        }
        setup.server(&name, cfg);
    }
    if exists(&at.within("workflows")) {
        setup.warn("workflows/ isn't imported; Antigravity now uses skills instead");
    }
    Ok(())
}

/// hooks.json holds named groups of events. Only the hooks mochila put there are portable:
/// one written for Antigravity reads its JSON and answers in it, which no other harness
/// understands.
fn read_hooks(at: &SetupDir, setup: &mut Setup) -> Result<()> {
    let config = read_config(&at.within("hooks.json"))?;
    let mut groups = Vec::new();
    let mut own = 0;
    for (_, events) in config
        .as_ref()
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        for (event, entries) in events.as_object().into_iter().flatten() {
            for entry in entries.as_array().into_iter().flatten() {
                match canonical_hook(entry) {
                    Some(group) => groups.push((event.clone(), group)),
                    None => own += 1,
                }
            }
        }
    }
    if own > 0 {
        setup.warn(format!(
            "{own} hook(s) are written for Antigravity's own input and answers; not imported"
        ));
    }
    setup.hooks(groups);
    Ok(())
}
