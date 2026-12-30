# What Dojo needs from Kuana

Dojo needs three things that Kuana does not have yet. `dojo-needs.patch` adds them to Kuana 0.6.0.

1. **Follow the agent:** an extension can hear when an AI agent starts, changes a file and finishes.
2. **Show a card:** an extension can show a question card under the agent's chat.
3. **Show a map:** an extension can draw a skill map in a tab.

The user must say yes before an extension can follow the agent.

## Try it

```bash
git clone --branch v0.6.0 https://github.com/berkayakin/kuana-editor
cd kuana-editor
git apply --ignore-whitespace ../code-dojo/kuana-changes/dojo-needs.patch
cargo build
```

Kuana's own guide says what you need to build it.

The patch changes files of [Kuana](https://github.com/berkayakin/kuana-editor), and `extension/wit/kuana.wit` is a
copy of its extension interface with our additions. Kuana is under MIT or Apache 2.0; its MIT license is in
[LICENSE-MIT](LICENSE-MIT).
