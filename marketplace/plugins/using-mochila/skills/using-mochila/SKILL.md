---
name: using-mochila
description: Keep one coding-agent setup in every agent, or build one plugin for all of them, with Mochila. Use when the user wants the same instructions, skills, MCP servers or hooks in several coding agents, or wants to write, build, install, evaluate or import a Mochila plugin or marketplace.
---

Mochila is a compiler. You author a capability once in upstream-standard formats and Mochila compiles it to each harness's native plugin layout (Claude Code, Codex, Cursor, Copilot, OpenCode, Antigravity), plus skills only for Zed, Gemini, Amp and Aider. The author writes standards; the adapter for each harness is the only place that knows that harness's quirks.

## The user's own setup in every agent

```sh
mochila import ~/.claude --out my-setup     # the agent they've set up best: ~/.codex, ~/.cursor, ...
mochila apply my-setup --dry-run            # show the user this, and wait for their OK
mochila apply my-setup                      # write it into every agent's own config
mochila unapply com.imported/my-setup       # take it all out again
```

Import lists the keys it left out as `${NAME}` references; the user sets those in their shell. Afterwards, edit the files in `my-setup` and apply again, never the copies. In a repo, `mochila apply --scope project` writes the project's files from its `mochila.yaml`.

## The two things you author

- A skill is a directory with a `SKILL.md` (YAML frontmatter `name` + `description`, then a Markdown body of instructions). This file is itself a skill.
- An MCP server is a directory with a `server.json` (the MCP Registry standard). Mochila derives each harness's runnable config from it.

A plugin groups components and is described by a `mochila.yaml`:

```yaml
name: my-plugin
version: 0.1.0
owner: { name: You, namespace: com.example }
description: What it does.
components:
  - skill: skills/my-skill
  - mcp: mcp/my-server
```

A `marketplace.yaml` packages many plugins (the company-marketplace case).

## The workflow

```sh
mochila init my-plugin --namespace com.example       # scaffold mochila.yaml + a sample skill
mochila validate my-plugin                            # static checks (schema, namespacing)
mochila build my-plugin --out out                     # compile to every registered harness (no install)
mochila install my-plugin                              # place into every installed harness
mochila install my-plugin --target claude,codex        # install to only Claude Code and Codex
```

`mochila install` detects which harnesses are present and installs to all of them, skipping the rest and reporting what it skipped. To install to only a specific set, pass that set to `--target`: the exact command for Claude Code and Codex is `mochila install my-plugin --target claude,codex`. Force placement for an absent harness with `--all`, and install a single component with `--only my-skill`. It writes a content-addressed `mochila.lock`; `mochila update` re-places only artifacts whose hash changed, and `mochila uninstall` removes everything it placed.

Point `mochila install` at a `marketplace.yaml` instead of a plugin and it installs every plugin in the marketplace across the targets in one command. The same primitive at a larger scale.

## Evaluating and importing

- `mochila eval my-plugin` runs a component's evals against the real headless harnesses and reports per-harness PASS/FAIL, honestly marking a harness UNTESTED when it can't run.
- `mochila import --from claude ./existing-plugin` reverse-compiles an existing native plugin or marketplace into the Mochila model so you can cross-compile assets you already maintain. It reads Claude Code, Codex, Cursor, Copilot and OpenCode formats.

## Output, machine-readable

Every command takes `--quiet` (errors only), `--verbose`, and `--json` (a structured result on stdout) so you can script Mochila.

The rule of thumb: never hand-edit a generated manifest. Change the source standard and recompile. If a harness changes its format, that is one adapter's problem, not yours.
