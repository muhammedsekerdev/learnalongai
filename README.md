# Code Dojo

Learn software development while an AI agent works in your project. Dojo asks you short questions about the code the
agent writes, and shows what you know on a skill map. In Turkish and English.

![The skill map](docs/screenshots/skill-map.png)

The first version is **Kuana Dojo**, an extension for the [Kuana](https://github.com/berkayakin/kuana-editor) editor.
VS Code, Zed and Rider are planned. They are not here yet.

No Kuana release can run it yet: it needs a few changes to Kuana, which are in [kuana-changes/](kuana-changes/README.md).

```text
content/<pack>/pack.json      the pack: its branches, target versions, when it was last checked
content/<pack>/<branch>.dojo  topics and questions
tracks.json                   roadmaps: which topics Junior, Middle, Senior and Ninja ask for
tools/build.mjs               checks everything and writes packs/
packs/                        what the extension downloads: index.json and one file per pack
extension/                    the extension: src/ meets Kuana, engine/ has the rules, e2e/ runs the built one
kuana-changes/                what Dojo needs from Kuana, as a patch
server/                       the ranking, optional: ASP.NET Core and PostgreSQL
```

```bash
node tools/build.mjs            # check and build
node tools/build.mjs --links    # also ask every documentation link
node tools/build.mjs --longest  # list questions whose right answer stands out by its length
```

## Building the extension

```bash
cd extension
cargo test -p dojo-engine                           # the rules, and the real packs
cargo build --release --target wasm32-wasip2
cd e2e && cargo test                                # the built extension against a stand-in for Kuana
```

Put `extension.toml` and `target/wasm32-wasip2/release/kuana_dojo.wasm` (as `kuana.wasm`) in
`<Kuana's config folder>/extensions/kuana-dojo/`. Set where packs come from in Settings → Extensions → Kuana Dojo:
the address of the `packs/` folder. Until it's published, serve it on your computer
(`python -m http.server 8124 --bind 127.0.0.1 --directory packs`, then `http://127.0.0.1:8124`).

`node tools/try.mjs [folder]` (or `dene.cmd`) does all of that: it opens the Kuana built in `../kuana-editor` with
the extension, with settings of its own in `.try/`.

Progress, packs and the cards showing (with the code on them) stay in the extension's folder on your computer. It
downloads packs, and asks the ranking server only if you use the ranking.

## The ranking

The Ranking view is optional. Join with GitHub and compare your score with other developers. We ask GitHub for no
permissions: we take only your user name and account number, never your code. The server asks its own questions and
checks the answers, so everyone starts at zero. It is not online yet; see [server/](server/README.md).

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
