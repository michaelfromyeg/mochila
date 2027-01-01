# What Mochila still has to translate

Mochila writes one coding-agent setup into eight agents. If they all read the same files it wouldn't have to. This page lists what they already share, where they still differ, and what a common format would need to say for Mochila to stop translating.

Everything here is what Mochila writes today. The facts come from each agent's docs, its source or a real run, between December 2026 and January 2027; [harness research](harness-research.md) has the sources, and [Where things go](where-things-go.md) has every path.

| | Shared today | Still translated |
| --- | --- | --- |
| Skills | The format, and the folder in every agent but Claude Code | Claude Code gets its own copy |
| Project instructions | `AGENTS.md` | Claude Code needs a `CLAUDE.md` that imports it |
| Your own instructions | Plain Markdown | The file: seven places, and none in Cursor |
| MCP servers | The protocol | The config file, its fields, and how it refers to a key |
| Sub-agents | Mostly Markdown with a name and description | The folder, the file type, tool names and model names |
| Commands | - | A command in some agents, a skill in others, nothing in Codex |
| Hooks | Event names, roughly | Tool names, the JSON in and out, and how a hook blocks |

## What already works

Skills are the good example. One `SKILL.md` in `~/.agents/skills` is read by Codex, Copilot CLI, Cursor, OpenCode, pi and Antigravity, with nothing to convert. (oh-my-pi reads that folder too, after its own.) A shared format and a shared place to put it was enough.

[Agent Plugins](https://agent-plugins.org) does the same for packaging skills and MCP servers, and its 1.1.0 adds hooks. What follows is mostly outside it: some of it isn't in the format yet, and some is about a person's own config rather than a plugin.

## A key for an MCP server

Here is one server, GitHub's, with its token in an environment variable:

| Agent | How it refers to `GITHUB_TOKEN` |
| --- | --- |
| Claude Code, Copilot CLI, pi, oh-my-pi | `"Authorization": "Bearer ${GITHUB_TOKEN}"` |
| Cursor | `"Authorization": "Bearer ${env:GITHUB_TOKEN}"` |
| OpenCode | `"Authorization": "Bearer {env:GITHUB_TOKEN}"` |
| Codex | `bearer_token_env_var = "GITHUB_TOKEN"` |
| Antigravity | It can't. Mochila skips the server |
| Agent Plugins 1.0.0 and 1.1.0 | It can't. Clients must not expand anything in a header |

Copy the wrong one and the agent can send the text `${GITHUB_TOKEN}` as the token. The other way out is pasting the key into the file, which is how keys end up in git.

The entry around it differs too: `mcpServers`, `mcp` or a TOML table, and a remote server is `"type": "http"`, `"type": "remote"` or no type at all.

What would close it: a way to say "this header comes from a secret named `GITHUB_TOKEN`", without saying where the client keeps it.

## Sub-agents

The prompt carries over. The settings above it don't. This is one reviewer, limited to reading, searching and running commands:

| Agent | File | Tools | Model |
| --- | --- | --- | --- |
| Claude Code, Cursor, oh-my-pi | `reviewer.md` | `Read, Grep, Bash` | `sonnet` |
| Copilot CLI | `reviewer.agent.md` | `Read, Grep, Bash` | Its own names. One it doesn't know stops the sub-agent |
| Antigravity | `reviewer.md` | `read_file, grep_search, run_command` | `inherit, flash_lite, flash, pro` |
| OpenCode | `reviewer.md`, with `mode: subagent` | Mochila leaves them out: a Claude Code list means something else there | Left out for the same reason |
| Codex | `reviewer.toml`, with the prompt in `developer_instructions` | Left out | Left out |
| pi | No sub-agents | - | - |

What would close it: a Markdown file with `name`, `description` and the prompt, which most of them nearly read already. Tools and models can stay with each agent, as long as a client says when it ignores a limit. A reviewer that was read-only in one agent shouldn't quietly be able to write in another. There's an open discussion about this for [Agent Plugins](https://github.com/agentplugins/agent-plugins-spec/discussions/91).

## Your own instructions

In a project, `AGENTS.md` has nearly won. In your home directory the same text goes to seven different files:

```text
~/.claude/CLAUDE.md
~/.codex/AGENTS.md
~/.copilot/copilot-instructions.md
~/.config/opencode/AGENTS.md
~/.pi/agent/AGENTS.md
~/.omp/agent/AGENTS.md
~/.gemini/GEMINI.md
```

Cursor keeps them in its settings screen, where no tool can write them.

What would close it: one agreed place, such as `~/.agents/AGENTS.md`, next to the skills folder most of them already read.

## Hooks

Hooks look the closest and are the riskiest to copy, because a guard that doesn't load or doesn't block fails silently.

- Codex takes Claude Code's format as it is, but ignores an event it doesn't have without saying so.
- Cursor renames events and tools (`Stop` is `stop`, `Bash` is `Shell`).
- Antigravity has four events and different JSON in both directions. Mochila runs each hook through a small script that translates.
- In OpenCode, pi and oh-my-pi a hook is code, not config, so there is nothing to write.
- In Claude Code, exit code 2 blocks a tool call. In Agent Plugins 1.1.0 any non-zero exit is a failed hook with no decision, so a guard has to answer in JSON instead.

Agent Plugins 1.1.0 settles most of this for new hooks: five events, one JSON contract, and a portable description of common tool calls. What's left is for agents to support it. Codex 0.180, Cursor 2026.12.29 and VS Code 1.151 still know only 1.0.0.

## Commands

A saved prompt you run by name is a command file in Claude Code, Cursor, OpenCode, pi and oh-my-pi. In Copilot CLI and Antigravity, Mochila writes it as a skill with `disable-model-invocation: true`. Codex removed custom commands in 0.118.

What would close it: agreeing that a command is a skill only a person can start. The pieces are already there.

## If all of this closed

Mochila would be a much smaller tool, which is the point. Importing a setup you already have, keeping machines in sync and testing a plugin in real agents would still be useful. Converting the same text eight ways wouldn't.

Something here wrong or out of date? [Open an issue](https://github.com/michaelfromyeg/mochila/issues).
