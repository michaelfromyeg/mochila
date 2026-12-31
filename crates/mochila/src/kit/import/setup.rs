//! `mochila import ~/.codex`: a harness's own config, the user's or a project's, as a mochila
//! source `mochila apply` can put in every harness. Each config adapter says where its
//! config is and how to read it (`SetupSource`); this holds what they share: finding it,
//! taking the keys out, and keeping what only that harness understands as `native`.

use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Map, Value, json};

use super::{
    Components, ImportOptions, ImportedSetup, Keys, command_group, files_with_ext, header_list,
    holds_key, is_dir, owner, read_file, remote_type, server_base, text_holds_key,
};
use crate::core::diagnostics::Result;
use crate::core::fsx::exists;
use crate::js;
use crate::kit::{ArtifactKind, frontmatter};
use crate::path;

/// Where a harness keeps its own config, and how to read it.
pub struct SetupSource {
    /// The user's config dir under the home directory, and other names for it.
    pub user: &'static [&'static str],
    /// A project's, under its root; None when the harness has none.
    pub project: Option<&'static str>,
    /// A file in a home directory, for a harness whose two dirs share a name: it tells a
    /// copy of a home from a project.
    pub home_file: Option<&'static str>,
    pub read: fn(&SetupDir, &mut Setup) -> Result<()>,
}

/// A config dir to import.
#[derive(Debug, PartialEq)]
pub struct SetupDir {
    /// The home directory or project root it belongs to.
    pub root: String,
    pub dir: String,
    pub user: bool,
}

impl SetupDir {
    /// `rel` in the home directory or project root.
    pub fn beside(&self, rel: &str) -> String {
        path::join2(&self.root, rel)
    }

    /// `rel` in the config dir.
    pub fn within(&self, rel: &str) -> String {
        path::join2(&self.dir, rel)
    }
}

impl SetupSource {
    /// The setup `dir` names: a config dir, or the home directory for the user's. None when
    /// it is anything else, such as a plugin.
    pub fn open(&self, dir: &str) -> Option<SetupDir> {
        let dir = path::resolve1(dir);
        let home = path::resolve1(&crate::core::home());
        if dir == home {
            return Some(self.user_at(&home));
        }
        if exists(&path::join2(&dir, ".claude-plugin")) {
            return None;
        }
        let root_of = |sub: &str| dir.strip_suffix(&format!("/{sub}")).map(String::from);
        for sub in self.user {
            let Some(root) = root_of(sub) else { continue };
            let copied_home = || {
                let file = self.home_file.map(|f| path::join2(&root, f));
                file.is_some_and(|f| exists(&f))
            };
            if root == home || self.project != Some(sub) || copied_home() {
                return Some(self.user_at(&root));
            }
        }
        let root = root_of(self.project?)?;
        Some(SetupDir {
            root,
            dir,
            user: false,
        })
    }

    fn user_at(&self, root: &str) -> SetupDir {
        let mut dirs = self.user.iter().map(|sub| path::join2(root, sub));
        let dir = dirs
            .find(|d| is_dir(d))
            .unwrap_or_else(|| path::join2(root, self.user[0]));
        SetupDir {
            root: root.to_string(),
            dir,
            user: true,
        }
    }

    /// Read `at` into a mochila source; None when there's nothing in it to import.
    pub fn import(
        &self,
        at: &SetupDir,
        target: &'static str,
        name: &'static str,
        opts: &ImportOptions,
    ) -> Result<Option<ImportedSetup>> {
        let mut setup = Setup {
            target,
            name,
            namespace: opts.namespace().to_string(),
            parts: Components::default(),
            keys: Keys::default(),
        };
        (self.read)(at, &mut setup)?;
        if setup.parts.is_empty() {
            return Ok(None);
        }
        let owner = owner(None, "me", &setup.namespace);
        let keys = setup.keys.needed;
        Ok(Some(setup.parts.into_setup("my-setup", owner, keys)))
    }
}

/// A setup as its reader gathers it.
pub struct Setup {
    target: &'static str,
    name: &'static str,
    namespace: String,
    parts: Components,
    keys: Keys,
}

/// Frontmatter that says what a sub-agent may use, in the harness's own terms.
const LIMITS: [&str; 6] = [
    "tools",
    "disallowedTools",
    "permission",
    "permissions",
    "readonly",
    "sandbox_mode",
];

impl Setup {
    /// Note something the import couldn't carry over.
    pub fn warn(&mut self, message: impl Into<String>) {
        self.parts.warn(message);
    }

    /// For what the shared readers in this module don't cover.
    pub fn parts(&mut self) -> &mut Components {
        &mut self.parts
    }

    /// The files' text as the instructions every harness gets, with `more` after it. Files
    /// that don't exist are skipped.
    pub fn instructions(&mut self, files: &[String], more: Vec<String>) -> Result<()> {
        let mut texts = Vec::new();
        for file in files.iter().filter(|f| exists(f)) {
            let text = String::from_utf8_lossy(&read_file(file)?).into_owned();
            texts.push(self.inline_imports(file, &text)?);
        }
        texts.extend(more);
        texts.retain(|t| !t.trim().is_empty());
        if !texts.is_empty() {
            self.parts.add_file(
                "instructions",
                "AGENTS.md".into(),
                texts.join("\n").into_bytes(),
                ArtifactKind::Manifest,
            );
        }
        Ok(())
    }

    /// An `@file.md` import on a line of its own is replaced by the file, when it is in the
    /// same directory or under it. Others are only reported: they may be private.
    fn inline_imports(&mut self, file: &str, text: &str) -> Result<String> {
        static LINE: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"(?m)^@(?:\./)?([\w][./\w-]*\.md)[ \t]*$").unwrap());
        static IMPORT: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"(?m)(?:^|\s)@([~./\w-]+\.md)\b").unwrap());
        let mut out = String::new();
        let mut end = 0;
        for caps in LINE.captures_iter(text) {
            let target = path::join2(&path::dirname(file), &caps[1]);
            if caps[1].contains("..") || !exists(&target) {
                continue;
            }
            let whole = caps.get(0).expect("the match");
            out.push_str(&text[end..whole.start()]);
            out.push_str(String::from_utf8_lossy(&read_file(&target)?).trim_end());
            end = whole.end();
        }
        out.push_str(&text[end..]);
        for caps in IMPORT.captures_iter(&out) {
            self.parts.warn(format!(
                "{} imports @{}, which other harnesses don't follow; paste its text into AGENTS.md",
                path::basename(file),
                &caps[1]
            ));
        }
        Ok(out)
    }

    /// The skills in `<dir>/skills`. The first of two with a name is kept.
    pub fn skills(&mut self, dir: &str) -> Result<()> {
        self.parts.add_skills(dir)
    }

    /// The Markdown sub-agents in `dir`.
    pub fn agents(&mut self, dir: &str) -> Result<()> {
        for file in files_with_ext(dir, ".md")? {
            let leaf = file.trim_end_matches(".md").trim_end_matches(".agent");
            let text = String::from_utf8_lossy(&read_file(&path::join2(dir, &file))?).into_owned();
            let md = frontmatter::parse_lenient(&text);
            self.agent(
                leaf,
                md.data.as_object().cloned().unwrap_or_default(),
                &md.body,
            );
        }
        Ok(())
    }

    /// A sub-agent. Its name and description are portable; the other fields are the
    /// harness's own (a model's name, its tools' names), so they stay `native` to it.
    pub fn agent(&mut self, leaf: &str, mut fields: Map<String, Value>, body: &str) {
        let rel = format!("agents/{leaf}.md");
        if self.parts.has("agent", &rel) {
            return;
        }
        let mut portable = Map::new();
        let name = fields.shift_remove("name").filter(Value::is_string);
        portable.insert("name".into(), name.unwrap_or_else(|| leaf.into()));
        if let Some(description) = fields.shift_remove("description") {
            portable.insert("description".into(), description);
        }
        fields.retain(|key, value| !(value.is_null() || key == "mode" && value == "subagent"));
        let limits: Vec<&str> = LIMITS
            .into_iter()
            .filter(|key| fields.contains_key(*key))
            .collect();
        if !limits.is_empty() {
            self.parts.warn(format!(
                "agent {leaf}: {} is in {}'s own terms, so only {} gets it; elsewhere the agent isn't limited",
                limits.join(", "),
                self.name,
                self.name
            ));
        }
        let md = frontmatter::render(&Value::Object(portable), body);
        self.parts
            .add_file("agent", rel, md.into_bytes(), ArtifactKind::Agent);
        self.parts.native_of_last(self.target, fields);
    }

    /// The Markdown commands in `dir`.
    pub fn commands(&mut self, dir: &str) -> Result<()> {
        for file in files_with_ext(dir, ".md")? {
            let text = String::from_utf8_lossy(&read_file(&path::join2(dir, &file))?).into_owned();
            self.command(file.trim_end_matches(".md"), text);
        }
        Ok(())
    }

    /// A command, without the model it names: another harness would refuse it.
    pub fn command(&mut self, leaf: &str, mut text: String) {
        let rel = format!("commands/{leaf}.md");
        if self.parts.has("command", &rel) {
            return;
        }
        let md = frontmatter::parse_lenient(&text);
        if let Value::Object(mut data) = md.data
            && data.shift_remove("model").is_some()
        {
            self.parts.warn(format!(
                "command {leaf}: its model is {}'s own name for one; left out",
                self.name
            ));
            text = if data.is_empty() {
                md.body
            } else {
                frontmatter::render(&Value::Object(data), &md.body)
            };
        }
        self.parts
            .add_file("command", rel, text.into_bytes(), ArtifactKind::Command);
    }

    /// Hooks, as `(event, group)` in the canonical format. The scripts they run stay where
    /// they are, which their commands already name. A group with other kinds of hook in it
    /// is left out whole: applying part of it back would run its commands twice.
    pub fn hooks(&mut self, groups: impl IntoIterator<Item = (String, Value)>) {
        let mut events = Map::new();
        for (event, group) in groups {
            if command_holds_key(&group) {
                self.parts.warn(format!(
                    "a {event} hook's command may hold a key; not imported"
                ));
                continue;
            }
            let mut dropped = Components::default();
            if command_group(&group, &event, &mut dropped).as_ref() == Some(&group) {
                let list = events.entry(event).or_insert_with(|| json!([]));
                list.as_array_mut().expect("an array").push(group);
            } else {
                self.parts.warn(format!(
                    "a {event} hook has more than shell commands in it; not imported"
                ));
            }
        }
        if !events.is_empty() {
            let file = crate::kit::json_file(&json!({ "hooks": events }));
            self.parts
                .add_file("hook", "hooks/hooks.json".into(), file, ArtifactKind::Hook);
        }
    }

    /// An MCP server in Claude Code's shape (`url` and `headers`, or `command`, `args` and
    /// `env`), with `${NAME}` for a variable. Its keys become references and its other
    /// fields stay `native`. Its command is kept as written, unlike a plugin's: a setup's
    /// `npx` arguments matter, and it isn't published to a registry.
    pub fn server(&mut self, name: &str, mut cfg: Map<String, Value>) {
        let off = cfg.shift_remove("enabled") == Some(false.into());
        if cfg.shift_remove("disabled") == Some(true.into()) || off {
            self.parts
                .warn(format!("MCP server {name} is turned off; not imported"));
            return;
        }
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
            cfg.get(key)
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
        };
        let named = |key: &str| {
            cfg.get(key)
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default()
        };
        let keys = &mut self.keys;
        let mut server = server_base(&self.namespace, &leaf);
        let known: &[&str] = if let Some(url) = text("url") {
            let mut remote = Map::new();
            remote.insert(
                "type".into(),
                remote_type(&Value::Object(cfg.clone())).into(),
            );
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
            if let Some(args) = cfg.get("args").and_then(Value::as_array) {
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
            self.parts.warn(format!(
                "MCP server {name} has no command or URL; not imported"
            ));
            return;
        };
        if leaf != name {
            self.parts
                .warn(format!("MCP server \"{name}\" is called {leaf} here"));
        }
        self.parts.add_mcp_server(&leaf, &Value::Object(server));
        let mut own = Map::new();
        for (key, value) in &cfg {
            if known.contains(&key.as_str()) {
                continue;
            }
            if holds_key(key, value) {
                self.parts.warn(format!(
                    "MCP server {name}'s {key} may hold a key; not imported"
                ));
            } else {
                own.insert(key.clone(), value.clone());
            }
        }
        self.parts.native_of_last(self.target, own);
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

/// A config file's `(event, group)` pairs, from an object of events holding group lists.
pub fn hook_groups(events: Option<&Value>) -> Vec<(String, Value)> {
    let events = events.and_then(Value::as_object);
    events
        .into_iter()
        .flatten()
        .flat_map(|(event, groups)| {
            let groups = groups.as_array().into_iter().flatten();
            groups.map(|g| (event.clone(), g.clone()))
        })
        .collect()
}

/// The objects in a config's `key`, by name.
pub fn named_objects(config: Option<&Value>, key: &str) -> Vec<(String, Map<String, Value>)> {
    let entries = js::prop(config, key).and_then(Value::as_object);
    entries
        .into_iter()
        .flatten()
        .filter_map(|(name, v)| Some((name.clone(), v.as_object()?.clone())))
        .collect()
}

/// Rewrite every string in `value`, for a harness with its own way to write `${NAME}`.
pub fn rewrite_strings(value: &mut Value, rewrite: &dyn Fn(&str) -> String) {
    match value {
        Value::String(s) => *s = rewrite(s),
        Value::Array(items) => items.iter_mut().for_each(|v| rewrite_strings(v, rewrite)),
        Value::Object(map) => map.values_mut().for_each(|v| rewrite_strings(v, rewrite)),
        _ => {}
    }
}

/// A JSON config file that may have comments and trailing commas, as several harnesses'
/// do; None when it doesn't exist or is empty.
pub fn read_config(file: &str) -> Result<Option<Value>> {
    if !exists(file) {
        return Ok(None);
    }
    let text = without_comments(&String::from_utf8_lossy(&read_file(file)?));
    if text.trim().is_empty() {
        return Ok(None);
    }
    let value = crate::json::parse(&text)
        .map_err(|e| crate::core::diagnostics::Error::msg(format!("{file}: invalid JSON: {e}")))?;
    Ok(Some(js::with_js_key_order(value)))
}

fn without_comments(text: &str) -> String {
    static TOKEN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?s)"(?:\\.|[^"\\])*"|//[^\n]*|/\*.*?\*/"#).expect("a valid pattern")
    });
    static TRAILING: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?s)"(?:\\.|[^"\\])*"|,\s*([}\]])"#).expect("a valid pattern")
    });
    let bare = TOKEN.replace_all(text, |c: &regex::Captures| {
        if c[0].starts_with('"') {
            c[0].to_string()
        } else {
            String::new()
        }
    });
    let out = TRAILING.replace_all(&bare, |c: &regex::Captures| {
        c.get(1).map_or(&c[0], |end| end.as_str()).to_string()
    });
    out.into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE: SetupSource = SetupSource {
        user: &[".pi/agent", ".pi"],
        project: Some(".pi"),
        home_file: None,
        read: |_, _| Ok(()),
    };

    #[test]
    fn a_projects_config_dir_is_the_projects() {
        assert_eq!(
            SOURCE.open("/repo/.pi"),
            Some(SetupDir {
                root: "/repo".into(),
                dir: "/repo/.pi".into(),
                user: false
            })
        );
    }

    #[test]
    fn a_dir_only_users_have_is_a_users_wherever_it_is() {
        assert_eq!(
            SOURCE.open("/backup/.pi/agent"),
            Some(SetupDir {
                root: "/backup".into(),
                dir: "/backup/.pi/agent".into(),
                user: true
            })
        );
    }

    #[test]
    fn another_directory_is_no_setup() {
        assert_eq!(SOURCE.open("/repo/plugin"), None);
    }

    #[test]
    fn comments_and_trailing_commas_go_and_strings_stay() {
        let text = "{ // note\n \"url\": \"https://x.test/a,]\", /* b */ \"list\": [1, 2,],\n}";
        assert_eq!(
            crate::json::parse(&without_comments(text)).unwrap(),
            json!({ "url": "https://x.test/a,]", "list": [1, 2] })
        );
    }
}
