//! `mochila import ~/.claude`: the setup someone already has in Claude Code, as a mochila
//! source `mochila apply` can put in every harness. A project's `.claude` works too.

use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Map, Value, json};

use crate::core::diagnostics::Result;
use crate::core::fsx::exists;
use crate::js;
use crate::kit::ArtifactKind;
use crate::kit::import::{
    Components, ImportOptions, ImportResult, Keys, command_group, header_list, holds_key, is_dir,
    owner, read_file, read_json, remote_type, server_base, text_holds_key,
};
use crate::path;

/// Whether `dir` is Claude Code's own config directory rather than a plugin.
pub fn is_setup(dir: &str) -> bool {
    path::basename(&path::resolve1(dir)) == ".claude"
        && is_dir(dir)
        && !exists(&path::join2(dir, ".claude-plugin"))
}

pub fn import_setup(dir: &str, opts: &ImportOptions) -> Result<ImportResult> {
    let dir = path::resolve1(dir);
    let parent = path::dirname(&dir);
    let namespace = opts.namespace();
    let mut parts = Components::default();
    let mut keys = Keys::default();

    // ~/.claude is the user's; any other `.claude` is a project's, whose CLAUDE.md and MCP
    // servers may sit beside it.
    let user = parent == crate::core::home() || exists(&path::join2(&parent, ".claude.json"));
    let beside = if user { ".claude.json" } else { ".mcp.json" };

    add_instructions(&dir, (!user).then_some(parent.as_str()), &mut parts)?;
    parts.add_skills(&dir)?;
    for (sub, key, kind) in [
        ("agents", "agent", ArtifactKind::Agent),
        ("commands", "command", ArtifactKind::Command),
    ] {
        parts.add_files(&dir, sub, ".md", key, kind)?;
    }
    let settings = read_json(&path::join2(&dir, "settings.json")).unwrap_or(Value::Null);
    add_hooks(&settings, &mut parts);
    for (name, cfg) in servers(&path::join2(&parent, beside)) {
        add_server(namespace, &name, &cfg, &mut keys, &mut parts);
    }
    warn_left_out(&dir, &settings, &mut parts);
    Ok(parts.into_setup("my-setup", owner(None, "me", namespace), keys.needed))
}

/// CLAUDE.md as the instructions every harness gets. Claude Code reads a project's from its
/// root and from `.claude`, so both go in.
fn add_instructions(dir: &str, project: Option<&str>, parts: &mut Components) -> Result<()> {
    static IMPORT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?m)(?:^|\s)@([~./\w-]+\.md)\b").unwrap());
    let mut texts = Vec::new();
    for dir in project.into_iter().chain([dir]) {
        let file = path::join2(dir, "CLAUDE.md");
        if exists(&file) {
            let text = String::from_utf8_lossy(&read_file(&file)?).into_owned();
            if !text.trim().is_empty() {
                texts.push(text);
            }
        }
    }
    if texts.is_empty() {
        return Ok(());
    }
    let text = texts.join("\n");
    for caps in IMPORT.captures_iter(&text) {
        parts.warn(format!(
            "CLAUDE.md imports @{}, which other harnesses don't follow; paste its text into AGENTS.md",
            &caps[1]
        ));
    }
    parts.add_file(
        "instructions",
        "AGENTS.md".into(),
        text.into_bytes(),
        ArtifactKind::Manifest,
    );
    Ok(())
}

/// `settings.json`'s hooks. The scripts they run stay where they are, which their commands
/// already name. A group with other kinds of hook in it is left out whole: applying part of
/// it back to Claude Code would run its commands twice.
fn add_hooks(settings: &Value, parts: &mut Components) {
    let mut events = Map::new();
    for (event, groups) in js::prop(Some(settings), "hooks")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        for group in groups.as_array().into_iter().flatten() {
            if command_holds_key(group) {
                parts.warn(format!(
                    "a {event} hook's command may hold a key; not imported"
                ));
                continue;
            }
            let mut dropped = Components::default();
            if command_group(group, event, &mut dropped).as_ref() == Some(group) {
                let list = events.entry(event.clone()).or_insert_with(|| json!([]));
                list.as_array_mut().expect("an array").push(group.clone());
            } else {
                parts.warn(format!(
                    "a {event} hook has more than shell commands in it; not imported"
                ));
            }
        }
    }
    if !events.is_empty() {
        let file = crate::kit::json_file(&json!({ "hooks": events }));
        parts.add_file("hook", "hooks/hooks.json".into(), file, ArtifactKind::Hook);
    }
}

/// Whether a hook group runs a command with a key written in it.
fn command_holds_key(group: &Value) -> bool {
    js::prop(Some(group), "hooks")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|h| js::prop(Some(h), "command")?.as_str())
        .any(text_holds_key)
}

/// The `mcpServers` of a config file.
fn servers(file: &str) -> Vec<(String, Value)> {
    read_json(file)
        .and_then(|config| js::prop(Some(&config), "mcpServers")?.as_object().cloned())
        .into_iter()
        .flatten()
        .collect()
}

/// A server with its keys as references. Its command is kept as written, unlike a
/// plugin's: a setup's `npx` arguments matter, and it isn't published to a registry.
fn add_server(namespace: &str, name: &str, cfg: &Value, keys: &mut Keys, parts: &mut Components) {
    let leaf: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || "-_.".contains(c) {
                c
            } else {
                '-'
            }
        })
        .collect();
    let text = |key: &str| {
        js::prop(Some(cfg), key)
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
    };
    let named = |key: &str| {
        js::prop(Some(cfg), key)
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default()
    };
    let mut server = server_base(namespace, &leaf);
    let known: &[&str] = if let Some(url) = text("url") {
        let mut remote = Map::new();
        remote.insert("type".into(), remote_type(cfg).into());
        remote.insert("url".into(), keys.url(&leaf, url).into());
        let mut headers = named("headers");
        for (header, value) in &mut headers {
            if let Value::String(s) = value {
                *s = keys.header(&leaf, header, s);
            }
        }
        if !headers.is_empty() {
            let list = header_list(Some(&Value::Object(headers)));
            remote.insert("headers".into(), list.into());
        }
        server.insert("remotes".into(), json!([remote]));
        &["type", "url", "headers"]
    } else if let Some(command) = text("command") {
        server.insert("command".into(), command.into());
        if let Some(args) = js::prop(Some(cfg), "args").and_then(Value::as_array) {
            server.insert("args".into(), keys.args(&leaf, args).into());
        }
        let mut env = named("env");
        for (var, value) in &mut env {
            if let Value::String(s) = value {
                *s = keys.env(&leaf, var, s);
            }
        }
        if !env.is_empty() {
            server.insert("env".into(), Value::Object(env));
        }
        &["type", "command", "args", "env"]
    } else {
        parts.warn(format!(
            "MCP server {name} has no command or URL; not imported"
        ));
        return;
    };
    if leaf != name {
        parts.warn(format!("MCP server \"{name}\" is called {leaf} here"));
    }
    parts.add_mcp_server(&leaf, &Value::Object(server));
    let mut own = Map::new();
    for (key, value) in cfg.as_object().into_iter().flatten() {
        if known.contains(&key.as_str()) {
            continue;
        }
        if holds_key(key, value) {
            parts.warn(format!(
                "MCP server {name}'s {key} may hold a key; not imported"
            ));
        } else {
            own.insert(key.clone(), value.clone());
        }
    }
    parts.native_of_last("claude", own);
}

/// What stays in Claude Code only.
fn warn_left_out(dir: &str, settings: &Value, parts: &mut Components) {
    let plugins = js::prop(Some(settings), "enabledPlugins")
        .and_then(Value::as_object)
        .map_or(0, |p| p.values().filter(|on| js::truthy(Some(on))).count());
    if plugins > 0 {
        parts.warn(format!(
            "{plugins} Claude Code plugin(s) are enabled; they stay in Claude Code"
        ));
    }
    if js::prop(Some(settings), "permissions").is_some() {
        parts.warn(
            "permissions aren't imported; to share them, add a settings component (docs/authoring.md)",
        );
    }
    for (sub, what) in [("rules", "rules"), ("output-styles", "output styles")] {
        if is_dir(&path::join2(dir, sub)) {
            parts.warn(format!(
                "{what} ({sub}/) have no mochila equivalent; not imported"
            ));
        }
    }
}
