# Mochila

Set up your coding agents once, and every one of them gets it. Mochila keeps one copy of your instructions, skills, sub-agents, commands, MCP servers and hooks, and writes it into Claude Code, Codex, Cursor, Copilot CLI, OpenCode, Antigravity, pi and oh-my-pi, each in its own format.

```sh
brew install michaelfromyeg/tap/mochila
mochila import ~/.claude --out my-setup     # start from the agent you've set up best
mochila apply my-setup --dry-run            # see what would change
mochila apply my-setup                      # every other agent has it too
```

[Get started](getting-started.md), or paste this into the agent you're in:

```text
Set up Mochila for me: https://github.com/michaelfromyeg/mochila
Install it, then import the setup of the agent I use most with "mochila import".
Show me what "mochila apply --dry-run" would change, and wait for my OK before you apply it.
```

## Your setup

- [Getting started](getting-started.md)
- [Your setup in every agent](apply.md): import, apply, keys, sign-ins, projects
- [Where things go](where-things-go.md): every file, for every agent

## Plugins for other people

- [Authoring](authoring.md): everything `mochila.yaml` can say
- [Plugins and marketplaces](concepts.md)

## Reference

- [Every command](cli.md)
- [What it's tested on](tested.md)
- [Architecture](architecture.md), [adding an agent](writing-adapters.md) and [what each agent reads](harness-research.md)

[Mochila on GitHub](https://github.com/michaelfromyeg/mochila)
