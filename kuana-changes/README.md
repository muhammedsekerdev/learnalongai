# What LearnAlongAI needs from Kuana

LearnAlongAI is an ordinary Kuana extension: it asks its questions with Kuana's own view, panel and pick list. One thing is
missing in Kuana 0.6.0: an extension can't know what an AI agent does. `agent-events.patch` adds three events:

- `agent-started`: an agent begins to work on a prompt.
- `agent-edited`: an agent changed a file.
- `agent-finished`: the agent's turn ended, with the list of files it changed.

They tell the session, the agent's name and the paths of the files. They don't tell the code, the prompt or the agent's
answer, and they leave out files such as `.env` or keys. An extension needs the `workspace-files` permission for them, so
the user is asked first. LearnAlongAI then reads the changed file itself.

## Try it

```bash
git clone --branch v0.6.0 https://github.com/berkayakin/kuana-editor
cd kuana-editor
git apply --ignore-whitespace ../learnalongai/kuana-changes/agent-events.patch
cargo build
```

Kuana's own guide says what you need to build it.

The patch changes files of [Kuana](https://github.com/berkayakin/kuana-editor), and `extension/wit/kuana.wit` is a
copy of its extension interface. Kuana is under MIT or Apache 2.0; its MIT license is in [LICENSE-MIT](LICENSE-MIT).
