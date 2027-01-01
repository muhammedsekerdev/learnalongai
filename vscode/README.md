# LearnAlongAI

Learn while AI writes your code.

An AI agent writes code in your project. LearnAlongAI asks you one question about it, in its own view beside your code. Known topics come back after 1, 2, 4, 8, 16 and 32 days. After 6 repeats a topic is green.

The questions are ready-made. No AI is asked, and it uses no tokens. It has the same questions and the same rules as LearnAlongAI in other editors.

## Use

1. Click the LearnAlongAI icon in the Activity Bar.
2. Choose a roadmap. Only its questions are downloaded.
3. Go on with your work. When new code is written, a question comes.

- A question never takes the focus and never opens the view. You see `1 question` in the status bar and a number on the icon. Click when you have time.
- The next question comes 10 minutes later at the earliest. You can change this in the settings.
- Click **Pause** at the top of the view or on a question when you want no questions: for 5 or 30 minutes, 1, 2, 8 or 24 hours, 1 week or 1 month. It holds in all your VS Code windows, also after a restart. **Resume** ends it early. You can still ask for a question yourself.
- The view has your score, your roadmaps, the skill tree and the language (Turkish or English). Click a gem for a question about that topic.
- If a question is wrong, click **Report** and say why.
- You can drag the view to the right side, next to your chat.
- You don't need to sign in. With GitHub sign-in, your progress is the same in all editors where you use LearnAlongAI, and your answers count in the ranking.

## Which code it asks about

VS Code does not tell extensions who wrote a file. So LearnAlongAI looks at all new code in your project: from an agent, from a program, or from you when you save.

These bring no question:

- a file that is the same as in your last commit: after another branch, a pull or an undo
- more than 20 files at once: a big rename, for example
- files that Git ignores, `node_modules`, `vendor`, `obj` and lock files
- files over 200,000 characters

Without Git it works too, but the first change to an old file brings no question: it can't know what is new.

If the new code fits no topic, you get a repeat or the next basic question.

## Privacy

- It reads only files that change in your project. It does not read your chats, your prompts or the answers of an AI.
- It never opens files like `.env`, keys and secrets. In other files, a line that looks like a password is shown as `…`. This goes by names and shapes, so it can miss one.
- Your code is only in memory. It is never written to disk and never sent.
- The server gets: a request for the questions, the reports you write, and only if you sign in, your answers and your progress. It never gets code, file names or project names.
- If you sign in, it takes your GitHub name, GitHub ID and picture. It asks for no other permission. Your key is in the secret storage of VS Code.
- **Leave the ranking**, at the bottom of the view, deletes your account and its data from the server. It asks you first. The progress on your computer stays.

## Build

How it decides, and how another editor can use the same rules and the same view: [PORTING.md](PORTING.md).

You need Node 24 or newer. The rules are `../claude/hooks/learnalongai.wasm`, as the Claude plugin uses them. After a change in `../extension/engine`, build that file first with `node ../claude/build.mjs`.

```
npm install
npm run check
npm test
npm run try       # the real VS Code, in a window of its own
npm run package   # dist/learnalongai.vsix
```

`npm run try` opens VS Code with its own settings and a stand-in for the server. It never touches your settings or the real server. With `SIGN_IN=1` it tries the sign-in and the sign-out too, with `SIGN_IN=leave` leaving the ranking. Both open a tab in your browser.
