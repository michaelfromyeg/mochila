//! `mochila import ~/.claude`: the setup someone has in Claude Code, or a project's `.claude`.
//! Its formats are mochila's own, so files come over as they are.

use serde_json::Value;

use crate::core::diagnostics::Result;
use crate::js;
use crate::kit::ArtifactKind;
use crate::kit::import::{
    Setup, SetupDir, SetupSource, hook_groups, is_dir, named_objects, read_json,
};

pub const SETUP: SetupSource = SetupSource {
    user: &[".claude"],
    project: Some(".claude"),
    home_file: Some(".claude.json"),
    read,
};

fn read(at: &SetupDir, setup: &mut Setup) -> Result<()> {
    // Claude Code reads a project's CLAUDE.md from its root and from `.claude`, so both go in.
    let mut instructions = vec![at.within("CLAUDE.md")];
    if !at.user {
        instructions.insert(0, at.beside("CLAUDE.md"));
    }
    setup.instructions(&instructions, Vec::new())?;
    setup.skills(&at.dir)?;
    for (sub, key, kind) in [
        ("agents", "agent", ArtifactKind::Agent),
        ("commands", "command", ArtifactKind::Command),
    ] {
        setup.parts().add_files(&at.dir, sub, ".md", key, kind)?;
    }
    let settings = read_json(&at.within("settings.json"));
    setup.hooks(hook_groups(js::prop(settings.as_ref(), "hooks")));
    let servers = at.beside(if at.user { ".claude.json" } else { ".mcp.json" });
    for (name, cfg) in named_objects(read_json(&servers).as_ref(), "mcpServers") {
        setup.server(&name, cfg);
    }
    warn_left_out(at, settings.as_ref(), setup);
    Ok(())
}

/// Claude Desktop's local MCP servers, the only thing it keeps in a file. Its config is in
/// the app's data directory, which each system puts somewhere else.
pub const DESKTOP_SETUP: SetupSource = SetupSource {
    user: &[
        "Library/Application Support/Claude",
        "AppData/Roaming/Claude",
        ".config/Claude",
    ],
    project: None,
    home_file: None,
    read: |at, setup| {
        let config = read_json(&at.within("claude_desktop_config.json"));
        for (name, cfg) in named_objects(config.as_ref(), "mcpServers") {
            setup.server(&name, cfg);
        }
        Ok(())
    },
};

/// What stays in Claude Code only.
fn warn_left_out(at: &SetupDir, settings: Option<&Value>, setup: &mut Setup) {
    let plugins = js::prop(settings, "enabledPlugins")
        .and_then(Value::as_object)
        .map_or(0, |p| p.values().filter(|on| js::truthy(Some(on))).count());
    if plugins > 0 {
        setup.warn(format!(
            "{plugins} Claude Code plugin(s) are enabled; they stay in Claude Code"
        ));
    }
    if js::prop(settings, "permissions").is_some() {
        setup.warn(
            "permissions aren't imported; to share them, add a settings component (docs/authoring.md)",
        );
    }
    for (sub, what) in [("rules", "rules"), ("output-styles", "output styles")] {
        if is_dir(&at.within(sub)) {
            setup.warn(format!(
                "{what} ({sub}/) have no mochila equivalent; not imported"
            ));
        }
    }
}
