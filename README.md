# LearnAlongAI

**Learn while AI writes your code.**

LearnAlongAI asks you short questions about the code an AI agent writes in your project, and shows
what you know in a skill tree. In Turkish and English: click **Dil / Language** in the LearnAlongAI view to switch.

The questions are written in advance, and each topic links to official documentation. No AI is asked while you work, and your
code is given to none.

The first version is an extension for the [Kuana](https://github.com/berkayakin/kuana-editor) editor.
VS Code, Zed and Rider are planned. They are not here yet.

No Kuana release tells extensions what an agent does. Without that LearnAlongAI works, but it can't ask about the agent's code. The
small change Kuana needs is in [kuana-changes/](kuana-changes/README.md).

```text
content/<pack>/pack.json      the pack: its branches, target versions, when it was last checked
content/<pack>/<branch>.quiz  topics and questions
tracks.json                   roadmaps: which topics Junior, Middle, Senior and Ninja ask for
tools/build.mjs               checks everything and writes packs/
packs/                        what the extension downloads: index.json and one file per pack
extension/                    the extension: src/ meets Kuana, engine/ has the rules, e2e/ runs the built one
kuana-changes/                what LearnAlongAI needs from Kuana, as a patch
server/                       the questions, the ranking and the admin panel: ASP.NET Core and PostgreSQL
```

```bash
node tools/build.mjs            # check and build
node tools/build.mjs --links    # also ask every documentation link
node tools/build.mjs --longest  # list questions whose right answer stands out by its length
```

## Building the extension

```bash
cd extension
cargo test -p learnalongai-engine                           # the rules, and the real packs
cargo build --release --target wasm32-wasip2
cd e2e && cargo test                                # the built extension against a stand-in for Kuana
```

Put `extension.toml` and `target/wasm32-wasip2/release/learnalongai.wasm` (as `kuana.wasm`) in
`<Kuana's config folder>/extensions/learnalongai/`. The questions come from <https://dojo.muhammedseker.net/packs>. You can
set another address in Settings → Extensions → LearnAlongAI.

`node tools/try.mjs [folder]` (or `dene.cmd`) does all of that: it opens the Kuana built in `../kuana-editor` with
the extension, with settings of its own in `.try/`. Add `--local` to use the packs on your computer.

## Your code and your privacy

LearnAlongAI reads one thing of your work: the files the agent changes. It compares each one with its last version in Git, on your
computer, to choose a question about the new lines and to show them to you. **The code is never sent anywhere.** It stays in
memory until the question or Kuana closes, and it is never written to disk.

LearnAlongAI does not read your prompts or the agent's answers.

Files with passwords and keys are skipped: `.env`, `*.pem`, `*.key`, `*.pfx`, `id_rsa`, `secrets.json`, .NET user secrets,
the `.ssh` folder and more. In other files, such as `appsettings.json`, a line that looks like a password or a key shows as
`…`. This goes by names and shapes, so it is not perfect: it can miss a password with an unusual name, or one that is split
over several lines. The rules are in [private.rs](extension/engine/src/private.rs).

What stays in the extension's folder on your computer: your progress, your roadmaps and the question packs.

What goes to the server:

- **Everyone:** a request for new questions, once a day. It names the question packs you use, not you. Like every website, the
  server sees your IP address; its web log keeps addresses for about two weeks.
- **If you send a report:** the question, the text you write and your language. If you joined the ranking, also who you are.
- **If you join the ranking:** your GitHub name and account number, your progress in each topic (also from before you
  joined), and your answers: the question, the option you clicked, the day, and whether the question was about
  your code. The code itself is not sent.

The [privacy page](https://dojo.muhammedseker.net/privacy/) says how long data is kept and how to delete it.

## The ranking

The ranking is optional. Open it under Ranking in the LearnAlongAI view, join with GitHub and compare your score with
other developers. We ask GitHub for no permissions: we take only your user name and account number, never your code.
After you join, your answers go to the server. It checks them and gives the same points as LearnAlongAI. What you
learned before you join comes in too, from each editor you use. The ranking is at <https://dojo.muhammedseker.net>; see
[server/](server/README.md).

If a question is wrong, click **Report** under it and say why. This works without joining.

With the ranking come badges for your GitHub profile: Junior, Middle and Senior for each roadmap. They count only the right
answers the server saw itself, 1, 2, 4 … 64 days apart, so one takes 127 days at least. Nobody sees a badge until you turn
it on under Ranking → GitHub badges, and you can hide it again there. Before you earn one, it can show how far you are.

## Writing questions

```text
@topic linq | LINQ | LINQ
doc: dotnet/csharp/linq/
match: .Where(, .Select(

q 1 Türkçe soru || English question
| optional code
- yanlış || wrong
* doğru || right
- yanlış || wrong
why: neden || why

i 2 Mülakat sorusu || Interview question
+ cevapta beklenen nokta || a point the answer should make
```

Levels: 1 first steps, 2 junior, 3 mid, 4 senior. A topic needs 8 or more choice questions, and interview
questions at levels 2, 3 and 4. `since: C# 14` marks what older versions don't have. `x` is a coding
exercise, with tests as `> input => output` (`/` ends a line).

## License

[MIT](LICENSE). The files that come from Kuana have [their own notice](kuana-changes/README.md).
