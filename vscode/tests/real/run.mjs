// Tries the built extension in the VS Code of this computer, in a window with
// settings and folders of its own, against the stand-in server. Looks at the
// window through its debugging port and saves pictures of it.
//
//   node build.mjs && node tests/real/run.mjs [folder for the pictures]
import { execFileSync, execSync, spawn } from 'node:child_process'
import { existsSync } from 'node:fs'
import { mkdir, mkdtemp, readdir, readFile, rm, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { setTimeout as wait } from 'node:timers/promises'

import { standIn } from '../standin.ts'

const extension = join(import.meta.dirname, '..', '..')
const pictures = process.argv[2] ?? join(extension, 'dist', 'pictures')
const code = process.env.VSCODE ?? join(process.env.LOCALAPPDATA ?? '', 'Programs', 'Microsoft VS Code', 'Code.exe')
if (!existsSync(code)) throw new Error('VS Code is not here; set VSCODE to its program')
const PORT = Number(process.env.PORT ?? 9377)

const place = await mkdtemp(join(tmpdir(), 'learnalongai-real-'))
const [project, data] = [join(place, 'shop'), join(place, 'data')]
await mkdir(join(data, 'User'), { recursive: true })
await mkdir(join(project, 'src'), { recursive: true })
await mkdir(pictures, { recursive: true })
const server = await standIn()
await writeFile(join(data, 'User', 'settings.json'), JSON.stringify({
  'learnalongai.server': server.address, 'workbench.startupEditor': 'none', 'telemetry.telemetryLevel': 'off', 'update.mode': 'none', 'extensions.autoUpdate': false,
  'security.workspace.trust.enabled': false, 'chat.disableAIFeatures': true, 'git.openRepositoryInParentFolders': 'never', 'workbench.colorTheme': process.env.THEME ?? 'Default Dark Modern',
}))
const git = (...args) => execFileSync('git', ['-c', 'user.name=t', '-c', 'user.email=t@example.com', '-c', 'commit.gpgsign=false', ...args], { cwd: project, stdio: 'pipe' })
const file = (name, text) => writeFile(join(project, name), text)
await file('src/Orders.cs', 'namespace Shop;\n\npublic class Orders\n{\n}\n')
git('init', '-b', 'main'); git('add', '.'); git('commit', '-m', 'first')
git('switch', '-c', 'other')
await file('src/Orders.cs', 'namespace Shop;\n\npublic class Orders\n{\n    public async Task Go() { await Task.Delay(1); }\n}\n')
git('commit', '-am', 'second'); git('switch', 'main')

const own = [`--user-data-dir=${data}`, `--extensions-dir=${join(place, 'extensions')}`]
// VSIX=dist/learnalongai.vsix tries the package itself, installed in the window's own folder.
const { VSIX } = process.env
if (VSIX) execSync([join(code, '..', 'bin', 'code.cmd'), ...own, '--install-extension', resolve(VSIX)].map(a => `"${a}"`).join(' '), { stdio: 'pipe' })
const window = spawn(code, [project, ...(VSIX ? [] : [`--extensionDevelopmentPath=${extension}`]), ...own, `--remote-debugging-port=${PORT}`, '--new-window', '--disable-backgrounding-occluded-windows', '--disable-renderer-backgrounding', '--disable-features=CalculateNativeWinOcclusion', '--log', 'learnalongai.learnalongai:debug', '--disable-workspace-trust', '--skip-welcome', '--skip-release-notes'], { stdio: 'ignore' })

// ---- Looking at the window ----

const targets = async () => (await fetch(`http://127.0.0.1:${PORT}/json`).then(r => r.json(), () => []))
const until = async (what, look, seconds = 30) => {
  for (const end = Date.now() + seconds * 1000; Date.now() < end; await wait(250)) {
    const found = await look()
    if (found) return found
  }
  throw new Error(`not seen in time: ${what}`)
}
async function connect(target) {
  const socket = new WebSocket(target.webSocketDebuggerUrl)
  await new Promise((done, fail) => ((socket.onopen = done), (socket.onerror = fail)))
  let last = 0
  const waiting = new Map()
  const contexts = new Map()
  const errors = []
  socket.onmessage = ({ data }) => {
    const { id, result, error, method, params } = JSON.parse(data)
    if (method === 'Runtime.executionContextCreated') contexts.set(params.context.id, params.context)
    if (method === 'Runtime.executionContextDestroyed') contexts.delete(params.executionContextId)
    if (method === 'Runtime.exceptionThrown') errors.push(params.exceptionDetails.exception?.description ?? params.exceptionDetails.text)
    if (method === 'Log.entryAdded' && params.entry.level === 'error') errors.push(params.entry.text)
    if (id) (error ? waiting.get(id).fail(new Error(error.message)) : waiting.get(id).done(result)), waiting.delete(id)
  }
  const send = (method, params = {}) => new Promise((done, fail) => (waiting.set(++last, { done, fail }), socket.send(JSON.stringify({ id: last, method, params }))))
  await send('Runtime.enable')
  await send('Log.enable').catch(() => {})
  const run = async (expression, contextId) => {
    const { result, exceptionDetails } = await send('Runtime.evaluate', { expression, contextId, awaitPromise: true, returnByValue: true })
    if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text)
    return result.value
  }
  return { contexts, errors, run, send }
}

/** It ends by itself, so its window is always closed. */
const deadline = new Promise((_, fail) => setTimeout(() => fail(new Error('it took too long')), 90_000).unref())
const steps = []
let look = async () => {}
const step = (name, value) => (steps.push(name), console.log(`ok  ${name}${value === undefined ? '' : `: ${value}`}`))
const go = async () => {
  const main = await connect(await until('the window', async () => (await targets()).find(t => t.type === 'page' && t.url.includes('workbench'))))
  const shoot = async name => {
    const { data } = await main.send('Page.captureScreenshot', { format: 'png' })
    await writeFile(join(pictures, `${name}.png`), Buffer.from(data, 'base64'))
  }
  look = async () => {
    await shoot('failed')
    console.log(`status bar: ${JSON.stringify(await status())}`)
    for (const name of await readdir(data, { recursive: true })) if (/LearnAlongAI\.log$/.test(name)) console.log(await readFile(join(data, name), 'utf8'))
  }
  const status = () => main.run(`document.getElementById('learnalongai.learnalongai.learnalongai.status')?.innerText ?? [...document.querySelectorAll('.statusbar-item')].find(e => e.getAttribute('aria-label')?.includes('LearnAlongAI'))?.innerText`)
  await until('the status bar', async () => (await status()) !== undefined, 60)
  step('the extension runs, with its sign in the status bar')
  if (server.sent.length > 0) throw new Error('something was sent before the view was opened')

  const focused = () => main.run('document.activeElement?.className')
  await main.run(`[...document.querySelectorAll('.activitybar .action-label')].find(e => e.getAttribute('aria-label')?.startsWith('LearnAlongAI')).click()`)
  /** The view's own frame, inside VS Code's two. */
  const view = async (isLarge = false) => until('the view', async () => {
    for (const target of (await targets()).filter(t => t.url.startsWith('vscode-webview://'))) {
      const at = (seen.get(target.id) ?? (seen.set(target.id, await connect(target)), seen.get(target.id)))
      for (const { id } of at.contexts.values()) {
        const is = await at.run(`document.getElementById('app')?.childElementCount > 0 ? document.body.classList.contains('large') : null`, id).catch(() => undefined)
        if (is === isLarge) return { ...at, run: expression => at.run(expression, id) }
      }
    }
  })
  const seen = new Map()
  let side = await view()
  const click = (at, key) => until(`the button ${key}`, () => at.run(`(e => e && !e.disabled && (e.click(), true))(document.querySelector('[data-key="${key}"]'))`))
  const text = at => at.run(`document.getElementById('app')?.innerText ?? ''`)
  const has = (at, words) => until(words, async () => (await text(at)).includes(words))
  await has(side, 'Choose a roadmap first')
  await until('the roadmaps', () => side.run(`document.querySelectorAll('[data-key^="road:"]').length === 7`))
  step('the view offers seven roadmaps')
  await shoot('1-welcome')
  await click(side, 'road:dotnet')
  await until('the tree', () => side.run(`document.querySelectorAll('.gem').length > 0`))
  step('the skill tree', await side.run(`document.querySelectorAll('.stop').length + ' branches'`))
  await shoot('2-tree')

  // An agent's work: files written from outside.
  await wait(1_000)
  git('switch', 'other')
  await wait(3_500)
  if (await side.run(`document.querySelector('.card') !== null`)) throw new Error('another branch brought a question')
  git('switch', 'main')
  await file('.env', 'PASSWORD=hunter2\nvar a = b.Where(x => x);\n')
  await wait(3_500)
  if (await side.run(`document.querySelector('.card') !== null`)) throw new Error('a private file or a branch brought a question')
  step('another branch and a .env file bring no question')

  // With another view in front and the focus elsewhere, nothing moves.
  await main.run(`[...document.querySelectorAll('.activitybar .action-label')].find(e => e.getAttribute('aria-label')?.startsWith('Explorer')).click()`)
  await wait(500)
  const before = await focused()
  await file('src/Orders.cs', 'namespace Shop;\n\npublic class Orders\n{\n    public List<int> Big(List<int> all) =>\n        all.Where(n => n > 10).Select(n => n * 2).ToList();\n}\n')
  await until('the question in the status bar', async () => /1 question/.test(await status()), 15)
  if ((await focused()) !== before) throw new Error('the focus moved')
  if (!(await main.run(`document.querySelector('.explorer-folders-view') !== null`))) throw new Error('the explorer is gone')
  step('new code brings a question, and the focus stays', await status())
  await shoot('3-quiet')

  await main.run(`[...document.querySelectorAll('.activitybar .action-label')].find(e => e.getAttribute('aria-label')?.startsWith('LearnAlongAI')).click()`)
  side = await view()
  await has(side, 'Orders.cs:')
  const lines = await side.run(`document.querySelector('.code pre').innerText`)
  if (!lines.includes('.Where(')) throw new Error(`not the new lines: ${lines}`)
  step('the card shows the new lines')
  await shoot('4-card')
  await click(side, 'code')
  await until('the file', () => main.run(`document.querySelector('.tab.active')?.innerText.includes('Orders.cs')`))
  step('a click on them opens the file')

  await click(side, 'option:0')
  await until('the explanation', () => side.run(`document.querySelector('.explain p')?.innerText.length > 20`))
  step('an answer brings the explanation')
  await click(side, 'report')
  await side.run(`(w => { w.focus(); w.value = 'Only a try'; w.dispatchEvent(new Event('input')) })(document.querySelector('textarea'))`)
  await shoot('5-answer')
  await click(side, 'send-report')
  await has(side, 'Your report was sent')
  const report = server.sent.find(r => r.path === '/reports')
  step('a report is sent', report.body.replace(/"question":"[^"]+"/, '"question":"…"'))
  await click(side, 'speak')
  await has(side, 'Bir soru daha')
  step('Turkish and back')

  // On the card, then on the panel; new code is written before and after going on.
  const pausing = '3600000'
  await click(side, 'pause-card')
  await until('the eight times', () => side.run(`document.querySelectorAll('.card [data-key^="pause:"]').length === 8`))
  await shoot('6-pause-card')
  await click(side, `pause:${pausing}`)
  // An hour less a moment is said in minutes.
  await until('the time left', async () => /Sorular ertelendi: (1 saat|60 dk) kaldı/.test(await text(side)))
  if (await side.run(`document.querySelector('.card') !== null`)) throw new Error('the card is still here')
  await until('the message', () => main.run(`document.querySelector('.notifications-toasts')?.innerText.includes('1 saat soru gelmeyecek')`))
  await until('the status bar', async () => /ertelendi/.test(await status()))
  const method = (name, body) => `namespace Shop;\n\npublic class ${name}\n{\n    public ${body}\n}\n`
  await file('src/Paused.cs', method('Paused', 'List<int> Big(List<int> all) => all.Where(n => n > 10).ToList();'))
  await wait(3_500)
  if (await side.run(`document.querySelector('.card') !== null`)) throw new Error('a question came while paused')
  step('paused on the card: it goes, and new code brings none')
  await shoot('7-paused')
  await click(side, 'resume')
  await until('the button to pause', () => side.run(`document.querySelector('[data-key="pause"]') !== null`))
  await file('src/Resumed.cs', method('Resumed', 'List<int> Big(List<int> all) => all.Where(n => n > 10).ToList();'))
  await has(side, 'Resumed.cs:')
  step('resumed: new code brings a question again')
  await click(side, 'pause')
  await until('the eight times', () => side.run(`document.querySelectorAll('.top [data-key^="pause:"]').length === 8`))
  await shoot('8-pause-panel')
  await click(side, 'pause')
  await until('the times to go', () => side.run(`document.querySelectorAll('[data-key^="pause:"]').length === 0`))
  step('the panel has the same times, and closes them again')
  await click(side, 'enlarge')
  const large = await view(true)
  await until('the wide tree', () => large.run(`document.querySelectorAll('.level').length > 0`))
  await large.run(`window.scrollTo(0, 0)`)
  await wait(500)
  await shoot('9-large')
  await large.run(`document.querySelector('.hero').scrollIntoView()`)
  await wait(500)
  await shoot('10-large-tree')
  step('the large tree')

  // SIGN_IN=1: opens a tab in the browser, so only when asked.
  if (process.env.SIGN_IN) {
    await click(side, 'sign-in')
    await has(side, 'AB-12')
    server.state.isConfirmed = true
    await has(side, '@tester')
    await has(side, 'Developer Score 7')
    await until('the shared record', () => server.sent.some(r => r.path === '/me/progress' && r.key === server.state.key))
    for (const name of await readdir(data, { recursive: true })) {
      const bytes = await readFile(join(data, name)).catch(() => Buffer.alloc(0))
      if (bytes.includes(server.state.key)) throw new Error(`the key is readable in ${name}`)
    }
    step('signed in; the key is in no file as it is')
    await shoot('11-signed-in')
    if (process.env.SIGN_IN === 'leave') {
      const hasLeft = () => server.sent.some(r => r.method === 'DELETE' && r.path === '/me')
      await click(side, 'leave')
      await has(side, '@tester sunucudan silinsin mi?')
      await wait(300)
      await shoot('12-leave')
      await click(side, 'leave-no')
      await until('the question to go', () => side.run(`document.querySelector('.leaving') === null`))
      if (hasLeft()) throw new Error('deleted without a yes')
      await click(side, 'leave')
      await click(side, 'leave-yes')
      await until('the message', () => main.run(`document.querySelector('.notifications-toasts')?.innerText.includes('Sunucudaki verilerin silindi')`))
      await until('the button to sign in', () => side.run(`document.querySelector('[data-key="sign-in"]') !== null`))
      if (!hasLeft()) throw new Error('nothing was deleted')
      step('left the ranking, only after a yes')
      await shoot('13-left')
    } else {
      await click(side, 'sign-out')
      await until('the sign-out', () => server.sent.some(r => r.method === 'DELETE' && r.path === '/session'))
      await until('the button to sign in', () => side.run(`document.querySelector('[data-key="sign-in"]') !== null`))
      step('signed out, here and at the server')
    }
  }

  const errors = [...seen.values()].flatMap(s => s.errors).filter(e => !/avatars/.test(e))
  if (errors.length > 0) throw new Error(`errors in the view: ${errors.join('\n')}`)
  step('no error in the view, and its policy refused nothing')
  const kept = await Promise.all((await readdir(data, { recursive: true })).filter(f => /learnalongai.*state\.json$/.test(f)).map(f => readFile(join(data, f), 'utf8')))
  const all = JSON.stringify(server.sent) + kept.join()
  if (kept.length !== 1 || /Orders|Paused\.cs|Resumed|\.Where\(|shop|hunter2/i.test(all)) throw new Error('code or a name of a file was sent or kept')
  step('no code and no name of a file was sent or kept', `${server.sent.length} requests`)
  console.log(`${steps.length} steps, pictures in ${pictures}`)
}
try {
  await Promise.race([go(), deadline])
} catch (error) {
  await Promise.race([look(), wait(4_000)]).catch(() => {})
  console.log(`FAILED ${error.stack}`)
  process.exitCode = 1
} finally {
  // Only the window begun here: it closes with all it started.
  await fetch(`http://127.0.0.1:${PORT}/json/version`).then(r => r.json()).then(async v => {
    const socket = new WebSocket(v.webSocketDebuggerUrl)
    await new Promise(done => (socket.onopen = done))
    socket.send(JSON.stringify({ id: 1, method: 'Browser.close' }))
    await wait(1_500)
  }).catch(() => {})
  if (window.exitCode === null) window.kill()
  server.close()
  await rm(place, { recursive: true, force: true, maxRetries: 10, retryDelay: 300 }).catch(error => console.log(`left behind: ${error.message}`))
}
