# @michaelfromyeg/mochila-schema

JSON Schemas (draft 2020-12) for [mochila](https://github.com/michaelfromyeg/mochila)'s
manifests, for editor autocomplete and validators:

```yaml
# yaml-language-server: $schema=https://unpkg.com/@michaelfromyeg/mochila-schema@3/dist/schemas/mochila-yaml.schema.json
```

The others are `marketplace-yaml`, `mochila-lock`, `cases-yaml`, `hooks-json` and
`settings-yaml` (`.schema.json` each). Since 2.0 this package holds only the schemas;
mochila itself is a single binary (`brew install michaelfromyeg/tap/mochila`).
