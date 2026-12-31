# Mochila CLI reference

_Generated from the CLI definition by `mochila docs` -- do not edit by hand._

## `mochila`

```
Set up your coding agents once, and every one of them gets it.

Usage: mochila <COMMAND>

Commands:
  init         Scaffold a new plugin (mochila.yaml + a sample skill)
  validate     Statically validate a plugin (the valid badge)
  fmt          Put each hard-wrapped paragraph of a plugin's Markdown on one line, and indent its JSON
  build        Compile a plugin (or a marketplace of plugins) to harness manifests
  install      Install a plugin (or a whole marketplace) into each harness: through its own plugin CLI where it has one, otherwise by placing the files it loads
  uninstall    Uninstall what install put into each harness (read from the scope's mochila.lock)
  apply        Write a plugin into every harness's own config (skills, agents, instructions, MCP servers, hooks), for the user or a project, removing what an earlier apply placed that it no longer declares
  unapply      Remove everything `mochila apply` placed for a plugin (by id, e.g. com.me/dots)
  update       Re-resolve refs, recompile, and re-place only artifacts whose hash changed
  import       Start from what you have: an agent's setup, or its plugin or marketplace
  mcp          Sign in to remote MCP servers once, for every harness
  marketplace  Drive each harness's native marketplace CLI (register/install everywhere)
  eval         Run a component's evals against the real harnesses (reports UNTESTED honestly)
  publish      Run the deterministic publish gate (static valid + trace/output evals)
  sign         Sign mochila.lock's artifact set (ed25519) -> mochila.sig + mochila.pub (the signed badge)
  verify       Verify mochila.sig against mochila.lock and the on-disk artifacts
  index        Build a metadata index from plugin dirs (optionally federating the MCP Registry)
  docs         Print the full CLI reference (a CLI map), generated from the command tree
  completions  Print a shell completion script (the Homebrew formula installs these for you)
  help         Print this message or the help of the given subcommand(s)

Options:
  -h, --help  Print help
```

## `mochila apply`

Write a plugin into every harness's own config (skills, agents, instructions, MCP servers, hooks), for the user or a project, removing what an earlier apply placed that it no longer declares

```
Write a plugin into every harness's own config (skills, agents, instructions, MCP servers, hooks), for the user or a project, removing what an earlier apply placed that it no longer declares

Usage: mochila apply [OPTIONS] [DIR]

Arguments:
  [DIR]  Plugin directory [default: .]

Options:
      --scope <SCOPE>      user (under $HOME) | project (a repo's committed .claude/, .mcp.json, AGENTS.md, ...) | local (your own, uncommitted config for a repo: .claude/settings.local.json, Claude's local MCP servers, git-ignored files) [default: user] [possible values: user, project, local]
      --into <INTO>        Directory to apply into (default: $HOME for user, the current directory for project and local)
      --only <ONLY>        Comma-separated components to apply (e.g. linear,postgres). Remembered, so a later apply keeps the selection
      --target <TARGET>    Comma-separated harnesses (default: all)
      --dry-run            Show what would change; write nothing
      --check              Write nothing; exit 1 if applying would change anything (CI: generated config is stale or hand-edited)
      --harness <HARNESS>  Declare installed harness version(s), e.g. `codex@0.130` (comma-separated), instead of detecting them
      --strict             Fail, writing nothing, if a harness is outside mochila's verified range or too old for a component
  -h, --help               Print help
```

## `mochila build`

Compile a plugin (or a marketplace of plugins) to harness manifests

```
Compile a plugin (or a marketplace of plugins) to harness manifests

Usage: mochila build [OPTIONS] [DIR]

Arguments:
  [DIR]  Local dir, or a remote ref (github:/npm:/owner/repo, optional //subdir) [default: .]

Options:
      --out <OUT>          Output directory [default: .mochila-out]
      --target <TARGET>    Comma-separated targets (default: all registered)
      --bare               Write straight to --out without the <target>/ subdir, so a repo root becomes a native marketplace. Accepts multiple --target (unioned into one tree); errors if two targets write different content to the same path
      --check              Verify --out is already up to date with a fresh compile instead of writing (exit 1 on drift); the CI guard for a committed `--out . --bare` marketplace. Does not detect orphaned files
      --harness <HARNESS>  Declare installed harness version(s) to check the emitted format against, e.g. `codex@0.130` (comma-separated). Skips auto-detection for those targets
      --harness-check      Detect the installed harness version per target and warn when the emitted format is outside the adapter's verified range (axis 4). Use --no-harness-check for hermetic builds
  -h, --help               Print help
```

## `mochila completions`

Print a shell completion script (the Homebrew formula installs these for you)

```
Print a shell completion script (the Homebrew formula installs these for you)

Usage: mochila completions <SHELL>

Arguments:
  <SHELL>  Shell to complete in [possible values: bash, elvish, fish, powershell, zsh]

Options:
  -h, --help  Print help
```

## `mochila docs`

Print the full CLI reference (a CLI map), generated from the command tree

```
Print the full CLI reference (a CLI map), generated from the command tree

Usage: mochila docs [OPTIONS]

Options:
      --out <OUT>  Write the Markdown reference to this file instead of stdout
  -h, --help       Print help
```

## `mochila eval`

Run a component's evals against the real harnesses (reports UNTESTED honestly)

```
Run a component's evals against the real harnesses (reports UNTESTED honestly)

Usage: mochila eval [OPTIONS] [DIR]

Arguments:
  [DIR]  Plugin directory [default: .]

Options:
      --component <COMPONENT>  Only eval this component leaf name
      --harness <HARNESS>      Restrict to these harnesses (comma-separated)
      --compare <COMPARE>      Vibes A/B: run each case against this git ref (or dir) and the working tree, side by side
  -h, --help                   Print help
```

## `mochila fmt`

Put each hard-wrapped paragraph of a plugin's Markdown on one line, and indent its JSON

```
Put each hard-wrapped paragraph of a plugin's Markdown on one line, and indent its JSON

Usage: mochila fmt [OPTIONS] [PATHS]...

Arguments:
  [PATHS]...  Plugin directories, or Markdown files [default: .]

Options:
      --check  Write nothing; exit 1 if a file would change
  -h, --help   Print help
```

## `mochila help`

Print this message or the help of the given subcommand(s)

```
Print this message or the help of the given subcommand(s)

Usage: mochila help [COMMAND]...

Arguments:
  [COMMAND]...  Print help for the subcommand(s)
```

## `mochila import`

Start from what you have: an agent's setup, or its plugin or marketplace

```
Start from what you have: an agent's setup, or its plugin or marketplace

Usage: mochila import [OPTIONS] [DIR]

Arguments:
  [DIR]  An agent's config, yours (`~/.claude`, `~/.codex`, `~/.cursor`) or a project's (`.claude`), or a dir with a native plugin or marketplace [default: .]

Options:
      --from <FROM>            Whose format it is [default: whose config DIR is, else claude]
      --out <OUT>              Output directory [default: imported]
      --namespace <NAMESPACE>  Reverse-DNS namespace to assign (default com.imported)
  -h, --help                   Print help
```

## `mochila index`

Build a metadata index from plugin dirs (optionally federating the MCP Registry)

```
Build a metadata index from plugin dirs (optionally federating the MCP Registry)

Usage: mochila index [OPTIONS] [DIRS]...

Arguments:
  [DIRS]...  Plugin directories [default: .]

Options:
      --out <OUT>  Output index file [default: index.json]
      --federate   Ingest the MCP Registry (GET /v0.1/servers)
  -h, --help       Print help
```

## `mochila init`

Scaffold a new plugin (mochila.yaml + a sample skill)

```
Scaffold a new plugin (mochila.yaml + a sample skill)

Usage: mochila init [OPTIONS] [DIR]

Arguments:
  [DIR]  Target directory [default: .]

Options:
      --name <NAME>            Plugin name (kebab-case)
      --namespace <NAMESPACE>  Reverse-DNS namespace, e.g. com.acme
  -h, --help                   Print help
```

## `mochila install`

Install a plugin (or a whole marketplace) into each harness: through its own plugin CLI where it has one, otherwise by placing the files it loads

```
Install a plugin (or a whole marketplace) into each harness: through its own plugin CLI where it has one, otherwise by placing the files it loads

Usage: mochila install [OPTIONS] [DIR]

Arguments:
  [DIR]  Local dir, or a remote ref (github:/npm:/owner/repo, optional //subdir) [default: .]

Options:
      --scope <SCOPE>      For your user account, or for one project [default: project] [possible values: user, project]
      --target <TARGET>    Comma-separated targets (default: all registered)
      --only <ONLY>        Comma-separated component names to install piecemeal (e.g. one skill)
      --all                Install to requested targets even if the harness is not detected
      --managed <MANAGED>  Managed mode: only allow these namespaces (comma-separated allowlist)
      --cwd <CWD>          Project root for project-scope placement (default: cwd)
  -h, --help               Print help
```

## `mochila marketplace`

Drive each harness's native marketplace CLI (register/install everywhere)

```
Drive each harness's native marketplace CLI (register/install everywhere)

Usage: mochila marketplace <COMMAND>

Commands:
  add      Register a marketplace with every installed harness
  remove   Remove a registered marketplace from every harness
  install  Install a plugin from a registered marketplace on every harness
  help     Print this message or the help of the given subcommand(s)

Options:
  -h, --help  Print help
```

## `mochila marketplace add`

Register a marketplace with every installed harness

```
Register a marketplace with every installed harness

Usage: mochila marketplace add [OPTIONS] <SOURCE>

Arguments:
  <SOURCE>  owner/repo, a URL, or a local path to the marketplace

Options:
      --target <TARGET>  Comma-separated targets (default: all registered)
  -h, --help             Print help
```

## `mochila marketplace help`

Print this message or the help of the given subcommand(s)

```
Print this message or the help of the given subcommand(s)

Usage: mochila marketplace help [COMMAND]

Commands:
  add      Register a marketplace with every installed harness
  remove   Remove a registered marketplace from every harness
  install  Install a plugin from a registered marketplace on every harness
  help     Print this message or the help of the given subcommand(s)
```

## `mochila marketplace install`

Install a plugin from a registered marketplace on every harness

```
Install a plugin from a registered marketplace on every harness

Usage: mochila marketplace install [OPTIONS] <PLUGIN>

Arguments:
  <PLUGIN>  Plugin name, or plugin@marketplace

Options:
  -m, --marketplace <MARKETPLACE>  Marketplace name (if not in plugin@mkt)
      --target <TARGET>            Comma-separated targets (default: all registered)
  -h, --help                       Print help
```

## `mochila marketplace remove`

Remove a registered marketplace from every harness

```
Remove a registered marketplace from every harness

Usage: mochila marketplace remove [OPTIONS] <NAME>

Arguments:
  <NAME>  The marketplace name to remove

Options:
      --target <TARGET>  Comma-separated targets (default: all registered)
  -h, --help             Print help
```

## `mochila mcp`

Sign in to remote MCP servers once, for every harness

```
Sign in to remote MCP servers once, for every harness

Usage: mochila mcp <COMMAND>

Commands:
  login    Sign in to a remote MCP server in the browser and keep the tokens for every harness
  logout   Forget a server's sign-in on this machine
  list     List the servers signed in to
  connect  Serve a remote MCP server over stdio with its stored sign-in; harnesses run this
  help     Print this message or the help of the given subcommand(s)

Options:
  -h, --help  Print help
```

## `mochila mcp connect`

Serve a remote MCP server over stdio with its stored sign-in; harnesses run this

```
Serve a remote MCP server over stdio with its stored sign-in; harnesses run this

Usage: mochila mcp connect <URL>

Arguments:
  <URL>  The server's URL

Options:
  -h, --help  Print help
```

## `mochila mcp help`

Print this message or the help of the given subcommand(s)

```
Print this message or the help of the given subcommand(s)

Usage: mochila mcp help [COMMAND]

Commands:
  login    Sign in to a remote MCP server in the browser and keep the tokens for every harness
  logout   Forget a server's sign-in on this machine
  list     List the servers signed in to
  connect  Serve a remote MCP server over stdio with its stored sign-in; harnesses run this
  help     Print this message or the help of the given subcommand(s)
```

## `mochila mcp list`

List the servers signed in to

```
List the servers signed in to

Usage: mochila mcp list

Options:
  -h, --help  Print help
```

## `mochila mcp login`

Sign in to a remote MCP server in the browser and keep the tokens for every harness

```
Sign in to a remote MCP server in the browser and keep the tokens for every harness

Usage: mochila mcp login [OPTIONS] <URL>

Arguments:
  <URL>  The server's URL

Options:
      --client-id <CLIENT_ID>  Client id registered with the server by hand, for one that doesn't register clients itself
      --scope <SCOPE>          Scope to ask for; repeat for more (default: what the server suggests)
      --no-browser             Print the sign-in page's address without opening it
      --insecure-storage       Keep the tokens in a file that isn't encrypted, for a machine without a keychain
  -h, --help                   Print help (see more with '--help')
```

## `mochila mcp logout`

Forget a server's sign-in on this machine

```
Forget a server's sign-in on this machine

Usage: mochila mcp logout <URL>

Arguments:
  <URL>  The server's URL

Options:
  -h, --help  Print help
```

## `mochila publish`

Run the deterministic publish gate (static valid + trace/output evals)

```
Run the deterministic publish gate (static valid + trace/output evals)

Usage: mochila publish [OPTIONS] [DIR]

Arguments:
  [DIR]  Plugin directory [default: .]

Options:
      --snapshot  Snapshot eval scores into evals/.baselines/ for the next release
  -h, --help      Print help
```

## `mochila sign`

Sign mochila.lock's artifact set (ed25519) -> mochila.sig + mochila.pub (the signed badge)

```
Sign mochila.lock's artifact set (ed25519) -> mochila.sig + mochila.pub (the signed badge)

Usage: mochila sign [DIR]

Arguments:
  [DIR]  Plugin dir with mochila.lock [default: .]

Options:
  -h, --help  Print help
```

## `mochila unapply`

Remove everything `mochila apply` placed for a plugin (by id, e.g. com.me/dots)

```
Remove everything `mochila apply` placed for a plugin (by id, e.g. com.me/dots)

Usage: mochila unapply [OPTIONS] [ID]

Arguments:
  [ID]  Plugin id; omit to list applied ids

Options:
      --dry-run        Show what would change; write nothing
      --scope <SCOPE>  Whose config it was applied to [default: user] [possible values: user, project, local]
      --into <INTO>    Directory applied into (default: $HOME for user, the current directory for project and local)
  -h, --help           Print help
```

## `mochila uninstall`

Uninstall what install put into each harness (read from the scope's mochila.lock)

```
Uninstall what install put into each harness (read from the scope's mochila.lock)

Usage: mochila uninstall [OPTIONS] [DIR]

Arguments:
  [DIR]  Install target holding mochila.lock (default: derived from --scope) [default: .]

Options:
      --scope <SCOPE>    For your user account, or for one project [default: project] [possible values: user, project]
      --plugin <PLUGIN>  Remove only this plugin (id or bare name); default removes all
  -h, --help             Print help
```

## `mochila update`

Re-resolve refs, recompile, and re-place only artifacts whose hash changed

```
Re-resolve refs, recompile, and re-place only artifacts whose hash changed

Usage: mochila update [OPTIONS] [DIR]

Arguments:
  [DIR]  Plugin directory [default: .]

Options:
      --scope <SCOPE>    For your user account, or for one project [default: project] [possible values: user, project]
      --target <TARGET>  Comma-separated targets (default: all registered)
      --cwd <CWD>        Project root for project-scope placement (default: cwd)
  -h, --help             Print help
```

## `mochila validate`

Statically validate a plugin (the valid badge)

```
Statically validate a plugin (the valid badge)

Usage: mochila validate [DIR]

Arguments:
  [DIR]  Plugin directory [default: .]

Options:
  -h, --help  Print help
```

## `mochila verify`

Verify mochila.sig against mochila.lock and the on-disk artifacts

```
Verify mochila.sig against mochila.lock and the on-disk artifacts

Usage: mochila verify [DIR]

Arguments:
  [DIR]  Plugin dir with mochila.lock [default: .]

Options:
  -h, --help  Print help
```

