//! Agent Plugins (agent-plugins.org): the vendor-neutral plugin format several harnesses
//! read. A plugin is `plugin.json`, `skills/` and `mcp.json` at fixed places; the format has
//! no marketplace and no installer, so this target only builds and imports.

pub mod import;
pub mod mcp;

use serde_json::{Map, Value};

use crate::core::diagnostics::Result;
use crate::kit::{
    Artifact, ArtifactKind, HarnessAdapter, InstallMethod, PluginCtx, ResolvedMarketplace, Scope,
    copy_dir, insert_opt, json_file, manifest_header, place_file,
};
use crate::schema::{Component, Plugin};

const TARGET: &str = "agent-plugins";

/// The version mochila writes. A client must reject a plugin whose version it doesn't know,
/// and Codex 0.180, Cursor 2026.12.29 and VS Code 1.151 know only 1.0.0, so a 1.1.0 plugin
/// would load in none of them (docs/harness-research.md, Agent Plugins).
const SPEC_VERSION: &str = "1.0.0";

/// Bump with `SPEC_VERSION`.
const TARGET_SCHEMA: &str = "agent-plugins/1.0.0";

/// The kinds other targets place that the format has no component for.
const UNSUPPORTED_KINDS: [&str; 3] = ["agent", "command", "hook"];

/// The canonical identifier of one of the format's schemas (`plugin`, `mcp`).
fn schema_id(file: &str) -> String {
    format!("https://agent-plugins.org/schemas/{SPEC_VERSION}/{file}.schema.json")
}

/// Whether the format accepts a plugin's name: 1 to 64 characters, no `-` at either end
/// and no `--`. The rest of its rule is already mochila's.
fn valid_name(name: &str) -> bool {
    name.len() <= 64 && !name.starts_with('-') && !name.ends_with('-') && !name.contains("--")
}

pub struct AgentPlugins;

impl HarnessAdapter for AgentPlugins {
    fn target(&self) -> &'static str {
        TARGET
    }

    fn version(&self) -> &'static str {
        "0.1.0"
    }

    fn target_schema(&self) -> &'static str {
        TARGET_SCHEMA
    }

    fn install_method(&self, _scope: Scope, _cwd: &str) -> InstallMethod {
        InstallMethod::Unsupported(
            "Agent Plugins is a format, not an agent; install for the agent you use",
        )
    }

    fn transform(&self, component: &Component, ctx: &PluginCtx) -> Result<Vec<Artifact>> {
        let reference = component.reference();
        let leaf = component.leaf_name();
        match component.kind() {
            "skill" => copy_dir(
                ctx,
                reference,
                &format!("skills/{leaf}"),
                ArtifactKind::Skill,
            ),
            "file" => place_file(ctx, reference, ArtifactKind::Hook),
            // The server's own files and its original server.json; mcp.json runs it.
            "mcp" => copy_dir(ctx, reference, &format!("mcp/{leaf}"), ArtifactKind::Mcp),
            _ => Ok(Vec::new()),
        }
    }

    fn emit_manifest(&self, plugin: &Plugin, ctx: &PluginCtx) -> Result<Vec<Artifact>> {
        if !valid_name(&plugin.name) {
            ctx.warn(format!(
                "Agent Plugins doesn't accept the name \"{}\" (at most 64 characters, no \"-\" at the start or end, no \"--\")",
                plugin.name
            ));
        }
        let left_out: Vec<String> = ctx
            .components()
            .filter(|c| UNSUPPORTED_KINDS.contains(&c.kind()))
            .map(|c| format!("{} {}", c.kind(), c.leaf_name()))
            .collect();
        if !left_out.is_empty() {
            ctx.warn(format!(
                "Agent Plugins {SPEC_VERSION} holds only skills and MCP servers; left out {}",
                left_out.join(", ")
            ));
        }

        let mut manifest = Map::new();
        manifest.insert("$schema".into(), schema_id("plugin").into());
        manifest.extend(manifest_header(plugin));
        insert_opt(&mut manifest, "license", plugin.license.as_deref());
        ctx.merge_native_manifest(&mut manifest);
        let mut artifacts = vec![Artifact::new(
            "plugin.json",
            json_file(&Value::Object(manifest)),
            ArtifactKind::Manifest,
        )];

        let servers = crate::kit::mcp::servers(ctx, |server| {
            let name = crate::kit::mcp::server_name(server);
            match mcp::run_config(server) {
                Ok((config, dropped)) => {
                    if !dropped.is_empty() {
                        ctx.warn(format!(
                            "Agent Plugins can't refer to an environment variable; MCP server {name} goes without {}",
                            dropped.join(", ")
                        ));
                    }
                    Some(config)
                }
                Err(why) => {
                    ctx.warn(format!("left out MCP server {name}: {why}"));
                    None
                }
            }
        });
        if !servers.is_empty() {
            let mut file = Map::new();
            file.insert("$schema".into(), schema_id("mcp").into());
            file.insert("mcpServers".into(), Value::Object(servers));
            artifacts.push(Artifact::new(
                "mcp.json",
                json_file(&Value::Object(file)),
                ArtifactKind::Mcp,
            ));
        }
        Ok(artifacts)
    }

    /// The format has no marketplace.
    fn emit_catalog(&self, _marketplace: &ResolvedMarketplace) -> Vec<Artifact> {
        Vec::new()
    }

    fn importer(&self) -> Option<crate::kit::import::Importer> {
        Some(import::import_agent_plugins)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kebab_case_name_is_accepted() {
        assert!(valid_name("code-review"));
    }

    #[test]
    fn a_doubled_hyphen_is_refused() {
        assert!(!valid_name("code--review"));
    }

    #[test]
    fn a_name_over_64_characters_is_refused() {
        assert!(!valid_name(&"a".repeat(65)));
    }
}
