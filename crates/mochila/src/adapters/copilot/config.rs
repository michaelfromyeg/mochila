//! Copilot CLI's own config, for `mochila apply`. The user's is in `~/.copilot`: sub-agents
//! in `agents/`, MCP servers in `mcp-config.json`, hooks in `hooks/`, settings in
//! `settings.json` and instructions in `copilot-instructions.md`. A project's is in
//! `.github`, with MCP servers in `.mcp.json` and instructions in AGENTS.md. Skills go on
//! the shared `.agents/skills` path in both.
//!
//! In a project Copilot also reads Claude Code's commands, hooks and `.mcp.json` (but
//! nothing in `~/.claude`). When this apply writes those for Claude Code, Copilot gets no
//! copy of its own, or each hook would run twice.
//! Source: `copilot help config` and runs of Copilot CLI 1.0.129, see harness-research.md.

use serde_json::{Value, json};

use super::{COMPAT, agent_without_model, copilot_event, hook_entries};
use crate::core::diagnostics::Result;
use crate::kit::config::{
    ApplyScope, ConfigAdapter, ConfigCtx, ConfigFormat, McpLaunch, Owned, PlaceResult, Placement,
    git_ignored_only, passthrough_entries, permission_mode, place_agents_md, place_file, place_mcp,
    place_tree, placed_by_another_target, read_from_another_target, read_hook_groups,
    read_settings, rules, skip,
};
use crate::kit::env_refs::{EnvSyntax, braces};
use crate::kit::frontmatter::command_skill;
use crate::kit::import::SetupSource;
use crate::kit::{HarnessCompat, strings};
use crate::schema::Component;

/// An `mcpServers` entry, with every tool of the server on.
pub fn copilot_mcp_entry(launch: &McpLaunch) -> Value {
    let mut entry = match launch {
        McpLaunch::Stdio { command, args, env } => {
            let mut entry = json!({ "type": "local", "command": command, "args": args });
            if !env.is_empty() {
                entry["env"] = Value::Object(env.clone());
            }
            entry
        }
        McpLaunch::Remote {
            transport,
            url,
            headers,
        } => {
            let mut entry = json!({ "type": transport, "url": url });
            if !headers.is_empty() {
                entry["headers"] = Value::Object(headers.clone());
            }
            entry
        }
    };
    entry["tools"] = json!(["*"]);
    entry
}

pub struct CopilotConfig;

impl ConfigAdapter for CopilotConfig {
    fn target(&self) -> &'static str {
        "copilot"
    }

    fn name(&self) -> &'static str {
        "Copilot CLI"
    }

    fn harness(&self) -> Option<&HarnessCompat> {
        Some(&COMPAT)
    }

    fn setup(&self) -> SetupSource {
        super::setup::SETUP
    }

    fn place(&self, component: &Component, ctx: &ConfigCtx) -> Result<Vec<PlaceResult>> {
        let user = ctx.scope == ApplyScope::User;
        let dir = if user { ".copilot" } else { ".github" };
        let reference = component.reference();
        let leaf = component.leaf_name();
        let claude_too = !user && placed_by_another_target(component, ctx, &["claude"]);
        if ctx.scope == ApplyScope::Local {
            // Copilot has no per-developer variant of these files. It reads the
            // settings.local.json Claude Code's local hooks go to, but not the
            // ~/.claude.json its local MCP servers go to.
            let project = ctx.with_scope(ApplyScope::Project);
            return match component.kind() {
                "mcp" => mcp(&project, reference, ".mcp.json").map(git_ignored_only),
                "hook" if !claude_too => hooks(&project, reference, dir).map(git_ignored_only),
                _ => Ok(Vec::new()),
            };
        }
        match component.kind() {
            // Copilot loads a skill it finds in two places once, .agents/skills first.
            "skill" => place_tree(ctx, reference, &format!(".agents/skills/{leaf}")),
            // Of two sub-agents with one name, Copilot loads the one in .github/agents, so
            // it doesn't get Claude Code's `model`.
            "agent" => {
                let files = ctx.files(reference)?;
                if !(files.len() == 1 && files[0].rel.ends_with(".md")) {
                    return Ok(Vec::new());
                }
                let dest = format!("{dir}/agents/{leaf}.agent.md");
                Ok(vec![match agent_without_model(&files[0].contents) {
                    Some(contents) => PlaceResult::Place(Placement::file(dest, contents)),
                    None => place_file(ctx, reference, &dest)?,
                }])
            }
            "command" if claude_too => read_from_another_target(component, ctx, &["claude"]),
            "command" => {
                let same_name = |c: &Component| {
                    c.kind() == "skill" && c.is_for("copilot") && c.leaf_name() == leaf
                };
                if ctx.plugin.components.iter().any(same_name) {
                    return Ok(vec![skip(
                        "Copilot runs a command as a skill, and the plugin has a skill of the same name",
                    )]);
                }
                Ok(vec![PlaceResult::Place(Placement::file(
                    format!("{dir}/skills/{leaf}/SKILL.md"),
                    command_skill(&ctx.read_string(reference)?, &leaf),
                ))])
            }
            "instructions" => {
                let mut placed =
                    place_agents_md(component, ctx, ".copilot/copilot-instructions.md")?;
                if !user && !ctx.same_for(component, &["claude"])? {
                    placed.push(skip(
                        "Copilot reads CLAUDE.md too, so it also gets Claude Code's mochila:only text",
                    ));
                }
                Ok(placed)
            }
            "mcp" if claude_too => Ok(Vec::new()),
            "mcp" if user => mcp(ctx, reference, ".copilot/mcp-config.json"),
            "mcp" => mcp(ctx, reference, ".mcp.json"),
            "hook" if claude_too => Ok(Vec::new()),
            "hook" => hooks(ctx, reference, dir),
            "settings" => Ok(settings(&read_settings(ctx, reference)?, user)),
            _ => Ok(Vec::new()),
        }
    }
}

fn mcp(ctx: &ConfigCtx, reference: &str, file: &str) -> Result<Vec<PlaceResult>> {
    place_mcp(
        ctx,
        reference,
        file,
        ConfigFormat::Json,
        &["mcpServers"],
        EnvSyntax::Everywhere(braces),
        |launch| Some(copilot_mcp_entry(launch)),
    )
}

/// Copilot reads every JSON file in its hooks directory; mochila's share one.
fn hooks(ctx: &ConfigCtx, reference: &str, dir: &str) -> Result<Vec<PlaceResult>> {
    if !reference.ends_with(".json") {
        return Ok(Vec::new());
    }
    let file = format!("{dir}/hooks/mochila.json");
    let mut placed = Vec::new();
    let mut skips = Vec::new();
    for (event, group) in read_hook_groups(ctx, reference, "")? {
        let Some((key, claude_payload)) = copilot_event(&event) else {
            skips.push(skip(format!("Copilot has no {event} hook event; left out")));
            continue;
        };
        if !claude_payload {
            skips.push(skip(format!(
                "{event} hooks run, but with Copilot's own payload rather than Claude Code's"
            )));
        }
        placed.extend(hook_entries(&group).into_iter().map(|entry| {
            PlaceResult::Place(Placement::element(
                &file,
                ConfigFormat::Json,
                strings(&["hooks", key]),
                entry,
            ))
        }));
    }
    if !placed.is_empty() {
        let version = Placement::new(
            &file,
            Owned::Entry {
                format: ConfigFormat::Json,
                key: strings(&["version"]),
                value: json!(1),
                shared: true,
            },
        );
        placed.insert(0, PlaceResult::Place(version));
    }
    placed.extend(skips);
    Ok(placed)
}

/// Settings (`copilot help config`, 1.0.129), the user's only: a repository's settings file
/// takes few of them. Tool rules are command-line flags, with no setting.
fn settings(settings: &Value, user: bool) -> Vec<PlaceResult> {
    if !user {
        return vec![skip("Copilot takes these settings from the user only")];
    }
    let entry = |key: &str, value: Value| {
        PlaceResult::Place(Placement::entry(
            ".copilot/settings.json",
            ConfigFormat::Json,
            strings(&[key]),
            value,
        ))
    };
    let mut out = Vec::new();
    match permission_mode(settings) {
        Some("ask") => out.push(entry("defaultPermissionMode", "manual".into())),
        Some("auto") => out.push(entry("defaultPermissionMode", "assisted".into())),
        Some("bypass") => out.push(entry("defaultPermissionMode", "allow-all".into())),
        Some(mode) => out.push(skip(format!(
            "permissions.mode {mode}: Copilot has no edits-only mode"
        ))),
        None => {}
    }
    for list in ["allow", "ask", "deny"] {
        if !rules(settings, list).is_empty() {
            out.push(skip(format!(
                "permissions.{list}: Copilot takes tool rules only as command-line flags"
            )));
        }
    }
    if let Some(model) = settings.pointer("/model/copilot") {
        out.push(entry("model", model.clone()));
    }
    if let Some(effort) = settings.get("effort") {
        out.push(entry("effortLevel", effort.clone()));
    }
    if settings
        .get("env")
        .and_then(Value::as_object)
        .is_some_and(|env| !env.is_empty())
    {
        out.push(skip(
            "env: Copilot has no setting for command environment variables",
        ));
    }
    if settings.get("attribution") == Some(&Value::Bool(false)) {
        out.push(entry("includeCoAuthoredBy", false.into()));
    }
    out.extend(passthrough_entries(
        ".copilot/settings.json",
        ConfigFormat::Json,
        settings.pointer("/passthrough/copilot"),
    ));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_remote_server_keeps_its_transport_and_headers() {
        let launch = McpLaunch::Remote {
            transport: "sse",
            url: "https://x/sse".into(),
            headers: json!({ "K": "v" }).as_object().cloned().unwrap(),
        };
        assert_eq!(
            copilot_mcp_entry(&launch),
            json!({ "type": "sse", "url": "https://x/sse", "headers": { "K": "v" }, "tools": ["*"] })
        );
    }

    #[test]
    fn bypass_is_allow_all_for_the_user() {
        let placed = settings(&json!({ "permissions": { "mode": "bypass" } }), true);
        let [PlaceResult::Place(p)] = placed.as_slice() else {
            panic!("one placement");
        };
        assert_eq!(
            p.owned,
            Owned::Entry {
                format: ConfigFormat::Json,
                key: strings(&["defaultPermissionMode"]),
                value: "allow-all".into(),
                shared: false,
            }
        );
    }
}
