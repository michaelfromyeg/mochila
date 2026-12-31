# Getting started

## Install

```sh
brew install michaelfromyeg/tap/mochila    # macOS and Linux
```

On Windows, or without Homebrew, download the binary from the [releases](https://github.com/michaelfromyeg/mochila/releases) and put it on your PATH. It's called `moch` too, for less typing; on Windows, add `Set-Alias moch mochila` to your `$PROFILE`.

Then pick a path: [your own setup](#your-setup-in-every-agent), [a repo's](#a-repos-setup) or [a plugin for other people](#a-plugin-for-other-people).

## Your setup in every agent

Start from the agent you've set up best. This reads its config and changes nothing in it:

```sh
mochila import ~/.claude --out my-setup     # or ~/.codex, ~/.cursor, ~/.copilot, ...
```

Starting from nothing? `mochila init my-setup` makes one with a sample skill.

`my-setup` is a folder of plain files: `AGENTS.md`, `skills/`, `agents/`, `mcp/`, and a `mochila.yaml` that lists them. Look at what applying it would do, then do it:

```console
$ mochila apply my-setup --dry-run
  write  ~/.claude/skills/hello/SKILL.md
  write  ~/.agents/skills/hello/SKILL.md
  write  ~/.omp/agent/skills/hello/SKILL.md
com.example/my-setup: would make 3 change(s)

$ mochila apply my-setup
```

`~/.agents/skills` is one folder that Codex, Copilot, Cursor, OpenCode, pi and Antigravity all read. Restart an agent that was open, and the skill is there.

From then on, edit `my-setup` and apply again. Keep it in git and run the same command on your other machines.

- If import listed keys such as `GITHUB_TOKEN`, set them in your shell first. See [keys for MCP servers](apply.md#keys-for-mcp-servers).
- To take it all out: `mochila unapply com.imported/my-setup`. `mochila unapply` alone lists what's applied.
- To leave an agent out: `--target claude,codex` names the ones you want.

Next: [everything apply does](apply.md), and [where each file goes](where-things-go.md).

## A repo's setup

The same thing for everyone who works in a repo, whichever agent they use. Put a `mochila.yaml` at its root:

```yaml
name: my-repo
version: 0.1.0
owner: { name: Me, namespace: com.example }
components:
  - instructions: AGENTS.md
  - skill: agents/skills/review
```

```console
$ mochila apply --scope project
  write  CLAUDE.md
  link   .claude/skills/review
  link   .agents/skills/review
  link   .omp/skills/review
com.example/my-repo: made 4 change(s)
```

Commit what it wrote, with `.mochila/applied.json`. In CI, `mochila apply --scope project --check` fails when the files no longer match `mochila.yaml`.

Next: [project scope](apply.md#project-scope).

## A plugin for other people

```console
$ mochila init my-plugin --namespace com.example
$ mochila validate my-plugin
com.example/my-plugin: valid (1 components)

$ mochila build my-plugin --out out --target claude,codex
Built com.example/my-plugin -> out/
  claude: 3 files (catalog at out/claude)
  codex: 4 files (catalog at out/codex)
```

Each folder in `out` is a marketplace in that agent's own format, with your plugin in it. To try the plugin in the agents on this machine:

```sh
mochila install my-plugin --scope user
mochila uninstall --scope user --plugin my-plugin
```

`install` first prints what the plugin contains, including every script and MCP server, and it never runs plugin code itself. `mochila eval my-plugin` runs the plugin's evals in the real agents.

Next: [authoring](authoring.md), and [plugins and marketplaces](concepts.md).

## Tab completion

Homebrew sets this up. Otherwise, load it from your shell's startup file:

```sh
eval "$(mochila completions bash)"          # ~/.bashrc
source <(mochila completions zsh)           # ~/.zshrc, after compinit
mochila completions fish | source           # ~/.config/fish/config.fish
```

```powershell
mochila completions powershell | Out-String | Invoke-Expression   # $PROFILE
```
