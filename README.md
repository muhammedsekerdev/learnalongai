<p align="center"><img src="claude/assets/logo.svg" width="88" alt="LearnAlongAI logo"></p>
<h1 align="center">LearnAlongAI</h1>
<p align="center"><b>Learn while AI writes your code.</b></p>
<p align="center">
  <a href="README.md"><img src="docs/readme/en-on.svg" alt="English"></a>
  <a href="README.tr.md"><img src="docs/readme/tr.svg" alt="Türkçe"></a>
</p>

Claude writes the code. LearnAlongAI asks you one short question about it. What you know grows in a skill tree, and it comes back before you forget it.

![A question about new code on the left, the skill tree on the right](docs/readme/en.png)

## Install for Claude

You need the Claude desktop app and [Claude Code](https://code.claude.com/docs/en/setup) 2.1.292 or newer.

**1.** Run this in a terminal:

```
claude plugin install learnalongai --marketplace muhammedsekerdev/learnalongai
```

**2.** Open a **new session** in the Code tab of the Claude desktop app.

**3.** Type `/learnalongai` and choose a roadmap.

That's it. Ask Claude to write some code, and the first question comes.

> The install shows a warning that the plugin may change tool calls. It doesn't: it only reads what Claude changed, after the change.

## What you get

- **Roadmaps:** .NET, Laravel, Python, Go, SQL, Backend and Software Architect, from Junior to Senior.
- **No AI cost:** the questions are ready-made and use no tokens.
- **Pause:** no questions for 5 minutes, or up to a month.
- **GitHub sign-in, if you want (Windows only for now):** one progress in all your editors, and a place in the public [ranking](https://learnalongai.muhammedseker.net).

## Your code stays with you

Your code, file names and prompts are never sent. `.env` and key files are skipped. [Privacy](https://learnalongai.muhammedseker.net/privacy/)

## Other editors

VS Code and JetBrains IDEs are coming soon.

---

[Report a problem](https://github.com/muhammedsekerdev/learnalongai/issues) · [For developers](docs/DEVELOPING.md) · [MIT License](LICENSE)
