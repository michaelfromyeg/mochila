//! The `mochila` command line: the clap definitions and dispatch live here, each command
//! family's handler in its own module.

mod apply;
mod build;
mod eval;
mod fmt;
mod import;
mod index;
mod install;
mod log;
mod marketplace;
mod mcp;
mod report;
mod scaffold;
mod sign;
mod validate;

use std::collections::HashMap;

use clap::builder::PossibleValue;
use clap::{Args, CommandFactory, Parser, Subcommand, ValueEnum, ValueHint};

use crate::core::diagnostics::{Error, Result};
use crate::core::harness::HarnessCheck;
use crate::core::version::MOCHILA_VERSION;
use crate::kit::Scope;
use crate::kit::config::ApplyScope;

#[derive(Parser)]
#[command(
    name = "mochila",
    about = "Set up your coding agents once, and every one of them gets it.",
    disable_version_flag = true
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
    #[command(flatten)]
    output: OutputFlags,
}

/// Read by the output funnel straight from the command line; declared so clap accepts
/// them anywhere.
#[derive(Args)]
struct OutputFlags {
    /// Machine-readable output
    #[arg(long, global = true, hide = true)]
    json: bool,
    /// Errors only
    #[arg(short, long, global = true, hide = true)]
    quiet: bool,
    /// Include debug lines
    #[arg(short, long, global = true, hide = true)]
    verbose: bool,
}

#[derive(Subcommand)]
enum Command {
    /// Scaffold a new plugin (mochila.yaml + a sample skill)
    Init {
        /// Target directory
        #[arg(default_value = ".", value_hint = ValueHint::DirPath)]
        dir: String,
        /// Plugin name (kebab-case)
        #[arg(long)]
        name: Option<String>,
        /// Reverse-DNS namespace, e.g. com.acme
        #[arg(long)]
        namespace: Option<String>,
    },
    /// Statically validate a plugin (the valid badge)
    Validate {
        /// Plugin directory
        #[arg(default_value = ".", value_hint = ValueHint::DirPath)]
        dir: String,
    },
    /// Put each hard-wrapped paragraph of a plugin's Markdown on one line, and indent its JSON
    Fmt {
        /// Plugin directories, or Markdown files
        #[arg(default_value = ".", value_hint = ValueHint::AnyPath)]
        paths: Vec<String>,
        /// Write nothing; exit 1 if a file would change
        #[arg(long)]
        check: bool,
    },
    /// Compile a plugin (or a marketplace of plugins) to harness manifests
    Build(BuildArgs),
    /// Install a plugin (or a whole marketplace) into each harness: through its own plugin CLI where it has one, otherwise by placing the files it loads
    Install {
        /// Local dir, or a remote ref (github:/npm:/owner/repo, optional //subdir)
        #[arg(default_value = ".", value_hint = ValueHint::DirPath)]
        dir: String,
        /// For your user account, or for one project
        #[arg(long, default_value = "project")]
        scope: Scope,
        /// Comma-separated targets (default: all registered)
        #[arg(long)]
        target: Option<String>,
        /// Comma-separated component names to install piecemeal (e.g. one skill)
        #[arg(long)]
        only: Option<String>,
        /// Install to requested targets even if the harness is not detected
        #[arg(long)]
        all: bool,
        /// Managed mode: only allow these namespaces (comma-separated allowlist)
        #[arg(long)]
        managed: Option<String>,
        /// Project root for project-scope placement (default: cwd)
        #[arg(long, value_hint = ValueHint::DirPath)]
        cwd: Option<String>,
    },
    /// Uninstall what install put into each harness (read from the scope's mochila.lock)
    Uninstall {
        /// Install target holding mochila.lock (default: derived from --scope)
        #[arg(default_value = ".", value_hint = ValueHint::DirPath)]
        dir: String,
        /// For your user account, or for one project
        #[arg(long, default_value = "project")]
        scope: Scope,
        /// Remove only this plugin (id or bare name); default removes all
        #[arg(long)]
        plugin: Option<String>,
    },
    /// Write a plugin into every harness's own config (skills, agents, instructions, MCP servers, hooks), for the user or a project, removing what an earlier apply placed that it no longer declares
    Apply(ApplyArgs),
    /// Remove everything `mochila apply` placed for a plugin (by id, e.g. com.me/dots)
    Unapply {
        /// Plugin id; omit to list applied ids
        id: Option<String>,
        /// Show what would change; write nothing
        #[arg(long)]
        dry_run: bool,
        /// Whose config it was applied to
        #[arg(long, default_value = "user")]
        scope: ApplyScope,
        /// Directory applied into (default: $HOME for user, the current directory for project and local)
        #[arg(long, value_hint = ValueHint::DirPath)]
        into: Option<String>,
    },
    /// Re-resolve refs, recompile, and re-place only artifacts whose hash changed
    Update {
        /// Plugin directory
        #[arg(default_value = ".", value_hint = ValueHint::DirPath)]
        dir: String,
        /// For your user account, or for one project
        #[arg(long, default_value = "project")]
        scope: Scope,
        /// Comma-separated targets (default: all registered)
        #[arg(long)]
        target: Option<String>,
        /// Project root for project-scope placement (default: cwd)
        #[arg(long, value_hint = ValueHint::DirPath)]
        cwd: Option<String>,
    },
    /// Start from what you have: an agent's setup, or its plugin or marketplace
    Import {
        /// An agent's config, yours (`~/.claude`, `~/.codex`, `~/.cursor`) or a project's
        /// (`.claude`), or a dir with a native plugin or marketplace
        #[arg(default_value = ".", value_hint = ValueHint::DirPath)]
        dir: String,
        /// Whose format it is [default: whose config DIR is, else claude]
        #[arg(long)]
        from: Option<String>,
        /// Output directory
        #[arg(long, default_value = "imported", value_hint = ValueHint::DirPath)]
        out: String,
        /// Reverse-DNS namespace to assign (default com.imported)
        #[arg(long)]
        namespace: Option<String>,
    },
    /// Sign in to remote MCP servers once, for every harness
    #[command(subcommand)]
    Mcp(McpCommand),
    /// Drive each harness's native marketplace CLI (register/install everywhere)
    #[command(subcommand)]
    Marketplace(MarketplaceCommand),
    /// Run a component's evals against the real harnesses (reports UNTESTED honestly)
    Eval {
        /// Plugin directory
        #[arg(default_value = ".", value_hint = ValueHint::DirPath)]
        dir: String,
        /// Only eval this component leaf name
        #[arg(long)]
        component: Option<String>,
        /// Restrict to these harnesses (comma-separated)
        #[arg(long)]
        harness: Option<String>,
        /// Vibes A/B: run each case against this git ref (or dir) and the working tree, side by side
        #[arg(long, value_hint = ValueHint::DirPath)]
        compare: Option<String>,
    },
    /// Run the deterministic publish gate (static valid + trace/output evals)
    Publish {
        /// Plugin directory
        #[arg(default_value = ".", value_hint = ValueHint::DirPath)]
        dir: String,
        /// Snapshot eval scores into evals/.baselines/ for the next release
        #[arg(long)]
        snapshot: bool,
    },
    /// Sign mochila.lock's artifact set (ed25519) -> mochila.sig + mochila.pub (the signed badge)
    Sign {
        /// Plugin dir with mochila.lock
        #[arg(default_value = ".", value_hint = ValueHint::DirPath)]
        dir: String,
    },
    /// Verify mochila.sig against mochila.lock and the on-disk artifacts
    Verify {
        /// Plugin dir with mochila.lock
        #[arg(default_value = ".", value_hint = ValueHint::DirPath)]
        dir: String,
    },
    /// Build a metadata index from plugin dirs (optionally federating the MCP Registry)
    Index {
        /// Plugin directories
        #[arg(default_value = ".", value_hint = ValueHint::DirPath)]
        dirs: Vec<String>,
        /// Output index file
        #[arg(long, default_value = "index.json", value_hint = ValueHint::FilePath)]
        out: String,
        /// Ingest the MCP Registry (GET /v0.1/servers)
        #[arg(long)]
        federate: bool,
    },
    /// Print the full CLI reference (a CLI map), generated from the command tree
    Docs {
        /// Write the Markdown reference to this file instead of stdout
        #[arg(long, value_hint = ValueHint::FilePath)]
        out: Option<String>,
    },
    /// Print a shell completion script (the Homebrew formula installs these for you)
    Completions {
        /// Shell to complete in
        shell: clap_complete::Shell,
    },
}

impl ValueEnum for Scope {
    fn value_variants<'a>() -> &'a [Self] {
        &[Scope::User, Scope::Project]
    }

    fn to_possible_value(&self) -> Option<PossibleValue> {
        Some(PossibleValue::new(self.as_str()))
    }
}

impl ValueEnum for ApplyScope {
    fn value_variants<'a>() -> &'a [Self] {
        &[ApplyScope::User, ApplyScope::Project, ApplyScope::Local]
    }

    fn to_possible_value(&self) -> Option<PossibleValue> {
        Some(PossibleValue::new(self.as_str()))
    }
}

#[derive(Subcommand)]
enum McpCommand {
    /// Sign in to a remote MCP server in the browser and keep the tokens for every harness
    ///
    /// The tokens are in ~/.mochila/mcp, encrypted with a key in the system's keychain.
    Login {
        /// The server's URL
        #[arg(value_hint = ValueHint::Url)]
        url: String,
        /// Client id registered with the server by hand, for one that doesn't register clients itself
        #[arg(long)]
        client_id: Option<String>,
        /// Scope to ask for; repeat for more (default: what the server suggests)
        #[arg(long)]
        scope: Vec<String>,
        /// Print the sign-in page's address without opening it
        #[arg(long)]
        no_browser: bool,
        /// Keep the tokens in a file that isn't encrypted, for a machine without a keychain
        #[arg(long)]
        insecure_storage: bool,
    },
    /// Forget a server's sign-in on this machine
    Logout {
        /// The server's URL
        #[arg(value_hint = ValueHint::Url)]
        url: String,
    },
    /// List the servers signed in to
    List,
    /// Serve a remote MCP server over stdio with its stored sign-in; harnesses run this
    Connect {
        /// The server's URL
        #[arg(value_hint = ValueHint::Url)]
        url: String,
    },
}

#[derive(Subcommand)]
enum MarketplaceCommand {
    /// Register a marketplace with every installed harness
    Add {
        /// owner/repo, a URL, or a local path to the marketplace
        #[arg(value_hint = ValueHint::DirPath)]
        source: String,
        /// Comma-separated targets (default: all registered)
        #[arg(long)]
        target: Option<String>,
    },
    /// Remove a registered marketplace from every harness
    Remove {
        /// The marketplace name to remove
        name: String,
        /// Comma-separated targets (default: all registered)
        #[arg(long)]
        target: Option<String>,
    },
    /// Install a plugin from a registered marketplace on every harness
    Install {
        /// Plugin name, or plugin@marketplace
        plugin: String,
        /// Marketplace name (if not in plugin@mkt)
        #[arg(short, long)]
        marketplace: Option<String>,
        /// Comma-separated targets (default: all registered)
        #[arg(long)]
        target: Option<String>,
    },
}

#[derive(Args)]
struct ApplyArgs {
    /// Plugin directory
    #[arg(default_value = ".", value_hint = ValueHint::DirPath)]
    dir: String,
    /// user (under $HOME) | project (a repo's committed .claude/, .mcp.json, AGENTS.md, ...) | local (your own, uncommitted config for a repo: .claude/settings.local.json, Claude's local MCP servers, git-ignored files)
    #[arg(long, default_value = "user")]
    scope: ApplyScope,
    /// Directory to apply into (default: $HOME for user, the current directory for project and local)
    #[arg(long, value_hint = ValueHint::DirPath)]
    into: Option<String>,
    /// Comma-separated components to apply (e.g. linear,postgres). Remembered, so a later apply keeps the selection
    #[arg(long)]
    only: Option<String>,
    /// Comma-separated harnesses (default: all)
    #[arg(long)]
    target: Option<String>,
    /// Show what would change; write nothing
    #[arg(long)]
    dry_run: bool,
    /// Write nothing; exit 1 if applying would change anything (CI: generated config is stale or hand-edited)
    #[arg(long)]
    check: bool,
    /// Declare installed harness version(s), e.g. `codex@0.130` (comma-separated), instead of detecting them
    #[arg(long)]
    harness: Option<String>,
    /// Fail, writing nothing, if a harness is outside mochila's verified range or too old for a component
    #[arg(long)]
    strict: bool,
}

#[derive(Args)]
struct BuildArgs {
    /// Local dir, or a remote ref (github:/npm:/owner/repo, optional //subdir)
    #[arg(default_value = ".", value_hint = ValueHint::DirPath)]
    dir: String,
    /// Output directory
    #[arg(long, default_value = ".mochila-out", value_hint = ValueHint::DirPath)]
    out: String,
    /// Comma-separated targets (default: all registered)
    #[arg(long)]
    target: Option<String>,
    /// Write straight to --out without the <target>/ subdir, so a repo root becomes a native marketplace. Accepts multiple --target (unioned into one tree); errors if two targets write different content to the same path.
    #[arg(long)]
    bare: bool,
    /// Verify --out is already up to date with a fresh compile instead of writing (exit 1 on drift); the CI guard for a committed `--out . --bare` marketplace. Does not detect orphaned files.
    #[arg(long)]
    check: bool,
    /// Declare installed harness version(s) to check the emitted format against, e.g. `codex@0.130` (comma-separated). Skips auto-detection for those targets.
    #[arg(long)]
    harness: Option<String>,
    /// Detect the installed harness version per target and warn when the emitted format is outside the adapter's verified range (axis 4). Use --no-harness-check for hermetic builds.
    #[arg(long, overrides_with = "no_harness_check")]
    harness_check: bool,
    #[arg(long, hide = true)]
    no_harness_check: bool,
}

/// Run the CLI and exit.
pub fn main() {
    let args: Vec<String> = std::env::args().collect();
    // Scripts and the Homebrew formula test compare this output exactly.
    if args.len() == 2 && args[1] == "--version" {
        log::info(MOCHILA_VERSION);
        return;
    }
    let cli = Cli::parse();
    if let Err(err) = run(cli.command) {
        fail(err);
    }
    crate::core::fsx::remove_scratch();
}

/// The completion script for `mochila` and for `moch`, the short name packages install it
/// under too.
fn completions(shell: clap_complete::Shell) -> String {
    use clap_complete::Shell;
    let mut script = Vec::new();
    clap_complete::generate(shell, &mut Cli::command(), "mochila", &mut script);
    let script = String::from_utf8(script).expect("a completion script is UTF-8");
    match shell {
        Shell::Bash => script.replace("-o default mochila\n", "-o default mochila moch\n"),
        Shell::Zsh => script
            .replacen("#compdef mochila\n", "#compdef mochila moch\n", 1)
            .replace(
                "compdef _mochila mochila\n",
                "compdef _mochila mochila moch\n",
            ),
        Shell::Fish => script + "complete -c moch -w mochila\n",
        Shell::PowerShell => {
            script.replace("-CommandName 'mochila' ", "-CommandName 'mochila', 'moch' ")
        }
        Shell::Elvish => {
            script
                + "set edit:completion:arg-completer[moch] = $edit:completion:arg-completer[mochila]\n"
        }
        _ => script,
    }
}

fn run(command: Command) -> Result<()> {
    match command {
        Command::Init {
            dir,
            name,
            namespace,
        } => init(&dir, name.as_deref(), namespace.as_deref()),
        Command::Validate { dir } => validate::validate(&dir),
        Command::Fmt { paths, check } => fmt::fmt(&paths, check),
        Command::Docs { out } => docs(out.as_deref()),
        Command::Completions { shell } => {
            print!("{}", completions(shell));
            Ok(())
        }
        Command::Build(args) => build::build(&args),
        Command::Install {
            dir,
            scope,
            target,
            only,
            all,
            managed,
            cwd,
        } => install::install(
            &dir,
            scope,
            target.as_deref(),
            only.as_deref(),
            all,
            managed.as_deref(),
            cwd,
        ),
        Command::Uninstall { dir, scope, plugin } => {
            install::uninstall(&dir, scope, plugin.as_deref())
        }
        Command::Import {
            dir,
            from,
            out,
            namespace,
        } => import::import(&dir, from.as_deref(), &out, namespace.as_deref()),
        Command::Marketplace(cmd) => marketplace::marketplace(cmd),
        Command::Apply(args) => apply::apply(&args),
        Command::Unapply {
            id,
            dry_run,
            scope,
            into,
        } => apply::unapply(id.as_deref(), dry_run, scope, into.as_deref()),
        Command::Mcp(command) => match command {
            McpCommand::Login {
                url,
                client_id,
                scope,
                no_browser,
                insecure_storage,
            } => mcp::login(
                &url,
                client_id.as_deref(),
                scope,
                no_browser,
                insecure_storage,
            ),
            McpCommand::Logout { url } => mcp::logout(&url),
            McpCommand::List => mcp::list(),
            McpCommand::Connect { url } => crate::mcp::connect(&url),
        },
        Command::Sign { dir } => sign::sign(&dir),
        Command::Verify { dir } => sign::verify(&dir),
        Command::Update {
            dir,
            scope,
            target,
            cwd,
        } => install::update(&dir, scope, target.as_deref(), cwd),
        Command::Eval {
            dir,
            component,
            harness,
            compare,
        } => eval::eval(
            &dir,
            component.as_deref(),
            harness.as_deref(),
            compare.as_deref(),
        ),
        Command::Publish { dir, snapshot } => index::publish(&dir, snapshot),
        Command::Index {
            dirs,
            out,
            federate,
        } => index::index(&dirs, &out, federate),
    }
}

fn fail(err: Error) -> ! {
    match &err {
        Error::Compile {
            message,
            diagnostics,
        } => {
            log::error(&format!("\n{message}:"));
            report::print_diagnostics(diagnostics);
        }
        Error::Message(message) => log::error(&format!("\n{message}")),
    }
    exit(1);
}

fn init(dir: &str, name: Option<&str>, namespace: Option<&str>) -> Result<()> {
    let created = scaffold::scaffold(dir, name, namespace)?;
    log::info(&format!(
        "Scaffolded plugin \"{}\" in {}",
        created.name, created.dir
    ));
    for f in &created.files {
        log::info(&format!("  + {f}"));
    }
    log::info(&format!(
        "\nNext, to put it in your own agents:  mochila apply {dir} --dry-run"
    ));
    log::info(&format!(
        "Or to make a plugin for each of them: mochila build {dir}"
    ));
    Ok(())
}

/// A comma-separated value as a trimmed list, or none when empty.
fn parse_list(value: Option<&str>) -> Option<Vec<String>> {
    let items: Vec<String> = value?
        .split(',')
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
        .collect();
    (!items.is_empty()).then_some(items)
}

/// `codex@0.130,claude@2.1` as {codex: "0.130", claude: "2.1"}.
fn parse_harness_versions(spec: Option<&str>) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for pair in spec.unwrap_or_default().split(',').map(str::trim) {
        if let Some(at) = pair.rfind('@').filter(|at| *at > 0) {
            out.insert(pair[..at].to_string(), pair[at + 1..].to_string());
        }
    }
    out
}

/// Warn for each harness whose version is outside the verified range.
fn report_harness(checks: &[HarnessCheck]) {
    for c in checks.iter().filter(|c| c.satisfied == Some(false)) {
        log::warn(&format!(
            "! {}: {} {} is outside the verified range \"{}\" ({}). The emitted format may be stale -- check for a mochila update, or re-verify the adapter.",
            c.target,
            c.name,
            c.version.as_deref().unwrap_or("null"),
            c.range,
            c.source.as_str()
        ));
    }
}

/// The Markdown CLI reference, rendered from the command tree so it can't drift.
pub fn render_cli_reference() -> String {
    let mut root = Cli::command().term_width(100);
    let mut out = vec![
        "# Mochila CLI reference".to_string(),
        String::new(),
        "_Generated from the CLI definition by `mochila docs` -- do not edit by hand._".to_string(),
        String::new(),
        "## `mochila`".to_string(),
        String::new(),
        "```".to_string(),
        root.render_help().to_string().trim_end().to_string(),
        "```".to_string(),
        String::new(),
    ];
    root.build();
    let mut commands: Vec<(String, clap::Command)> = Vec::new();
    for sub in root.get_subcommands() {
        commands.push((sub.get_name().to_string(), sub.clone()));
        for nested in sub.get_subcommands() {
            commands.push((
                format!("{} {}", sub.get_name(), nested.get_name()),
                nested.clone(),
            ));
        }
    }
    commands.sort_by(|a, b| a.0.cmp(&b.0));
    for (name, mut cmd) in commands {
        out.push(format!("## `mochila {name}`"));
        out.push(String::new());
        if let Some(about) = cmd.get_about() {
            out.push(about.to_string());
            out.push(String::new());
        }
        let mut cmd = std::mem::take(&mut cmd).bin_name(format!("mochila {name}"));
        out.push("```".to_string());
        out.push(cmd.render_help().to_string().trim_end().to_string());
        out.push("```".to_string());
        out.push(String::new());
    }
    format!("{}\n", out.join("\n"))
}

fn docs(out: Option<&str>) -> Result<()> {
    let md = render_cli_reference();
    match out {
        Some(p) => {
            std::fs::write(p, md)?;
            log::info(&format!("Wrote CLI reference to {p}"));
        }
        None => print!("{md}"),
    }
    Ok(())
}

/// Exit, removing the scratch directories this run made (merged dependency trees).
fn exit(code: i32) -> ! {
    crate::core::fsx::remove_scratch();
    std::process::exit(code)
}
