# Getting started

This walks through the full Phase 0 loop with the Claude Code adapter.

## Installing the CLI

Install the standalone binary with Homebrew (macOS and Linux):

```sh
brew install michaelfromyeg/tap/mochila
```

or download one from the [releases](https://github.com/michaelfromyeg/mochila/releases)
(on Windows, `mochila-<version>-windows-x64.zip`, with `mochila.exe` inside).
To run it from a checkout of this repo instead, with a Rust toolchain:

```sh
cargo build -p mochila          # then use target/debug/mochila wherever this guide says mochila
```

The macOS and Linux packages install it as `moch` too, for less typing. On Windows, add
`Set-Alias moch mochila` to your `$PROFILE`.

Homebrew installs tab completion for bash, zsh and fish with the binary. Otherwise, load it
from your shell's startup file:

```sh
eval "$(mochila completions bash)"          # ~/.bashrc
source <(mochila completions zsh)           # ~/.zshrc, after compinit
mochila completions fish | source           # ~/.config/fish/config.fish
```

```powershell
mochila completions powershell | Out-String | Invoke-Expression   # $PROFILE
```

Optional: the `claude` CLI, to run `claude plugin validate` on generated output.

## 1. Scaffold a plugin

```sh
mochila init my-plugin --namespace com.example
```

Creates `my-plugin/mochila.yaml` and a sample `skills/hello/SKILL.md`. `init` never clobbers
an existing plugin.

## 2. Validate

```sh
mochila validate my-plugin
# com.example/my-plugin: valid (1 components)
```

`validate` runs the static pass: every referenced file exists, frontmatter is well-formed,
`server.json` parses, and names do not collide. Errors are path-precise and exit non-zero.

## 3. Build

```sh
mochila build fixtures/sample-plugin --out out
```

Produces, per target, an inspectable marketplace + plugin layout:

```
out/claude/.claude-plugin/marketplace.json
out/claude/plugins/sample-plugin/.claude-plugin/plugin.json
out/claude/plugins/sample-plugin/skills/code-review/SKILL.md
out/claude/plugins/sample-plugin/mcp/weather/server.json
```

If the `claude` CLI is installed, the output validates:

```sh
claude plugin validate out/claude --strict   # exit 0
```

`build` is deterministic; the same plugin always produces identical content hashes.

## 4. Install

```sh
mochila install fixtures/sample-plugin --scope user
```

`install` prints a trust summary (components by kind, every executable artifact, every
MCP server that will run, publisher-verification state), then installs the plugin into
each harness on this machine the way that harness supports:

- Claude Code, Codex and Copilot: mochila writes the plugin as a one-plugin marketplace
  under `~/.mochila/marketplaces/<harness>/<plugin>/` and runs the harness's own commands
  (`claude plugin marketplace add ...`, then `claude plugin install
  <plugin>@mochila-<plugin>`), printing each one.
- Cursor: mochila copies the plugin to `~/.cursor/plugins/local/<plugin>/`, where Cursor
  loads local plugins.

It records every file and the scope in `~/.mochila/mochila.lock`. `mochila update` rewrites what
changed and reinstalls it; `mochila uninstall` reverses both. At `--scope project`, only
Claude Code installs plugins per project (mochila uses its `local` scope, since Claude
records the marketplace's absolute path); the other harnesses are skipped with a
pointer to `mochila apply --scope project`.

Install never executes plugin code. It is strictly fetch, compile, place.
Executable and passthrough artifacts are placed disabled; enabling them is a separate
explicit opt-in (spec §11).

## The sample plugin

`fixtures/sample-plugin` is the canonical end-to-end fixture:

```
mochila.yaml                         # 2 components: a skill + an MCP server
skills/code-review/SKILL.md       # standard SKILL.md, stored verbatim
mcp/weather/server.json           # MCP-standard server.json, stored verbatim
evals/code-review.cases.yaml      # eval cases (run in a later phase)
```

The weather `server.json` declares an npm package; the Claude adapter derives an inline
`mcpServers` entry (`npx -y @acme/weather-mcp@1.0.0`) in the generated `plugin.json`.
