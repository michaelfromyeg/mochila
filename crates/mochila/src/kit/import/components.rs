//! The `Components` builder: a plugin's components and files as an importer gathers them.

use std::fs;

use serde_json::{Map, Value, json};

use super::hooks::{plugin_paths_in, ship_plugin_path};
use super::{
    ImportResult, ImportedSetup, NeededKey, copy_tree, dir_name, files_with_ext, read_file,
    read_json, subdirs_with,
};
use crate::core::diagnostics::Result;
use crate::kit::{Artifact, ArtifactKind};
use crate::path;

/// A plugin's components and files, gathered in the order they are found.
#[derive(Debug, Default)]
pub struct Components {
    components: Vec<Value>,
    files: Vec<Artifact>,
    warnings: Vec<String>,
    /// A harness's own manifest fields to pass through, by target.
    native: Map<String, Value>,
}

impl Components {
    /// Note something the import couldn't carry over.
    pub fn warn(&mut self, message: impl Into<String>) {
        self.warnings.push(message.into());
    }

    /// Each `skills/<name>` directory holding a `SKILL.md`, with every file in it.
    pub fn add_skills(&mut self, dir: &str) -> Result<()> {
        self.add_skills_at(dir, "skills")
    }

    /// The skills at `rel` under `dir`: `rel` itself when it holds a `SKILL.md`,
    /// otherwise each subdirectory of it that does. A skill already added is skipped.
    pub fn add_skills_at(&mut self, dir: &str, rel: &str) -> Result<()> {
        let abs = path::join2(dir, rel);
        let rels: Vec<String> = if fs::metadata(path::join2(&abs, "SKILL.md")).is_ok() {
            vec![rel.to_string()]
        } else {
            subdirs_with(&abs, "SKILL.md")?
                .into_iter()
                .map(|sk| path::join2(rel, &sk))
                .collect()
        };
        for src in rels {
            let name = match path::basename(&src).as_str() {
                "." | "" => dir_name(dir),
                base => base.to_string(),
            };
            // A plugin whose root is itself a skill (`skills: ["./"]`) gets it under
            // skills/, beside the plugin's own files rather than holding them.
            let rel = if src == "." {
                format!("skills/{name}")
            } else {
                src.clone()
            };
            if self.has("skill", &rel) {
                continue;
            }
            self.components.push(json!({ "skill": rel }));
            let mut files = copy_tree(&path::join2(dir, &src), &rel, ArtifactKind::Skill)?;
            if src == "." {
                files.retain(|f| {
                    let within = &f.rel_path[rel.len() + 1..];
                    ![
                        ".claude-plugin/",
                        ".codex-plugin/",
                        ".cursor-plugin/",
                        "skills/",
                    ]
                    .iter()
                    .any(|d| within.starts_with(d))
                });
            }
            let skill_md = path::join2(&rel, "SKILL.md");
            for f in files.iter_mut().filter(|f| f.rel_path == skill_md) {
                if let Some(named) = with_name(&f.contents, &name) {
                    f.contents = named;
                    self.warnings.push(format!(
                        "{skill_md} has no name; named it \"{name}\" after its directory, as Claude Code does"
                    ));
                }
            }
            self.files.extend(files);
        }
        Ok(())
    }

    /// Pass a manifest field through for `target` (mochila.yaml's `native`).
    pub fn add_native(&mut self, target: &str, key: &str, value: Value) {
        let fields = self.native.entry(target).or_insert_with(|| json!({}));
        if let Some(fields) = fields.as_object_mut() {
            fields.insert(key.into(), value);
        }
    }

    /// Whether nothing has been gathered.
    pub fn is_empty(&self) -> bool {
        self.components.is_empty()
    }

    /// Whether a `key` component already points at `rel`.
    pub fn has(&self, key: &str, rel: &str) -> bool {
        self.components
            .iter()
            .any(|c| c.get(key).and_then(Value::as_str) == Some(rel))
    }

    /// Whether a file has been gathered at `rel`, or under it when it is a directory.
    pub fn has_file_at(&self, rel: &str) -> bool {
        let prefix = format!("{rel}/");
        self.files
            .iter()
            .any(|f| f.rel_path == rel || f.rel_path.starts_with(&prefix))
    }

    /// A directory's every file as one `key` component at `rel`.
    pub fn add_source_dir(
        &mut self,
        key: &str,
        dir: &str,
        rel: &str,
        kind: ArtifactKind,
    ) -> Result<()> {
        self.components.push(json!({ key: rel }));
        let files = copy_tree(&path::join2(dir, rel), rel, kind)?;
        self.files.extend(files);
        Ok(())
    }

    /// Each `<sub>/<file><ext>` as a single-file component under `key` (`agent`,
    /// `command`).
    pub fn add_files(
        &mut self,
        dir: &str,
        sub: &str,
        ext: &str,
        key: &str,
        kind: ArtifactKind,
    ) -> Result<()> {
        let sub_dir = path::join2(dir, sub);
        for f in files_with_ext(&sub_dir, ext)? {
            let rel = path::join2(sub, &f);
            if !self.has(key, &rel) {
                self.add_source_file(key, rel, &path::join2(&sub_dir, &f), kind)?;
            }
        }
        Ok(())
    }

    /// One single-file component under `key`, copied from `src` with its executable bit.
    pub fn add_source_file(
        &mut self,
        key: &str,
        rel: String,
        src: &str,
        kind: ArtifactKind,
    ) -> Result<()> {
        self.components.push(json!({ key: rel }));
        self.files.push(Artifact {
            executable: crate::core::fsx::is_executable(src),
            ..Artifact::new(rel, read_file(src)?, kind)
        });
        Ok(())
    }

    /// One single-file component under `key`, written at `rel`.
    pub fn add_file(&mut self, key: &str, rel: String, contents: Vec<u8>, kind: ArtifactKind) {
        self.components.push(json!({ key: rel }));
        self.files.push(Artifact::new(rel, contents, kind));
    }

    /// An `mcp/<leaf>` component and its files.
    pub fn add_mcp(&mut self, leaf: &str, files: Vec<Artifact>) {
        self.components
            .push(json!({ "mcp": format!("mcp/{leaf}") }));
        self.files.extend(files);
    }

    /// Each `mcp/<leaf>` of a plugin mochila built, whose `server.json` is the original, with
    /// the plugin files its server runs.
    pub fn add_verbatim_mcp(&mut self, dir: &str) -> Result<()> {
        let mcp_dir = path::join2(dir, "mcp");
        for leaf in subdirs_with(&mcp_dir, "server.json")? {
            let src = path::join2(&mcp_dir, &leaf);
            let files = copy_tree(&src, &format!("mcp/{leaf}"), ArtifactKind::Mcp)?;
            self.add_mcp(&leaf, files);
            if let Some(server) = read_json(&path::join2(&src, "server.json")) {
                self.ship_server_files(dir, &leaf, &server)?;
            }
        }
        Ok(())
    }

    /// Ship the plugin files a local server reaches through `${CLAUDE_PLUGIN_ROOT}`. Those
    /// in `mcp/<leaf>` join that component; others become `file` components.
    pub fn ship_server_files(&mut self, dir: &str, leaf: &str, server: &Value) -> Result<()> {
        let texts = |v: Option<&Value>| -> Vec<String> {
            let strings: Vec<&Value> = match v {
                Some(Value::Array(items)) => items.iter().collect(),
                Some(Value::Object(map)) => map.values().collect(),
                Some(one) => vec![one],
                None => Vec::new(),
            };
            strings
                .into_iter()
                .filter_map(|s| s.as_str().map(String::from))
                .collect()
        };
        let mut run = texts(server.get("command"));
        run.extend(texts(server.get("args")));
        if run.iter().any(|t| {
            let t = t.trim_end_matches('/');
            t.ends_with("${CLAUDE_PLUGIN_ROOT}") || t.ends_with("$CLAUDE_PLUGIN_ROOT")
        }) {
            self.warn(format!(
                "MCP server {leaf} runs from the plugin's root directory; copy the files it needs there yourself"
            ));
        }
        let own = format!("mcp/{leaf}");
        // The server may create what its environment names (a data directory), so only a
        // missing file it runs is worth a warning.
        for (text, runs) in run
            .iter()
            .map(|t| (t.clone(), true))
            .chain(texts(server.get("env")).into_iter().map(|t| (t, false)))
        {
            for rel in plugin_paths_in(&text) {
                let own_dir = path::join2(dir, &own);
                if rel.starts_with(&format!("{own}/"))
                    && !self.has_file_at(&rel)
                    && crate::core::fsx::exists(&own_dir)
                {
                    for f in copy_tree(&own_dir, &own, ArtifactKind::Mcp)? {
                        if !self.has_file_at(&f.rel_path) {
                            self.files.push(f);
                        }
                    }
                }
                if !ship_plugin_path(dir, &rel, "file", self)? && runs {
                    self.warn(format!(
                        "MCP server {leaf} runs ${{CLAUDE_PLUGIN_ROOT}}/{rel}, which isn't in the plugin"
                    ));
                }
            }
        }
        Ok(())
    }

    /// The imported setup: `into_plugin`'s, with the keys it needs.
    pub fn into_setup(self, name: &str, owner: Value, keys: Vec<NeededKey>) -> ImportedSetup {
        let (plugin, files, warnings) = self.into_parts(name, "0.1.0".into(), owner, None);
        ImportedSetup {
            plugin,
            files,
            warnings,
            keys,
        }
    }

    /// Settings of the last component that only `target` has (mochila.yaml's `native`).
    pub fn native_of_last(&mut self, target: &str, fields: Map<String, Value>) {
        if let Some(last) = self.components.last_mut().filter(|_| !fields.is_empty()) {
            last["native"] = json!({ target: fields });
        }
    }

    /// An `mcp/<leaf>` component made of one reconstructed `server.json`.
    pub fn add_mcp_server(&mut self, leaf: &str, server: &Value) {
        let file = Artifact::new(
            format!("mcp/{leaf}/server.json"),
            crate::kit::json_file(server),
            ArtifactKind::Mcp,
        );
        self.add_mcp(leaf, vec![file]);
    }

    /// The imported plugin: `name, version, owner, description?, components`.
    pub fn into_plugin(
        self,
        name: &str,
        version: String,
        owner: Value,
        description: Option<String>,
    ) -> ImportResult {
        let (plugin, files, warnings) = self.into_parts(name, version, owner, description);
        ImportResult::Plugin {
            plugin,
            files,
            warnings,
        }
    }

    fn into_parts(
        self,
        name: &str,
        version: String,
        owner: Value,
        description: Option<String>,
    ) -> (Value, Vec<Artifact>, Vec<String>) {
        let mut plugin = Map::new();
        // Some formats allow a period in a name; mochila.yaml doesn't.
        plugin.insert("name".into(), name.replace('.', "-").into());
        plugin.insert("version".into(), version.into());
        plugin.insert("owner".into(), owner);
        if let Some(d) = description {
            plugin.insert("description".into(), d.into());
        }
        plugin.insert("components".into(), self.components.into());
        if !self.native.is_empty() {
            plugin.insert("native".into(), Value::Object(self.native));
        }
        (Value::Object(plugin), self.files, self.warnings)
    }
}

/// A SKILL.md or agent whose frontmatter has no `name`, with `name` added as its first
/// field; `None` when it has one (or has no frontmatter to add it to). The Agent Skills
/// format other harnesses read requires the name; Claude Code falls back to the
/// directory's, and OpenCode always uses the file's.
pub fn with_name(contents: &[u8], name: &str) -> Option<Vec<u8>> {
    let text = String::from_utf8_lossy(contents);
    let rest = text
        .strip_prefix("---\n")
        .or_else(|| text.strip_prefix("---\r\n"))?;
    let fm = crate::kit::frontmatter::parse(&text).ok()?;
    if fm.get("name").is_some() {
        return None;
    }
    Some(
        format!(
            "---\nname: {}\n{rest}",
            crate::yaml::stringify(&Value::String(name.into())).trim_end()
        )
        .into_bytes(),
    )
}
