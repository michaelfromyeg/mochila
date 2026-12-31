//! `mochila apply` and `mochila unapply`: write a plugin straight into each harness's config.

use serde_json::{Map, Value, json};

use super::{ApplyArgs, exit, log, parse_harness_versions, parse_list, report_harness};
use crate::adapters;
use crate::core::apply::ApplyAction;
use crate::core::diagnostics::Result;
use crate::core::harness::HarnessCheck;
use crate::kit::config::ApplyScope;
use crate::path;

fn default_base(scope: ApplyScope) -> String {
    if scope == ApplyScope::User {
        crate::core::home()
    } else {
        path::cwd()
    }
}

/// `  op  path [key]`, with paths relative to the base (`~/x` at the user scope). A skill's
/// files are one line, unless `--verbose` asks for each.
fn print_apply_actions(actions: &[ApplyAction], base: &str, scope: ApplyScope) {
    let prefix = if scope == ApplyScope::User { "~/" } else { "" };
    let short = |a: &ApplyAction| match a.path.strip_prefix(&format!("{base}/")) {
        Some(rest) => format!("{prefix}{rest}"),
        None => a.path.clone(),
    };
    let same_skill = |a: &ApplyAction, b: &ApplyAction| {
        let dir = skill_dir(&short(a)).map(String::from);
        dir.is_some() && dir.as_deref() == skill_dir(&short(b)) && (a.op, a.note) == (b.op, b.note)
    };
    for group in actions.chunk_by(|a, b| !log::is_verbose() && same_skill(a, b)) {
        let a = &group[0];
        let mut place = short(a);
        if group.len() > 1 {
            let dir = skill_dir(&place).unwrap_or(&place);
            place = format!("{dir}  ({} files)", group.len());
        }
        let key = a
            .key
            .as_ref()
            .map_or(String::new(), |k| format!(" {}", k.join(".")));
        let note = a.note.map_or(String::new(), |n| format!("  ({n})"));
        let line = format!("  {:<6} {place}{key}{note}", a.op);
        if a.op == "keep" {
            log::warn(&line);
        } else {
            log::info(&line);
        }
    }
}

/// The skill directory a file is in: `~/.claude/skills/review/` for its `SKILL.md`.
fn skill_dir(path: &str) -> Option<&str> {
    let name = path.find("skills/")? + "skills/".len();
    let end = path[name..].find('/')? + name + 1;
    Some(&path[..end])
}

fn harness_check_json(h: &HarnessCheck) -> Value {
    json!({
        "target": h.target,
        "name": h.name,
        "range": h.range,
        "version": h.version,
        "source": h.source.as_str(),
        "satisfied": h.satisfied,
    })
}

pub(super) fn apply(args: &ApplyArgs) -> Result<()> {
    use crate::core::apply::{ApplyOptions, apply};
    let scope = args.scope;
    let base = path::resolve1(&args.into.clone().unwrap_or_else(|| default_base(scope)));
    let check = args.check;
    let dry_run = check || args.dry_run;
    let adapters = adapters::config_adapters();
    let adapter_refs: Vec<&dyn crate::kit::config::ConfigAdapter> =
        adapters.iter().map(|a| a.as_ref()).collect();
    let home = crate::core::home();
    let res = apply(&ApplyOptions {
        plugin_dir: &path::resolve1(&args.dir),
        adapters: &adapter_refs,
        targets: if args.target.is_some() {
            Some(parse_list(args.target.as_deref()).unwrap_or_default())
        } else {
            None
        },
        scope,
        base: &base,
        home: &home,
        only: if args.only.is_some() {
            Some(parse_list(args.only.as_deref()).unwrap_or_default())
        } else {
            None
        },
        dry_run,
        platform: crate::kit::config::Platform::detect(),
        harness_versions: parse_harness_versions(args.harness.as_deref()),
        detect_versions: true,
        strict: args.strict,
    })?;
    log::data(&json!({
        "id": res.id,
        "dryRun": dry_run,
        "actions": res.actions.iter().map(|a| a.to_json()).collect::<Vec<_>>(),
        "skipped": res.skipped.iter().map(|s| {
            let mut o = Map::new();
            o.insert("component".into(), s.component.clone().into());
            o.insert("kind".into(), s.kind.into());
            o.insert("target".into(), s.target.clone().into());
            if let Some(r) = &s.reason {
                o.insert("reason".into(), r.clone().into());
            }
            Value::Object(o)
        }).collect::<Vec<_>>(),
        "harnesses": res.harnesses.iter().map(harness_check_json).collect::<Vec<_>>(),
        "versionSkips": res.version_skips.iter().map(|s| json!({
            "component": s.component,
            "target": s.target,
            "path": s.path,
            "needs": s.needs,
            "have": s.have,
        })).collect::<Vec<_>>(),
    }));
    for h in &res.harnesses {
        log::debug(&format!(
            "  found  {} {}",
            h.name,
            h.version.as_deref().unwrap_or("(not installed)")
        ));
    }
    report_harness(&res.harnesses);
    print_apply_actions(&res.actions, &base, scope);
    for s in &res.skipped {
        match &s.reason {
            Some(reason) => log::warn(&format!(
                "  skip   {} for {}: {reason}",
                s.component, s.target
            )),
            None => log::debug(&format!(
                "  skip   {} ({}): no place in {}",
                s.component, s.kind, s.target
            )),
        }
    }
    for s in &res.version_skips {
        log::warn(&format!(
            "  skip   {} for {}: needs {}+, {} is installed",
            s.component, s.target, s.needs, s.have
        ));
    }
    let verb = if dry_run { "would make" } else { "made" };
    log::info(&format!(
        "{}: {verb} {} change(s)",
        res.id,
        res.actions.len()
    ));
    if check && !res.actions.is_empty() {
        let scope_flag = if scope == ApplyScope::User {
            String::new()
        } else {
            format!(" --scope {}", scope.as_str())
        };
        let commit = if scope == ApplyScope::Project {
            " and commit the result"
        } else {
            ""
        };
        log::error(&format!(
            "Out of date: run `mochila apply{scope_flag}`{commit}."
        ));
        exit(1);
    }
    Ok(())
}

pub(super) fn unapply(
    id: Option<&str>,
    dry_run: bool,
    scope: ApplyScope,
    into: Option<&str>,
) -> Result<()> {
    let base = path::resolve1(&into.map_or_else(|| default_base(scope), String::from));
    let Some(id) = id else {
        let ids = crate::core::apply::applied_sources(&base, scope)?;
        log::data(&json!({ "applied": ids }));
        for id in &ids {
            log::info(id);
        }
        return Ok(());
    };
    let actions = crate::core::apply::unapply(id, scope, &base, dry_run)?;
    log::data(
        &json!({ "id": id, "actions": actions.iter().map(|a| a.to_json()).collect::<Vec<_>>() }),
    );
    print_apply_actions(&actions, &base, scope);
    let changes = actions.iter().filter(|a| a.op != "keep").count();
    log::info(&format!("{id}: {changes} change(s)"));
    Ok(())
}
