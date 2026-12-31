//! GitHub Copilot CLI: plugins (`plugin.json` at the plugin root) and marketplaces
//! (`.github/plugin/`).

pub mod config;
pub mod import;
pub mod mcp;
mod setup;

use serde_json::{Map, Value, json};

use crate::core::diagnostics::Result;
use crate::kit::frontmatter;
use crate::kit::{
    Artifact, ArtifactKind, HarnessAdapter, HarnessCompat, InstallMethod, MarketplaceSupport,
    PluginCli, PluginCtx, ResolvedMarketplace, Scope, author, catalog_plugin, copy_dir,
    dot_relative, hooks_file, json_file, manifest_header, place_hook, place_passthrough, strings,
};
use crate::schema::{Component, Plugin};

/// Bump on any change to Copilot's plugin or marketplace manifest shape (spec §5).
/// /2: the catalog moved to `.github/plugin/marketplace.json` with a `metadata` wrapper.
const TARGET_SCHEMA: &str = "copilot-plugin/2";

/// Copilot CLI and the version line mochila's Copilot formats were verified against: 1.0.129
/// (marketplace add and remove, plugin install and uninstall, and `--plugin-dir`).
pub static COMPAT: HarnessCompat = HarnessCompat {
    name: "Copilot CLI",
    version_command: Some("copilot --version"),
    range: ">=1.0.0 <2.0.0",
    marketplace: Some(MarketplaceSupport::Cli(CLI)),
};

pub const CLI: PluginCli = PluginCli {
    bin: "copilot",
    add_marketplace: |source| strings(&["plugin", "marketplace", "add", source]),
    // "Marketplace "x" already registered", exit 1 (Copilot CLI 1.0.124 and 1.0.129).
    already_added: Some("already registered"),
    remove_marketplace: |name| strings(&["plugin", "marketplace", "remove", name]),
    install: |plugin, mkt| strings(&["plugin", "install", &format!("{plugin}@{mkt}")]),
    // Copilot uninstalls by bare name.
    uninstall: |plugin, _mkt| strings(&["plugin", "uninstall", plugin]),
    scope_args: |_| Vec::new(),
};

pub struct Copilot;

/// Place a component that is a single Markdown file or a directory. A single file gets
/// the harness-required extension (e.g. `.agent.md`), not its source's.
fn copy_file_or_dir(
    ctx: &PluginCtx,
    reference: &str,
    dest_prefix: &str,
    ext: &str,
    kind: ArtifactKind,
) -> Result<Vec<Artifact>> {
    if ctx.list(reference).is_empty() {
        return Ok(vec![Artifact {
            executable: ctx.is_executable(reference),
            ..Artifact::new(format!("{dest_prefix}{ext}"), ctx.read(reference)?, kind)
        }]);
    }
    copy_dir(ctx, reference, dest_prefix, kind)
}

/// Copilot's hook events (docs.github.com/en/copilot/reference/hooks-configuration,
/// Dec 2026), each as (its camelCase name, the PascalCase alias it accepts, the
/// canonical event). A PascalCase name gets Claude Code-shaped (snake_case) payloads, so
/// it is what mochila writes where Copilot has one.
pub const EVENTS: [(&str, Option<&str>, Option<&str>); 14] = [
    ("agentStop", Some("Stop"), Some("Stop")),
    ("errorOccurred", Some("ErrorOccurred"), None),
    ("notification", None, Some("Notification")),
    (
        "permissionRequest",
        Some("PermissionRequest"),
        Some("PermissionRequest"),
    ),
    ("postToolUse", Some("PostToolUse"), Some("PostToolUse")),
    (
        "postToolUseFailure",
        Some("PostToolUseFailure"),
        Some("PostToolUseFailure"),
    ),
    ("preCompact", Some("PreCompact"), Some("PreCompact")),
    ("preToolUse", Some("PreToolUse"), Some("PreToolUse")),
    ("sessionEnd", Some("SessionEnd"), Some("SessionEnd")),
    ("sessionStart", Some("SessionStart"), Some("SessionStart")),
    ("subagentStart", None, Some("SubagentStart")),
    ("subagentStop", Some("SubagentStop"), Some("SubagentStop")),
    (
        "userPromptSubmitted",
        Some("UserPromptSubmit"),
        Some("UserPromptSubmit"),
    ),
    ("userPromptTransformed", None, None),
];

/// An agent without its `model`, or none when it names none. Copilot's model names aren't
/// Claude Code's, and a sub-agent with one it doesn't know (`sonnet`, `inherit`) fails when
/// called (1.0.129). `native.copilot.model` sets one for Copilot.
fn agent_without_model(md: &[u8]) -> Option<Vec<u8>> {
    let agent = frontmatter::parse_lenient(&String::from_utf8_lossy(md));
    let mut data = agent.data.as_object()?.clone();
    data.shift_remove("model")?;
    Some(frontmatter::render(&Value::Object(data), &agent.body).into_bytes())
}

/// The name mochila writes a canonical event under, and whether Copilot gives that name
/// Claude Code's payload: the PascalCase one, or the camelCase one (with Copilot's own
/// payload) where there is no PascalCase name.
fn copilot_event(event: &str) -> Option<(&'static str, bool)> {
    EVENTS
        .iter()
        .find(|(_, _, canonical)| *canonical == Some(event))
        .map(|(camel, pascal, _)| (pascal.unwrap_or(camel), pascal.is_some()))
}

/// A canonical hook group's handlers as Copilot's: `{type, command, timeout?, matcher?}`.
fn hook_entries(group: &Value) -> Vec<Value> {
    let handlers = group.get("hooks").and_then(Value::as_array);
    handlers
        .into_iter()
        .flatten()
        .map(|handler| {
            let mut entry = Map::new();
            for key in ["type", "command", "timeout"] {
                if let Some(v) = handler.get(key) {
                    entry.insert(key.into(), v.clone());
                }
            }
            if let Some(matcher) = group.get("matcher") {
                entry.insert("matcher".into(), matcher.clone());
            }
            Value::Object(entry)
        })
        .collect()
}

/// Canonical hook groups as Copilot's hooks file: one flat handler list per event.
fn copilot_events(groups: Vec<(String, Value)>, ctx: &PluginCtx) -> Map<String, Value> {
    let mut events = Map::new();
    for (event, group) in groups {
        let Some((key, claude_payload)) = copilot_event(&event) else {
            ctx.warn(format!("Copilot has no {event} hook event; left out"));
            continue;
        };
        if !claude_payload {
            ctx.warn(format!(
                "Copilot runs {event} hooks as {key}, with its own (camelCase) payload rather than Claude Code's"
            ));
        }
        let list = events
            .entry(key.to_string())
            .or_insert_with(|| Value::Array(Vec::new()));
        if let Value::Array(list) = list {
            list.extend(hook_entries(&group));
        }
    }
    events
}

impl HarnessAdapter for Copilot {
    fn target(&self) -> &'static str {
        "copilot"
    }

    fn version(&self) -> &'static str {
        "0.1.0"
    }

    fn target_schema(&self) -> &'static str {
        TARGET_SCHEMA
    }

    fn harness(&self) -> Option<&HarnessCompat> {
        Some(&COMPAT)
    }

    /// Copilot installs from a local marketplace through its CLI, for the user only,
    /// and loads the plugin from the marketplace in place (verified with Copilot CLI
    /// 1.0.123; installing a plugin directory directly is deprecated there).
    fn install_method(&self, scope: Scope, _cwd: &str) -> InstallMethod {
        if scope == Scope::Project {
            return InstallMethod::Unsupported(
                "Copilot installs plugins for the user only; use --scope user",
            );
        }
        InstallMethod::Cli(CLI)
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
            // Confirmed: agents are agents/<name>.agent.md.
            "agent" => {
                let mut agents = copy_file_or_dir(
                    ctx,
                    reference,
                    &format!("agents/{leaf}"),
                    ".agent.md",
                    ArtifactKind::Agent,
                )?;
                for agent in agents.iter_mut().filter(|a| a.rel_path.ends_with(".md")) {
                    if let Some(contents) = agent_without_model(&agent.contents) {
                        agent.contents = contents;
                    }
                }
                Ok(agents)
            }
            // Best-effort: Copilot's docs don't confirm a commands/ directory.
            "command" => copy_file_or_dir(
                ctx,
                reference,
                &format!("commands/{leaf}"),
                ".md",
                ArtifactKind::Command,
            ),
            "hook" => place_hook(ctx, reference),
            "file" => crate::kit::place_file(ctx, reference, ArtifactKind::Hook),
            // A verbatim provenance copy; the runnable config goes inline in plugin.json.
            "mcp" => copy_dir(ctx, reference, &format!("mcp/{leaf}"), ArtifactKind::Mcp),
            "passthrough" => place_passthrough(ctx, reference, "hooks"),
            _ => Ok(Vec::new()),
        }
    }

    fn emit_manifest(&self, plugin: &Plugin, ctx: &PluginCtx) -> Result<Vec<Artifact>> {
        let mut manifest = manifest_header(plugin);
        let servers = crate::kit::mcp::servers(ctx, |s| Some(mcp::run_config(s)));
        crate::kit::mcp::warn_user_config(ctx, &servers, "Copilot");
        if !servers.is_empty() {
            manifest.insert("mcpServers".into(), Value::Object(servers));
        }
        // At the plugin root, one of Copilot's four search locations (.plugin/, root,
        // .github/plugin/, .claude-plugin/).
        crate::kit::warn_mods_unsupported(ctx, "Copilot")?;
        let hooks = hooks_file(
            ctx,
            |groups| copilot_events(groups, ctx),
            &[("version", json!(1))],
        )?;
        // Copilot sets CLAUDE_PLUGIN_ROOT (and COPILOT_PLUGIN_ROOT, PLUGIN_ROOT) for a
        // plugin's hooks, and expands ${CLAUDE_PLUGIN_ROOT} in its MCP server args
        // (Copilot CLI 1.0.124; docs/harness-research.md).
        if hooks.is_some() {
            manifest.insert("hooks".into(), "./hooks/hooks.json".into());
        }
        ctx.merge_native_manifest(&mut manifest);
        let mut artifacts = vec![Artifact::new(
            "plugin.json",
            json_file(&Value::Object(manifest)),
            ArtifactKind::Manifest,
        )];
        artifacts.extend(hooks);
        Ok(artifacts)
    }

    fn emit_catalog(&self, marketplace: &ResolvedMarketplace) -> Vec<Artifact> {
        let plugins: Vec<Value> = marketplace
            .entries
            .iter()
            .map(|entry| catalog_plugin(entry, dot_relative(&entry.source)))
            .collect();
        let mut catalog = Map::new();
        catalog.insert("name".into(), marketplace.name.clone().into());
        catalog.insert(
            "owner".into(),
            author(&marketplace.owner.name, marketplace.owner.email.as_deref()),
        );
        catalog.insert("plugins".into(), Value::Array(plugins));
        // The marketplace description nests under `metadata`, not at the top level.
        if let Some(d) = marketplace.description.as_ref().filter(|d| !d.is_empty()) {
            catalog.insert("metadata".into(), json!({ "description": d }));
        }
        // Confirmed against github/copilot-plugins: `.github/plugin/` is where Copilot
        // looks for the catalog.
        vec![Artifact::new(
            ".github/plugin/marketplace.json",
            json_file(&Value::Object(catalog)),
            ArtifactKind::Catalog,
        )]
    }

    fn importer(&self) -> Option<crate::kit::import::Importer> {
        Some(import::import_copilot)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_agent_loses_only_its_model() {
        let md = b"---\nname: a\ntools: Read\nmodel: sonnet\n---\nReview.\n";
        assert_eq!(
            agent_without_model(md).map(|b| String::from_utf8(b).unwrap()),
            Some("---\nname: a\ntools: Read\n---\nReview.\n".into())
        );
    }

    #[test]
    fn an_agent_without_a_model_is_left_as_written() {
        assert_eq!(agent_without_model(b"---\nname: a\n---\nReview.\n"), None);
    }
}
