# LearnAlongAI

Learn while AI writes your code.

Claude writes code. LearnAlongAI asks you one question about it, on a card above the message box. Known topics come back after 1, 2, 4 … 32 days. After 7 right answers a topic is green. Press Pause on a card or on the panel, and no question comes for 5 minutes, up to a month.

It is a Claude Code plugin for the Code tab of the Claude desktop app. It uses the same questions and the same rules as LearnAlongAI in other editors.

## Use

- `/learnalongai` opens the panel: your score and your roadmap as a skill tree. Choose a rank, click a gem for a question, change the language (Turkish or English), sign in. "Enlarge the tree" shows all of it.
- You can use it without signing in. With GitHub sign-in, your progress is the same in all code editors and IDEs where you use LearnAlongAI, and your answers count in the ranking.

## Privacy

- It reads only the files Claude changes with Edit and Write. It does not read your messages, Claude's answers or other tools.
- It skips files like `.env`, keys and secrets. A line that looks like a password is shown as `…`.
- The code on a card is only in memory. It is never written to disk.
- If you sign in, it takes your GitHub name, GitHub ID and picture. It asks for no other permission. The picture comes from `avatars.githubusercontent.com`, straight to your computer; it is not sent to our server.
- The server gets: your sign-in, your card answers, your progress. It never gets code, file names or project names.
- A badge is private until you make it public in the panel. Then everyone with its address sees your GitHub name and picture, your roadmap and rank, and your progress or the date you earned it. You can make it private again at any time. The plugin never writes to your GitHub.
- Your key is encrypted by Windows for your user. On macOS and Linux you can't sign in yet; the rest works.
- The questions are ready-made. No AI is asked, and it uses no tokens.

## Limits

- Files changed with a terminal command bring no question.
- It works in local sessions, not in cloud, SSH or WSL sessions.

## Build

You need Rust with the `wasm32-unknown-unknown` target, and Node.

```
node build.mjs
claude plugin validate .
claude plugin test .
```

`engine/` calls the shared rules in `../extension/engine`. `build.mjs` makes `hooks/learnalongai.wasm` from it, and `assets/logo.svg` from `hooks/logo.ts`.
