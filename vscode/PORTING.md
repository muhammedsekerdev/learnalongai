# The same rules in another editor

What an extension for another editor needs to know. The numbers are in the code named beside them; when they change there, change them everywhere.

## The rules: learnalongai.wasm

`../claude/hooks/learnalongai.wasm`, made by `node ../claude/build.mjs` from `../claude/engine`. It imports nothing: no file, no clock, no network. JSON goes in, JSON comes out ([src/rules.ts](src/rules.ts)):

1. `at = room(length)`: room for the request. Write its UTF-8 bytes into `memory` there.
2. `out = call(at, length)`: takes the request back. At `out` is the length of the reply (4 bytes, little-endian), then the reply.
3. Copy it, then `done(out, length of the reply)`.

The reply is `{ "ok": … }` or `{ "error": "…" }`. `memory` may have moved after each step: look it up again. One call at a time. It keeps the list and the packs until the next `open` or `add`; all else is given each time.

| `call` | With | `ok` |
| --- | --- | --- |
| `open` | `index`: the text of `index.json` | `{ tracks, ranks }`, to choose from |
| `needs` | `tracks` | `[{ id, sha256, here }]`: the packs, and whether each is in |
| `add` | `id`, `text` of the pack, byte for byte as downloaded | `null`; an error when its checksum isn't the one in the list |
| `private` | `paths`, `root` | a boolean for each: true, never open it |
| `pick` | `tracks`, `progress`, `today`, and `path`, `root`, `hunks` for a question about code, or `topic` for one topic, or neither for what's next | the question, or `null` |
| `answer` | `progress`, `topic`, `question`, `choice`, `aboutCode`, `today` | `{ right, from, to, gained, inDays, green, repeats, progress }`: keep `progress` |
| `view` | `tracks`, `progress`, `today` | the score, what's due, and the trees |

- `tracks`: `[{ "track": "backend", "language": "dotnet", "rank": "junior" }]`; `language` may be `null`.
- `today`: whole days since 1970, UTC.
- `path` is from the project's folder on, `root` is that folder. Give both: with `~/.ssh` open as the project, only `root` tells.
- `hunks`: `[{ "line": 1, "lines": ["-old", "+new"] }]`. Give the whole old text as `-` lines and the whole new text as `+` lines. The rules hide passwords in both and then find what differs, so the editor needs no diff of its own.
- `pick` answers `code: { line, lines }`: the lines to show, each beginning with ` `, `+` or `-`. Show these, never the file's own.
- `choice` and `answer` are places in `options` as they came. Mix the order only on the screen.

## Which code it asks about ([src/changes.ts](src/changes.ts))

1. Files written close together are one change: it's looked at after 1.5 seconds of quiet, and after 10 seconds at the latest.
2. While Git writes (`index.lock` is there, and younger than 5 minutes), wait again.
3. Left out by path: `.git`, `.hg`, `.svn`, `.vs`, `.idea`, `node_modules`, `bower_components`, `vendor`, `obj`, `venv`, `__pycache__` and lock files. Without Git also `bin`, `build`, `dist`, `out` and `target`.
4. Then `private`, before the file is opened. Then what Git ignores.
5. More than 20 files left: a program did it. No question, and forget what was known of them.
6. Not read: over 200,000 characters, or with a zero byte.
7. Line ends become `\n` and the BOM goes, in both texts, before anything is compared: Git on Windows writes other line ends than it keeps.
8. The same as in the last commit: a checkout, a pull or an undo brought it. No question.
9. What's new is found against the text last seen, else the last commit, else nothing for a file just made. A file that was there before, without Git: remember it and ask nothing.
10. More than 1,000 lines gone and more than 1,000 new: a program wrote it over. To compare them would take seconds.

Remember what each file said after every look, also when it brought no question. Keep it in memory only.

## When a question comes ([src/app.ts](src/app.ts))

- By itself, one 10 minutes after the last came, was answered or was closed, at the earliest. New code in between waits for that moment.
- Never in place of one that waits for an answer. Only one that isn't about code gives way to one that is, and only while nobody sees it.
- The last written file first. If no file fits a topic: a repeat, else the next basic question.
- It never opens the view or takes the focus. It says so in the status bar.

## Pausing ([src/pause.ts](src/pause.ts), [src/app.ts](src/app.ts))

- Eight times: 5 and 30 minutes, 1, 2, 8 and 24 hours, 1 week, 1 month (30 days). The view shows them and sends `{ "do": "pause", "ms": … }` or `{ "do": "resume" }`.
- Keep `pausedUntil` (milliseconds since 1970) in the file all windows share, never on the server. Read it there right before a question comes by itself: another window may have changed it.
- When it begins, the card and the code in memory go. Code written meanwhile is not kept for later.
- A question the user asks for comes all the same.
- Afterwards new code brings a question at once: the 10 minutes don't count from before.
- Give the view `pausedUntil` in `Shown`, or 0. It counts the time left itself; send a new `Shown` when it's over.
- In Node a timer of more than 24.8 days fires at once, so for a month look again once a day.

## The view (`dist/view.js`, `dist/view.css`)

After `node build.mjs` they work in any browser of today's Chromium:

- The page: `<main id="app"></main>`, the style and the script. `<body class="large">` for the wide one.
- Before the script, set `window.learnalongai = { postMessage(done) { … } }`. `getState()` and `setState(here)` are optional: they keep the open branch and the place while the view is hidden.
- The view sends `Done` and gets `Shown` ([src/types.ts](src/types.ts)) as a `message` event of the window. It sends `{ "do": "ready" }` first; answer with a `Shown`, and send another after every change.
- The colors are the `--vscode-…` variables named in [src/view/view.css](src/view/view.css). Give each a value of your theme.
- Keep the policy of `src/extension.ts`: scripts only by nonce, pictures only from `data:` and `https://avatars.githubusercontent.com`. Check what comes in: open only `https://` links and only the card's own file.

## Signing in ([src/server.ts](src/server.ts), [src/kept.ts](src/kept.ts))

- Count an answer and note it for the server in one write. Two windows write the same file, so lock it and read it again before each change.
- Right after signing in, send the progress first, and drop the waiting answers that are in it. If they're sent too, they count twice.
- Take the server's record only when no answer came meanwhile.
- The key goes only to `https://` or `127.0.0.1`, and into the editor's own store of secrets, never into a file of yours.
- `{ "do": "leave" }` comes only after the user said yes in the view: `DELETE /me`, 204 when it's done. Let a running sync end first, then forget the key and keep the progress. A 401 doesn't tell whether the account is gone, so don't say that it is.
