# Where things go

What `mochila apply` writes for each agent, by kind of component. `<name>` is the component's own name. A dash means the agent has no place for it, and apply skips it (`--verbose` lists what it skipped).

## Skills

| Agent | Your setup | A project's |
| --- | --- | --- |
| Claude Code | `~/.claude/skills/<name>/` | `.claude/skills/<name>/` |
| Codex, Copilot CLI, OpenCode, pi | `~/.agents/skills/<name>/` | `.agents/skills/<name>/` |
| Cursor | `~/.agents/skills/<name>/` [1] | `.agents/skills/<name>/` [1] |
| oh-my-pi | `~/.omp/agent/skills/<name>/` | `.omp/skills/<name>/` |
| Antigravity | `~/.gemini/config/skills/<name>/` [2] | `.agents/skills/<name>/` |

## Sub-agents

| Agent | Your setup | A project's |
| --- | --- | --- |
| Claude Code | `~/.claude/agents/<name>.md` | `.claude/agents/<name>.md` |
| Codex | `~/.codex/agents/<name>.toml` | `.codex/agents/<name>.toml` |
| Cursor | `~/.cursor/agents/<name>.md` [1] | `.cursor/agents/<name>.md` [1] |
| Copilot CLI | `~/.copilot/agents/<name>.agent.md` | `.github/agents/<name>.agent.md` |
| OpenCode | `~/.config/opencode/agents/<name>.md` | `.opencode/agents/<name>.md` |
| oh-my-pi | `~/.omp/agent/agents/<name>.md` | `.omp/agents/<name>.md` |
| Antigravity | `~/.gemini/config/agents/<name>.md` | `.agents/agents/<name>.md` |
| pi | - | - |

## Commands

| Agent | Your setup | A project's |
| --- | --- | --- |
| Claude Code | `~/.claude/commands/<name>.md` | `.claude/commands/<name>.md` |
| Codex | - (removed in 0.118) | - |
| Cursor | `~/.cursor/commands/<name>.md` | `.cursor/commands/<name>.md` |
| Copilot CLI | `~/.copilot/skills/<name>/` | `.github/skills/<name>/` [3] |
| OpenCode | `~/.config/opencode/commands/<name>.md` | `.opencode/commands/<name>.md` |
| pi | `~/.pi/agent/prompts/<name>.md` | `.pi/prompts/<name>.md` |
| oh-my-pi | `~/.omp/agent/commands/<name>.md` | `.omp/commands/<name>.md` |
| Antigravity | `~/.gemini/config/skills/<name>/` | `.agents/skills/<name>/` [4] |

## Instructions

| Agent | Your setup | A project's |
| --- | --- | --- |
| Claude Code | `~/.claude/CLAUDE.md` | `AGENTS.md`, and a `CLAUDE.md` that imports it |
| Codex | `~/.codex/AGENTS.md` | `AGENTS.md` |
| Cursor | - (only in its settings screen) | `AGENTS.md` |
| Copilot CLI | `~/.copilot/copilot-instructions.md` | `AGENTS.md` |
| OpenCode | `~/.config/opencode/AGENTS.md` | `AGENTS.md` |
| pi | `~/.pi/agent/AGENTS.md` | `AGENTS.md` |
| oh-my-pi | `~/.omp/agent/AGENTS.md` | `AGENTS.md` |
| Antigravity | `~/.gemini/GEMINI.md` | `AGENTS.md` |

## MCP servers

| Agent | Your setup | A project's |
| --- | --- | --- |
| Claude Code | `~/.claude.json` | `.mcp.json` |
| Codex | `~/.codex/config.toml` | `.codex/config.toml` |
| Cursor | `~/.cursor/mcp.json` | `.cursor/mcp.json` |
| Copilot CLI | `~/.copilot/mcp-config.json` | `.mcp.json` [3] |
| OpenCode | `~/.config/opencode/opencode.json` | `opencode.json` |
| pi | `~/.pi/agent/mcp.json` | `.pi/mcp.json` |
| oh-my-pi | `~/.omp/agent/mcp.json` | `.omp/mcp.json` |
| Antigravity | `~/.gemini/config/mcp_config.json` | `.agents/mcp_config.json` |
| Claude Desktop | `claude_desktop_config.json` (local servers only) | - |

Codex, pi and Antigravity don't speak SSE. Claude Desktop's remote servers are connectors added in the app. Its config is in `~/Library/Application Support/Claude` on macOS; from WSL, mochila configures the one in the Windows profile, where its commands run on Windows.

## Hooks

| Agent | Your setup | A project's |
| --- | --- | --- |
| Claude Code | `~/.claude/settings.json` | `.claude/settings.json` |
| Codex | `~/.codex/hooks.json` | `.codex/hooks.json` |
| Cursor | `~/.cursor/hooks.json` [1] | `.cursor/hooks.json` [1] |
| Copilot CLI | `~/.copilot/hooks/mochila.json` | `.github/hooks/mochila.json` [3] |
| Antigravity | `~/.gemini/config/hooks.json` | `.agents/hooks.json` |
| OpenCode, pi, oh-my-pi | - (their hooks are code, not config) | - |

## Notes

1. Cursor also reads Claude Code's skills, agents and hooks and the shared `.agents/skills` (its third-party import setting, on by default and always on in its CLI). When the same apply writes those for another agent, Cursor gets nothing extra, or it would list each skill twice and run each hook twice.
2. Antigravity also reads `~/.agents/skills`, so it gets no copy of a skill the same apply writes there.
3. In a project, Copilot CLI also reads Claude Code's commands, hooks and `.mcp.json` (it reads nothing in `~/.claude`). When the same apply writes those for Claude Code, Copilot gets nothing extra, or each hook would run twice.
4. Codex, Copilot, Cursor, OpenCode, pi and oh-my-pi would load a skill in `.agents/skills` as one of theirs, so mochila skips the command when the same apply writes for any of them.

## What changes on the way

- Cursor: hook events and the tools in a matcher get Cursor's names (`Stop` -> `stop`, `Bash` -> `Shell`, `Edit` -> `Write`). It has no event for `Notification`. Its `.cursor/rules/*.mdc` files are left to you, since mochila has no equivalent of their glob and description modes.
- Copilot CLI: a command becomes a skill that runs only when you type its name. `copilot -p "/name"` can't run one; an interactive session can. A sub-agent's `model` is left out, since Copilot's names differ and one it doesn't know stops the sub-agent; set `native.copilot.model` to choose one.
- OpenCode: agents and commands keep only the frontmatter it reads (`description`, and `mode: subagent` for an agent), since a Claude Code `tools` list or model id means something else there. MCP servers go in an `opencode.json` mochila owns; OpenCode merges it with an `opencode.jsonc` beside it, so a commented config of yours is never rewritten. It has no plugins to install into, so `mochila install` skips it.
- Antigravity: a command becomes a skill that runs only when you type its name.

### Antigravity's hooks

Antigravity's sub-agents, commands and hooks are translated as they are in its plugins: its own tool names, only its own model tiers, and only the hook events it has (`SessionStart`, `PreToolUse`, `PostToolUse`, `Stop`). It runs a hook in the directory that holds `hooks.json`, not in the project, so a hook that needs the project should use `$CLAUDE_PROJECT_DIR`.

Antigravity's hooks also get different JSON on stdin and answer in different JSON, so mochila runs each one through a small script (`mochila-hooks/<plugin>.sh`, next to `hooks.json`; it needs `sh` and `awk`). A hook written for Claude Code then works as it does there:

- It gets `tool_name` and `tool_input` (for `Bash`, `Read`, `Write` and `Edit`, with Claude Code's argument names) and `$CLAUDE_PROJECT_DIR`.
- In `PreToolUse`, exit code 2 or a `permissionDecision` of `deny` blocks the call, and `ask` asks the user.
- In `Stop`, exit code 2 or `"decision": "block"` keeps the agent going.
- In `SessionStart`, what it prints, or its `additionalContext`, reaches the model.

What a `PostToolUse` hook prints is ignored, a changed input (`updatedInput`) is too, and a matcher for MCP tools (`mcp__...`) doesn't match. On Windows, Antigravity runs hooks with `cmd.exe`, so `mochila apply` writes the command as it is: a guard doesn't block there.
