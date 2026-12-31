# Your setup in every agent: `mochila apply`

`mochila build` and `mochila install` produce harness plugins. `mochila apply` is the other mode: it writes a plugin straight into each harness's own config files, the way a dotfiles repo or a project would by hand, so one `mochila.yaml` keeps your skills, agents, instructions, MCP servers and hooks the same in every harness. It works at two scopes: your user config (the default), and a project's.

```sh
mochila apply ~/code/dotfiles --dry-run   # show every change, write nothing
mochila apply ~/code/dotfiles             # apply it
mochila apply ~/code/dotfiles --target claude,codex
mochila unapply com.me/dots               # remove everything it placed
mochila unapply                           # list the plugins applied here
```

## Start from the setup you have

Point `import` at the config of the agent you use most, and `apply` the result to the rest:

```sh
mochila import ~/.claude --out my-setup   # or ~/.codex, ~/.cursor, ...
mochila apply my-setup --dry-run          # look first
mochila apply my-setup                    # every other harness now has it too
```

`my-setup` gets your instructions (as `AGENTS.md`), skills, sub-agents, commands, hooks and MCP servers. Edit it from then on and apply again.

| Agent | Your setup | A project's |
| --- | --- | --- |
| Claude Code | `~/.claude` | `.claude` |
| Codex | `~/.codex` | `.codex` |
| Cursor | `~/.cursor` | `.cursor` |
| Copilot CLI | `~/.copilot` | `.github` |
| OpenCode | `~/.config/opencode` | `.opencode` |
| pi | `~/.pi` | `.pi` |
| oh-my-pi | `~/.omp` | `.omp` |
| Antigravity | `~/.gemini` | `.agents` |
| Claude Desktop | `~ --from claude-desktop` | - |

Import also reads what the agent keeps outside that directory: `~/.agents/skills`, `~/.claude.json`, and a project's `AGENTS.md`, `CLAUDE.md`, `.mcp.json` and `opencode.json`. The project's directory needn't exist, so `mochila import .opencode` works in a repo with only an `opencode.json`.

- API keys in your MCP servers aren't copied. Each becomes a `${NAME}` reference, and import lists the variables to set (see [Keys for MCP servers](#keys-for-mcp-servers)). It finds them by name and shape, so look through `mcp/*/server.json` before you commit it.
- Hook scripts stay where they are; `hooks/hooks.json` runs them from there. A script written for Cursor's or Copilot's own input may need changes to work elsewhere, and import says so.
- What only one agent understands (a sub-agent's model and tools, an MCP server's timeout) stays with that agent, under `native` in `mochila.yaml`.
- Plugins, permissions, rules for some files only, and hooks that aren't shell commands or have a key written in them aren't imported. Import lists what it leaves out.
- Paragraphs broken to fit a width are put back on one line. `mochila fmt my-setup` does the same for text you add later.
- `mochila unapply com.imported/my-setup` takes it all out again and leaves the setup you imported in place.

## Project scope

In a repo, `--scope project` writes the project-level files each harness reads (`.claude/`, `.mcp.json`, `.codex/`, `.pi/`, `.omp/`, `AGENTS.md`), from a `mochila.yaml` that usually lives in the same repo:

```sh
mochila apply --scope project            # from the repo root
mochila apply --scope project --check    # CI: exit 1 if the files are stale or hand-edited
```

Commit the generated files along with `.mochila/applied.json`. Its paths are relative to the repo, and the next apply uses it to remove what `mochila.yaml` dropped. `.mochila/backup/` is gitignored. mochila rewrites the ledger on every apply, so exclude `.mochila/` from formatters (Biome, Prettier) as you would other generated files. This repo applies its own `AGENTS.md`, `CLAUDE.md` and Claude hook this way; see its `mochila.yaml`.

When the plugin lives in the repo it configures, skills and Markdown agents and commands are placed as relative symlinks to their source (`.claude/skills/review -> ../../.agents/skills/review`) rather than copies, so the commit doesn't duplicate them and an edit to the source is live in every harness. A placement that lands on its own source is left alone: a skill in `.agents/skills` is already where Codex and pi look, and a `.claude/skills` that is itself a symlink to the skills directory already covers Claude. A plugin outside the repo is copied, as at the user scope.

Instructions go to the repo's `AGENTS.md`, which Codex, pi and omp read, and `CLAUDE.md` becomes the one line `@AGENTS.md`, so the text lives in one file. If `mochila.yaml` points `instructions` at `AGENTS.md`, that file is left as it is.

[Where things go](where-things-go.md) lists every path.

### Text for some harnesses only

[`mochila:only` text](authoring.md#text-for-some-harnesses-only) needs a file per harness, and in a project most of them read the same `AGENTS.md` and `.agents/skills`:

- When Claude Code's instructions differ from the others', `CLAUDE.md` holds its whole text instead of importing `AGENTS.md`. Cursor and Copilot read `CLAUDE.md` as well, so they get Claude Code's text too, and mochila says so.
- When harnesses that share a file would get different text, the apply fails before writing anything.
- Cursor, Copilot and Antigravity often read a skill or agent from another harness's directory. They then get that harness's text, and mochila says so.
- A file with markers can't also be the file harnesses read, so keep the source somewhere like `agents/AGENTS.md`. A skill or agent with markers is copied rather than linked.

At the user scope each harness has its own instructions file, so only skills are shared (`~/.agents/skills`, read by Codex, Copilot, OpenCode and pi).

### Keys for MCP servers

Refer to a key as `${NAME}` in a server's `env`, `headers`, `args`, `command` or `url`, rather than writing it in `server.json`:

```json
"headers": [{ "name": "Authorization", "value": "Bearer ${GITHUB_TOKEN}" }]
```

Each harness then reads `GITHUB_TOKEN` from its own environment when it starts the server. `mochila apply` writes the reference the way each one spells it:

| harness | reference |
|---|---|
| Claude Code, Copilot CLI, oh-my-pi | `${NAME}` |
| pi | `${NAME}`, in `env` and `headers` only |
| Cursor | `${env:NAME}` |
| OpenCode | `{env:NAME}` |
| Codex | `env_vars` for a variable passed on under its own name, `env_http_headers` for a whole header, `bearer_token_env_var` for `Bearer ${NAME}` |
| Antigravity, Claude Desktop | none |

A harness that can't be given a server's key this way doesn't get the server, and apply says so. If the variable isn't set where you run `mochila apply`, an entry you already have for that server stays as it is, since it may hold the only copy of the key. An app opened from the Dock may not see variables your shell sets.

### One sign-in for every harness

Each harness keeps its own sign-in to a remote MCP server, so five harnesses mean five trips through the browser. With `shared_login` mochila keeps one for all of them:

```yaml
- mcp: mcp/linear
  shared_login: true
```

```sh
mochila mcp login https://mcp.linear.app/mcp   # once
mochila apply ~/code/dotfiles
```

`mochila apply` then writes each harness an entry that runs `mochila mcp connect <url>`, which passes messages to the server with the stored sign-in and refreshes it as needed. Nothing stays running: each harness starts its own, and they take turns refreshing. `mochila mcp list` shows the servers you're signed in to, and `mochila mcp logout <url>` forgets one on this machine (it doesn't revoke the tokens at the server).

- The tokens are in `~/.mochila/mcp`, encrypted with a key in the system's keychain (Keychain on macOS, Credential Manager on Windows, the Secret Service on Linux). Copying the files isn't enough to use them, but the sign-in itself is shared: anything running as you can start `mochila mcp connect`, and on Windows and Linux it can also ask the keychain for the key.
- macOS may ask whether mochila can use its key after an update, since it sees a new program. Choose "Always Allow".
- Without a keychain, as in a container or over SSH, `mochila mcp login` stops and says so. `--insecure-storage` keeps that sign-in in a file only you can read, not encrypted.
- mochila must be on the `PATH` each harness starts servers with. An app opened from the Dock may not have your shell's.
- It is for servers at a streamable HTTP URL that take no headers of their own. A server that doesn't register clients by itself needs `--client-id`; one that also needs a client secret isn't supported.
- Only `mochila apply` does this. A plugin from `mochila build` keeps the server's own URL, since whoever installs it may not have mochila.

A plugin's hooks reach its own files through `${CLAUDE_PLUGIN_ROOT}`, which a harness sets only for a plugin it installed. `mochila apply` points those commands at the plugin's directory instead: by absolute path for the user and for `--scope local`, and relative to the project (`./agents/hooks/guard.sh`) in a project's committed config. The files run from where the plugin lives, so keep it there.

Claude Desktop is user scope only. Codex, pi and omp only read a project's config once you trust the project, as Antigravity does its sub-agents, hooks and MCP servers.

## Local scope: one developer's config for a project

Some config is personal: which MCP servers you run (a local database, a service only you have access to), a hook only you want. `--scope local` writes a plugin into a project's uncommitted config, and `--only` picks the components:

```sh
mochila apply agents/mcp --scope local --only linear,postgres-localhost
mochila apply agents/mcp --scope local     # later: refresh the same selection
mochila unapply ai.acme/mcp --scope local  # remove them all
```

The selection is remembered in `.mochila/applied.local.json`, which mochila keeps out of git (through `.mochila/.gitignore`); pass `--only` again to change it. Keep these components in their own plugin (here `agents/mcp/mochila.yaml`), apart from the one the project scope applies.

| kind           | Claude Code                                           | Codex, Copilot, Cursor, pi, oh-my-pi, Antigravity |
|----------------|-------------------------------------------------------|-----------------------------|
| `mcp`          | `~/.claude.json` under `projects.<repo path>` (Claude's own local scope) | the project file, if git-ignored |
| `hook` (.json) | `.claude/settings.local.json`                         | the project file, if git-ignored (Codex, Copilot, Cursor, Antigravity) |
| `instructions` | `CLAUDE.local.md`                                     | -                           |
| `settings`     | `.claude/settings.local.json`                         | the project file, if git-ignored (not Antigravity or Copilot) |

Only Claude has per-developer variants of its files. For the others, the local scope writes the project file (`.codex/config.toml`, `.cursor/mcp.json`, `.pi/mcp.json`, `.omp/mcp.json`, `.agents/mcp_config.json`, `.codex/hooks.json`, `.cursor/hooks.json`, `.agents/hooks.json`) only when git ignores it, and otherwise skips it with the reason, so a personal server never lands in a commit. Codex's `AGENTS.override.md` replaces `AGENTS.md` rather than adding to it, so local instructions have no Codex place. Cursor and Copilot run Claude's `settings.local.json` hooks too.

## Project-scoped components

Some of your own skills, agents and commands only make sense in one codebase: a company's house style, a monorepo's test runner. `projects` limits a component to the projects it names (an absolute path, or one starting with `~/`):

```yaml
- skill: skills/house-style
  projects: [~/code/acme]
- agent: agents/migrations.md
  projects: [~/code/acme, ~/code/acme-infra]
```

A user-scope apply doesn't place these in the user's config. It asks git for each project's worktrees and places the component in every one, where the harness reads a project's own skills, agents and commands (the project column in [Where things go](where-things-go.md), such as `.claude/skills/<leaf>/` and `.agents/skills/<leaf>/`). So the component loads in those projects and nowhere else, in every harness, including the ones with no setting to turn a user-level skill off per project.

- What mochila places is kept out of git by a `.gitignore` beside it, so it never shows in `git status`: a skill's directory gets its own (`*`), and an agent or command gets a line in its directory's `.gitignore`. That outranks a repository `.gitignore` that re-includes committed skills (`!.agents/skills/**`), which `.git/info/exclude` doesn't. If that directory's `.gitignore` is committed, mochila skips the component rather than edit it.
- A file git tracks there is never overwritten: mochila skips it and says so.
- A project not on this machine is skipped without a message, so one plugin serves machines with and without it. One that exists but isn't a git checkout is reported.
- The placements are recorded in the user ledger (`~/.mochila/applied.json`) by absolute path, so dropping a project or the component removes them on the next apply.
- mochila places files only when it runs: a worktree created later gets the component on the next `mochila apply`. Run it from your worktree tool's post-create hook to have new worktrees covered right away.
- Project and local applies skip these components, and plugin builds ignore the field.

## Settings

A `settings` component (see [authoring.md](authoring.md#settings-components)) writes the permission mode and rules, model, effort, env and attribution into each harness's own settings. A value is written only where the harness means the same thing, or something stricter; anything else is skipped and reported with the reason (`mochila apply` prints it), never mapped to something looser.

| mode           | Claude Code `permissions.defaultMode` | Codex `config.toml` | Cursor CLI `approvalMode` | oh-my-pi `tools.approvalMode` | Antigravity | Copilot CLI `defaultPermissionMode` (user only) |
|----------------|---------------------------|----------------------------------------------------|----------------|---------------|-------------| --- |
| `ask`          | `default`                 | `on-request` + `read-only` + `approvals_reviewer = "user"` | `allowlist`    | `always-ask`  | `agentMode ""` + `request-review` | `manual` |
| `accept-edits` | `acceptEdits`             | - (no edits-only mode)                              | -              | `write`       | `accept-edits` + `request-review` | - |
| `auto`         | `auto` (user only)        | `on-request` + `workspace-write` + `approvals_reviewer = "auto_review"` | `auto-review` | - | `agentMode auto` | `assisted` |
| `bypass`       | `bypassPermissions` (user only) | `never` + `danger-full-access`                | `unrestricted` | `yolo`        | `accept-edits` + `always-proceed` | `allow-all` |

pi has no approval system (it runs every tool), so a mode other than `bypass` is reported as not enforceable. Cursor's approval mode is user-wide (the editor's is set in its UI).

Where each harness keeps them:

- Claude Code: `.claude/settings.json` (project), `.claude/settings.local.json` (local), `~/.claude/settings.json` (user). Rules go to `permissions.allow/ask/deny` as `Bash(git diff)` + `Bash(git diff *)`, `Read(...)`, `Edit(...)`, `WebFetch(domain:...)`, `mcp__server__tool`. A user-scope `effort` goes under `modelSettings.<model.claude>`, since Claude ignores a user-wide `effortLevel` for current models; `max` has no Claude equivalent.
- Codex: `config.toml` (`approval_policy`, `sandbox_mode`, `model`, `model_reasoning_effort`, `shell_environment_policy.set`). `ask` and `deny` command rules go to `.codex/rules/<plugin>.rules` as `prefix_rule(...)` with `prompt` and `forbidden`. `allow` rules aren't written: a Codex allow runs the command outside the sandbox, which is more than other harnesses' allow.
- Cursor: allowed commands and MCP tools go to the editor's `permissions.json` allowlists; the CLI's `cli-config.json` (user) or `.cursor/cli.json` (project) gets `permissions.allow/deny` for one-word commands, paths, domains and MCP tools. Cursor has no ask list, model, effort or env setting.
- Copilot CLI: `~/.copilot/settings.json`, user scope only: `defaultPermissionMode`, `model`, `effortLevel` and `includeCoAuthoredBy`. Tool rules are command-line flags there.
- pi: `settings.json` `defaultProvider`/`defaultModel` (from `provider/model`) and `defaultThinkingLevel`.
- oh-my-pi: `config.yml` `tools.approvalMode`, `bash.patterns` (deny first, as the first match wins), `tools.approval.mcp__<server>_<tool>`, `modelRoles.default`, `defaultThinkingLevel`.
- OpenCode: the `permission` object in mochila's `opencode.json`, written whole so its order is the rule order (OpenCode applies the last matching rule): the mode first (`ask` is `"*": "ask"` with reads allowed, `accept-edits` also allows edits, `bypass` is `"*": "allow"`; there's no `auto`), then allow, ask and deny rules. Commands go to `bash` as `"git diff *"`, paths to `read`/`edit` relative to the project (`./.env` is `.env`; absolute paths are skipped), MCP tools to `<server>_<tool>`. Domains are skipped (OpenCode's `webfetch` takes no pattern), as are effort, env and attribution. `model.opencode` is written as `model` (`provider/model`). OpenCode 2 also has a native `permissions` list; mochila writes the V1 `permission` object, which both versions read.
- Antigravity: `~/.gemini/antigravity-cli/settings.json`, user scope only. Path rules that are globs and allowed domains are skipped, since Antigravity would match whole directories and subdomains.

## Harness versions

Apply runs each harness's version command (`claude --version`, `cursor-agent --version`, `agy --version`, ...) and compares it with the range mochila's formats for that harness were verified against. `--verbose` lists what it found.

- Not installed: everything is still written, so a fresh machine is configured before the agent's first launch.
- Outside the verified range: a warning. The config is still written, but the harness may have moved its format since mochila was last checked against it.
- Older than a component needs (e.g. pi's `mcp.json` arrived in 0.99.0): that one placement is skipped and reported, and removed if an earlier apply placed it.
- `--strict` turns both into errors and writes nothing (useful in CI).
- `--harness pi@1.8.0,codex@0.130.0` declares versions instead of detecting them.

Cursor's version is a date (`2026.12.04-3564be9` is read as 2026.12.4), so its range ends at a date to check it again by, not at a major version. Claude Desktop has no version-printing CLI, so it isn't checked.

## Ownership

Shared config files (`~/.claude.json`, `config.toml`, `settings.json`) are also written by the harness and by you, so mochila edits only what it owns there: one `mcpServers.<name>` key, one `[mcp_servers.<name>]` table, one hook group. Everything else, including TOML comments, is left as it was.

Every placement is recorded in `.mochila/applied.json` (under `~` or the project), keyed by plugin id. On the next apply, anything the plugin no longer declares is removed: a deleted skill's files, a dropped MCP server's key. Mochila never removes what it didn't place, and if you edited a file or value since mochila wrote it, it is left in place and reported as `keep`.

The first apply may replace files mochila didn't place (say, a skill an older script copied). Those are backed up under `.mochila/backup/` first. If you already had exactly what mochila would write, or an MCP server of the same name, `mochila unapply` leaves the current version in place rather than leave you without one. Dropping a component from `mochila.yaml` still removes it. Two plugins placing the same file or key is an error, not a silent takeover.
