<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/logo-dark.svg">
    <img src="docs/assets/logo.svg" alt="" width="44">
  </picture>
  Mochila
</h1>

One place for all your coding agents' config.

Claude Code, Codex, Cursor and the rest all keep their setup in different files, in different formats. Mochila takes the setup from the one you've already configured, and writes it out for the rest: instructions, skills, sub-agents, commands, MCP servers and hooks.

![mochila import reads a Claude Code setup, and mochila apply writes it into eight other agents' config](docs/assets/demo.gif)

```sh
mochila import ~/.claude --out my-setup    # start from the setup you have
mochila apply my-setup --dry-run           # see what would change
mochila apply my-setup                     # write it into every other agent
```

You can start from any of them (`~/.codex`, `~/.cursor` and so on). `my-setup` is a folder of plain files, so keep it in git, edit it there, and apply again when it changes.

## Install

```sh
brew install michaelfromyeg/tap/mochila    # macOS and Linux
```

It's one small binary, installed as `moch` too. For Windows, or without Homebrew, take one from the [releases](https://github.com/michaelfromyeg/mochila/releases) and put it on your PATH.

Or ask the agent you're in to do it. Paste this:

```text
Set up Mochila for me: https://github.com/michaelfromyeg/mochila
Install it, then import the setup of the agent I use most with "mochila import".
Show me what "mochila apply --dry-run" would change, and wait for my OK before you apply it.
```

## What goes where

|  | Instructions | Skills | Sub-agents | Commands | MCP servers | Hooks |
| --- | --- | --- | --- | --- | --- | --- |
| Claude Code | yes | yes | yes | yes | yes | yes |
| Codex | yes | yes | yes | - | yes | yes |
| Cursor | in projects | yes | yes | yes | yes | yes |
| Copilot CLI | yes | yes | yes | as skills | yes | yes |
| OpenCode | yes | yes | yes | yes | yes | - |
| Antigravity | yes | yes | yes | as skills | without keys | yes |
| pi | yes | yes | - | yes | yes | - |
| oh-my-pi | yes | yes | yes | yes | yes | - |
| Claude Desktop | - | - | - | - | local ones | - |

A dash means the agent has no such thing, or none a file can hold. Mochila tells you when it leaves something out. It can also set the model, permission mode and tool rules where an agent has them; see [settings](docs/authoring.md#settings-components).

It works for a repo too. `mochila apply --scope project` writes `.claude/`, `.codex/`, `AGENTS.md` and the rest from one `mochila.yaml`, and `--check` fails CI when they drift.

## What happens to the config you already have

Mochila adds its own entries and leaves the rest of the file alone, comments included. If it has to replace a file, it keeps a backup. `mochila apply --dry-run` lists every change without making any, and `mochila unapply` removes what Mochila added, except files you've edited since.

If an MCP server has a key written in its config, `import` replaces it with a variable like `${GITHUB_TOKEN}` and tells you to set it. For servers you sign in to, like Linear, `mochila mcp login` signs you in once for all your agents.

If a paragraph is only for one agent, wrap it in `<!-- mochila:only codex -->` and `<!-- mochila:end -->`.

## Making a plugin for other people

The same source compiles to a plugin and a marketplace for each agent, with nothing to write by hand per format:

```sh
mochila init my-plugin         # mochila.yaml and a sample skill
mochila build my-plugin        # a native plugin and catalog for each agent
mochila eval my-plugin         # run it in the real agents and check what they do
```

Already have a plugin for one of them? `mochila import` reads it, and `mochila build` makes the others. It's [tested on 26 real marketplaces](docs/tested.md#tested-on-real-marketplaces), Anthropic's, OpenAI's and Cursor's among them.

## Documentation

- [Getting started](docs/getting-started.md)
- [Your setup in every agent](docs/apply.md): `import` and `apply`, keys, sign-ins, projects
- [Where things go](docs/where-things-go.md): every file, for every agent
- [What Mochila still has to translate](docs/format-gaps.md): where the agents' formats differ, and what would close each gap
- [Authoring](docs/authoring.md): everything `mochila.yaml` can say
- [Concepts](docs/concepts.md): plugins, marketplaces and how Mochila uses them
- [What it's tested on](docs/tested.md): agent versions, real marketplaces, speed
- [Every command](docs/cli.md)
- To work on Mochila: [AGENTS.md](AGENTS.md), [architecture](docs/architecture.md), [adding an agent](docs/writing-adapters.md) and [what each agent reads](docs/harness-research.md)

## The name

A _mochila_ (moh-CHEE-lah) was the leather cover that carried the Pony Express mail. At each station the rider pulled it off one horse and threw it over the next.

[mochila.michaeldemar.co](https://mochila.michaeldemar.co). MIT licensed.
