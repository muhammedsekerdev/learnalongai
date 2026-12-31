// LearnAlongAI in VS Code: asks a ready-made question about the code that was
// just written, in its own view, and brings each topic back until it's known.
// No AI is called, and nothing here ever takes the focus.
//
// - rules.ts: the rules, Rust as WebAssembly, the same ones for every editor;
// - changes.ts, git.ts: what was just written;
// - kept.ts, packs.ts, server.ts: what's kept, the questions, one record for all editors;
// - app.ts: what happens when; this file: VS Code; view/: what shows.
import { randomBytes } from 'node:crypto'
import { watch } from 'node:fs'
import { mkdir, readFile, stat } from 'node:fs/promises'
import * as vscode from 'vscode'

import { App } from './app.ts'
import { Changes } from './changes.ts'
import { gitLook } from './git.ts'
import { Store } from './kept.ts'
import { Packs } from './packs.ts'
import { loadRules } from './rules.ts'
import { addressOf, Server } from './server.ts'
import type { Done, Shown } from './types.ts'

const VIEW = 'learnalongai.view'
const KEY = 'session'
/** Longer files are seldom written by hand, and to compare them would hold VS Code up. */
const LONGEST = 200_000

export async function activate(context: vscode.ExtensionContext) {
  const log = vscode.window.createOutputChannel('LearnAlongAI', { log: true })
  const later = (work: Promise<unknown>) => void work.catch(error => log.error(String(error)))
  const setting = <T>(name: string) => vscode.workspace.getConfiguration('learnalongai').get<T>(name)

  const folder = context.globalStorageUri.fsPath
  await mkdir(folder, { recursive: true })
  const rules = await loadRules(new Uint8Array(await readFile(context.asAbsolutePath('dist/learnalongai.wasm'))))
  const store = new Store(folder)
  const server = new Server(() => addressOf(setting('server')), store, {
    get: () => context.secrets.get(KEY),
    set: key => context.secrets.store(KEY, key),
    forget: () => context.secrets.delete(KEY),
  })
  const packs = new Packs(vscode.Uri.joinPath(context.globalStorageUri, 'packs').fsPath, rules, name => server.pack(name), line => log.info(line))

  // ---- What shows ----

  const views = new Set<vscode.Webview>()
  let side: vscode.WebviewView | undefined
  let large: vscode.WebviewPanel | undefined
  let shown: Shown | undefined
  const status = vscode.window.createStatusBarItem('learnalongai.status', vscode.StatusBarAlignment.Right, 90)
  status.name = 'LearnAlongAI'
  status.command = 'learnalongai.open'
  status.show()

  const app = new App(rules, store, packs, server, {
    isEnglish: !vscode.env.language.startsWith('tr'),
    show(now) {
      shown = now
      for (const view of views) void view.postMessage(now)
      const say = (tr: string, en: string) => (now.panel.english ? en : tr)
      const isWaiting = now.card !== null && now.card.picked === null
      const due = now.panel.skills?.due ?? 0
      status.text = `$(mortar-board)${isWaiting ? say(' 1 soru', ' 1 question') : now.pausedUntil > 0 ? say(' ertelendi', ' paused') : due > 0 ? say(` ${due} tekrar`, ` ${due} to repeat`) : ''}`
      status.tooltip = `LearnAlongAI: ${now.panel.tracks.length === 0 ? say('bir roadmap seç', 'choose a roadmap') : isWaiting ? say('bir soru seni bekliyor', 'a question waits for you') : now.pausedUntil > 0 ? say('sorular ertelendi', 'questions are paused') : say('paneli aç', 'open the panel')}`
      if (side) side.badge = isWaiting ? { value: 1, tooltip: say('Bir soru seni bekliyor', 'A question waits for you') } : undefined
    },
    isSeen: () => Boolean(side?.visible || large?.visible),
    gap: () => Math.max(1, setting<number>('minutesBetweenQuestions') ?? 10) * 60_000,
    openUrl: url => later(Promise.resolve(vscode.env.openExternal(vscode.Uri.parse(url, true)))),
    openCode: (file, line) => {
      const at = new vscode.Position(Math.max(0, line - 1), 0)
      later(Promise.resolve(vscode.window.showTextDocument(vscode.Uri.file(file), { selection: new vscode.Range(at, at) })))
    },
    enlarge() {
      if (large) return large.reveal()
      large = vscode.window.createWebviewPanel('learnalongai.large', 'LearnAlongAI', vscode.ViewColumn.Active)
      large.iconPath = vscode.Uri.joinPath(context.extensionUri, 'media', 'icon.png')
      large.onDidDispose(() => (large = undefined))
      fill(large.webview, large.onDidDispose, true)
    },
    tell: words => void vscode.window.showInformationMessage(`LearnAlongAI: ${words}`),
    log: line => log.info(line),
  })

  const fill = (view: vscode.Webview, onGone: vscode.Event<void>, isLarge: boolean) => {
    const dist = vscode.Uri.joinPath(context.extensionUri, 'dist')
    const address = (name: string) => view.asWebviewUri(vscode.Uri.joinPath(dist, name)).toString()
    const nonce = randomBytes(16).toString('base64')
    view.options = { enableScripts: true, localResourceRoots: [dist] }
    // Pictures: the drawings the view makes itself, and the user's own from GitHub.
    const policy = `default-src 'none'; script-src 'nonce-${nonce}'; style-src ${view.cspSource}; img-src data: https://avatars.githubusercontent.com; base-uri 'none'; form-action 'none'`
    view.html = `<!DOCTYPE html>
<html>
<head>
<meta charset="UTF-8">
<meta http-equiv="Content-Security-Policy" content="${policy}">
<meta name="viewport" content="width=device-width, initial-scale=1">
<link rel="stylesheet" href="${address('view.css')}">
<title>LearnAlongAI</title>
</head>
<body${isLarge ? ' class="large"' : ''}>
<main id="app"></main>
<script nonce="${nonce}" src="${address('view.js')}"></script>
</body>
</html>`
    views.add(view)
    onGone(() => views.delete(view))
    view.onDidReceiveMessage((done: Done) => {
      if (done.do === 'ready' && shown) void view.postMessage(shown)
      later(app.did(done))
    })
  }

  context.subscriptions.push(
    log, status, app,
    vscode.window.registerWebviewViewProvider(VIEW, {
      resolveWebviewView(view) {
        side = view
        view.onDidDispose(() => (side = undefined))
        fill(view.webview, view.onDidDispose, false)
      },
    }),
    // Opened by the user: only here the view comes to the front.
    vscode.commands.registerCommand('learnalongai.open', () => vscode.commands.executeCommand(`${VIEW}.focus`)),
    vscode.commands.registerCommand('learnalongai.ask', async () => {
      await vscode.commands.executeCommand(`${VIEW}.focus`)
      await app.did({ do: 'more' })
    }),
  )

  // ---- What happens ----

  const changes = new Changes(
    {
      ...gitLook,
      pathOf: file => vscode.workspace.asRelativePath(vscode.Uri.file(file), false),
      rootOf: file => vscode.workspace.getWorkspaceFolder(vscode.Uri.file(file))?.uri.fsPath ?? '',
      isPrivate: (path, root) => rules('private', { paths: [path], root })[0]!,
      async read(file) {
        try {
          const { size } = await stat(file)
          if (size > LONGEST) return null
          const text = await readFile(file, 'utf8')
          return text.includes('\0') ? null : text
        } catch {
          return null
        }
      },
    },
    found => later(app.changed(found)),
    error => log.error(String(error)),
    line => log.debug(line),
  )
  const files = vscode.workspace.createFileSystemWatcher('**/*', false, false, true)
  const isHere = (uri: vscode.Uri) => uri.scheme === 'file' && vscode.workspace.getWorkspaceFolder(uri) !== undefined
  // Another window counted an answer, or signed in.
  let changedElsewhere: NodeJS.Timeout | undefined
  const kept = watch(folder, (_, name) => {
    if (name !== 'state.json') return
    clearTimeout(changedElsewhere)
    changedElsewhere = setTimeout(() => later(app.show()), 200)
  })
  kept.on('error', error => log.warn(String(error)))
  context.subscriptions.push(
    changes, files,
    files.onDidCreate(uri => isHere(uri) && changes.touched(uri.fsPath, true)),
    files.onDidChange(uri => isHere(uri) && changes.touched(uri.fsPath, false)),
    vscode.window.onDidChangeWindowState(({ focused }) => focused && later(app.comeBack())),
    vscode.workspace.onDidChangeConfiguration(e => e.affectsConfiguration('learnalongai.server') && later(app.did({ do: 'retry' }))),
    { dispose: () => (clearTimeout(changedElsewhere), kept.close()) },
  )

  later(app.start())
}
