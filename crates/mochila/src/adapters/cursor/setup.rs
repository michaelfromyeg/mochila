//! `mochila import ~/.cursor`: the setup someone has in Cursor, or a project's `.cursor`.

use std::sync::LazyLock;

use regex::{Captures, Regex};
use serde_json::Value;

use super::import::canonical_hooks;
use crate::core::diagnostics::Result;
use crate::js;
use crate::kit::env_refs::braces;
use crate::kit::frontmatter;
use crate::kit::import::{
    Setup, SetupDir, SetupSource, files_with_ext, hook_groups, named_objects, read_config,
    read_file, rewrite_strings,
};
use crate::path;

pub const SETUP: SetupSource = SetupSource {
    user: &[".cursor"],
    project: Some(".cursor"),
    home_file: None,
    read,
};

fn read(at: &SetupDir, setup: &mut Setup) -> Result<()> {
    let rules = always_on_rules(&at.within("rules"), setup)?;
    // The user's instructions are in Cursor's settings, not in a file.
    let agents_md = (!at.user).then(|| at.beside("AGENTS.md"));
    setup.instructions(agents_md.as_slice(), rules)?;
    setup.skills(&at.dir)?;
    setup.skills(&at.beside(".agents"))?;
    setup.agents(&at.within("agents"))?;
    setup.commands(&at.within("commands"))?;

    let hooks = read_config(&at.within("hooks.json"))?;
    if let Some(events) = js::prop(hooks.as_ref(), "hooks").and_then(Value::as_object) {
        let events = canonical_hooks(events, setup.parts(), str::to_string);
        if !events.is_empty() {
            setup.warn(
                "hook scripts written for Cursor read Cursor's JSON on stdin; check them before other harnesses run them",
            );
        }
        setup.hooks(hook_groups(Some(&Value::Object(events))));
    }

    let mut config = read_config(&at.within("mcp.json"))?;
    if let Some(config) = &mut config {
        rewrite_strings(config, &references);
    }
    for (name, cfg) in named_objects(config.as_ref(), "mcpServers") {
        let text = crate::json::to_js_string(&Value::Object(cfg.clone()));
        if text.contains("${workspaceFolder") {
            setup.warn(format!(
                "MCP server {name} uses ${{workspaceFolder}}, which only Cursor fills in; not imported"
            ));
            continue;
        }
        setup.server(&name, cfg);
    }
    Ok(())
}

/// `${env:NAME}` as `${NAME}`, and `${userHome}` as the variable that holds it.
fn references(text: &str) -> String {
    static ENV: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\$\{env:([A-Za-z_]\w*)\}").unwrap());
    ENV.replace_all(text, |c: &Captures| braces(&c[1]))
        .replace("${userHome}", "${HOME}")
}

/// The text of the rules Cursor always applies. The others depend on the files in use or
/// the task, which instructions can't.
fn always_on_rules(dir: &str, setup: &mut Setup) -> Result<Vec<String>> {
    let mut texts = Vec::new();
    for file in files_with_ext(dir, ".mdc")? {
        let text = String::from_utf8_lossy(&read_file(&path::join2(dir, &file))?).into_owned();
        let rule = frontmatter::parse_lenient(&text);
        if rule.get("alwaysApply") == Some(&Value::Bool(true)) {
            texts.push(rule.body.trim_start().to_string());
        } else {
            setup.warn(format!(
                "rule {file} applies only at times; make it a skill to share it"
            ));
        }
    }
    Ok(texts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursors_references_become_plain_ones() {
        assert_eq!(
            references("Bearer ${env:TOKEN} ${userHome}/x"),
            "Bearer ${TOKEN} ${HOME}/x"
        );
    }
}
