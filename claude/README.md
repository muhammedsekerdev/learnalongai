# LearnAlongAI

Learn while AI writes your code.

Claude writes code. LearnAlongAI asks you one question about it, on a card above the message box. Known topics come back after 1, 2, 4 … 32 days. After 7 right answers a topic is green. Press Pause on a card or on the panel, and no question comes for 5 minutes, up to a month.

It is a Claude Code plugin for the Code tab of the Claude desktop app. It uses the same questions and the same rules as LearnAlongAI in other editors.

## Install

Run this in a terminal (Claude Code 2.1.292 or later), then open a new session in the Claude desktop app:

```
claude plugin install learnalongai --marketplace muhammedsekerdev/learnalongai
```

The install shows a warning that the plugin may approve or rewrite tool calls. It does neither: it only reads what Edit and Write changed, after the change.

To update it later, run `claude plugin update learnalongai@learnalongai` in a terminal.

## Try it

1. Type `/learnalongai`, choose ".NET Developer" and the Junior rank. The skill tree opens.
2. Ask Claude: "In Orders.cs, return the unpaid orders, oldest first, with LINQ." A question about LINQ comes on a card.
3. Ask Claude: "Register OrderStore in Program.cs for dependency injection." A question about service lifetimes comes.
4. Click a gem in the tree to get a question about that topic without any code.

## Use

- `/learnalongai` opens the panel: your score and your roadmap as a skill tree. Choose a rank, click a gem for a question, change the language (Turkish or English), sign in. "Enlarge the tree" shows all of it.
- You can use it without signing in. With GitHub sign-in, your progress is the same in all code editors and IDEs where you use LearnAlongAI, and your answers count in the ranking.

## Privacy

- It reads only the files Claude changes with Edit and Write. It does not read your messages, Claude's answers or other tools.
- It skips files like `.env`, keys and secrets. A line that looks like a password is shown as `…`.
- The code on a card is only in memory. It is never written to disk.
- If you sign in, it takes your GitHub name, GitHub ID and picture. It asks for no other permission. The picture comes from `avatars.githubusercontent.com`, straight to your computer; it is not sent to our server.
- The server gets: your sign-in, your card answers, your progress and which badges you make public. Like any website, it also sees your IP address. It never gets code, file names or project names.
- A badge is private until you make it public in the panel. Then everyone with its address sees your GitHub name and picture, your roadmap and rank, and your progress or the date you earned it. You can make it private again at any time. The plugin never writes to your GitHub.
- "Leave the ranking" in the panel deletes your account, progress, answers and badges from the server. The progress on your computer stays.
- Your key is encrypted by Windows for your user. On macOS and Linux you can't sign in yet; the rest works.
- The questions are ready-made. No AI is asked, and it uses no tokens.

Privacy policy: https://learnalongai.muhammedseker.net/privacy/

## Limits

- Files changed with a terminal command bring no question.
- It works in local sessions, not in cloud, SSH or WSL sessions.

## If something is wrong

- No question comes: choose a roadmap with `/learnalongai`, and check that Pause is off.
- "Questions can't be downloaded right now": the first time, it needs the internet. It tries again by itself.
- Sign-in does not finish: start it again from the panel. A sign-in stays open for 15 minutes.
- Something else: https://github.com/muhammedsekerdev/learnalongai/issues

## Build

You need Rust with the `wasm32-unknown-unknown` target, and Node.

```
node build.mjs
claude plugin validate .
claude plugin test .
```

`engine/` calls the shared rules in `../extension/engine`. `build.mjs` makes `hooks/learnalongai.wasm` from it, and `assets/logo.svg` from `hooks/logo.ts`.
