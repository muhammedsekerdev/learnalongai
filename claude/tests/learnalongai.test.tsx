import type { On } from 'claude-code'
import { expect, mock, type MockClock, test } from 'claude-code/testing'

const SERVER = 'https://learnalongai.muhammedseker.net'
const START = Date.UTC(2027, 0, 1, 12)
const DAY = 86_400_000
const TODAY = Math.floor(START / DAY)

const PNG = 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg=='

const both = (text: string) => ({ tr: text, en: `${text} (en)` })
const question = (id: string, level: number) => ({
  id, kind: 'choice', level, text: both(`${id}?`), options: [both('iyi'), both('kötü')], answer: 0, why: both(`${id} çünkü`),
})
const topic = (id: string, words: string[]) => ({ id, title: both(id.toUpperCase()), match: words, docs: ['https://learn.microsoft.com/'], questions: [question(`${id}-1`, 1), question(`${id}-2`, 1)] })
const PACK = JSON.stringify({
  id: 'net', title: both('.NET'), files: ['cs'],
  branches: [{ id: 'b', ...both('Temel'), topics: [topic('types', ['struct']), topic('linq', ['.Where(', '.Select('])] }],
})

const hex = (bytes: ArrayBuffer) => [...new Uint8Array(bytes)].map(b => b.toString(16).padStart(2, '0')).join('')

const ARCH = JSON.stringify({ ...JSON.parse(PACK), id: 'arch', title: both('Mimari'), branches: [{ id: 'a', ...both('Desen'), topics: [topic('cqrs', ['ICommand'])] }] })
const packed = async (id: string, text: string) => ({ id, title: both(id), bytes: text.length, sha256: hex(await crypto.subtle.digest('SHA-256', new TextEncoder().encode(text))) })

const indexOf = async (net = PACK, more: string[] = []) =>
  JSON.stringify({
    format: 1,
    packs: [await packed('net', net), await packed('arch', ARCH)],
    ranks: [{ id: 'junior', title: both('Junior') }, { id: 'middle', title: both('Middle') }],
    tracks: [{ id: 'dotnet', title: both('.NET Developer'), packs: ['net', ...more], junior: ['types', 'linq'], middle: [] }],
  })

type Topics = { id: string; step: number; level: number; last: number; up: number | null; questions: { id: string; known: boolean; day: number }[] }[]

/** The world beneath the plugin, with a LearnAlongAI server that keeps what it's sent. */
const world = async (on: On, entries: Record<string, unknown>) => {
  const files = new Map<string, string>()
  const remote = {
    /** What the server has, and what of it can't be had. */
    packs: { index: await indexOf(), net: PACK, arch: ARCH } as Record<string, string>, fails: new Set<string>(), logs: [] as string[],
    /** null: a server from before there were any. */
    badges: null as { track: string; language: string | null; rank: string; earnedOn: string | null; percent: number; public: boolean }[] | null, counts: [] as { id: string; step: number; next: number | null }[], copied: [] as string[],
    faces: [] as string[], cwd: 'C:\\x',
    isDown: false, isJoined: false, isOver: false, busy: 0, sent: [] as string[], kept: [] as string[], topics: [] as Topics,
    answers: [] as { topic: string; question: string; choice: number }[], calls: [] as string[], runs: [] as { argv: readonly string[]; stdin?: string }[],
  }
  const clock = mock.clock(on, { now: START })
  // Instead of `mock.store`, so a test sees all that's written.
  const store = new Map<string, { json: string; version: number }>()
  const settings = { tracks: [{ track: 'dotnet', language: null, rank: 'junior' }], english: false, updated: 0 }
  for (const [key, value] of Object.entries({ settings, ...entries })) store.set(key, { json: JSON.stringify(value), version: 1 })
  on('store.get', (_, e) => {
    const held = store.get(e.key)
    const value = held && JSON.parse(held.json)
    return e.isVersioned ? { value, version: held?.version ?? 0 } : { value }
  })
  on('store.set', (_, e) => {
    const version = store.get(e.key)?.version ?? 0
    if (e.ifVersion !== undefined && e.ifVersion !== version) return { value: { isSet: false, version } }
    const json = JSON.stringify(e.value)
    remote.kept.push(json)
    store.set(e.key, { json, version: version + 1 })
    return { value: { isSet: true, version: version + 1 } }
  })
  on('session.start', (_, e) => ({ cwd: e.cwd }))
  on('session.cwd', () => ({ value: remote.cwd }))
  on('command.register', (_, e) => ({ value: { command: e.name } }))
  on('ui.open', () => ({ value: { isPlaced: true } }))
  on('ui.copy', (_, e) => {
    remote.copied.push(e.text)
    return { value: { isCopied: true } }
  })
  on('ui.toast', () => ({ value: undefined }))
  on('ui.status', () => ({ value: undefined }))
  on('ui.log', (_, e) => {
    remote.logs.push(`${e.to}: ${e.text}`)
    return { value: undefined }
  })
  on('prompt.submit', (_, e) => ({ text: e.text }))
  on('process.hookEnv', () => ({ value: { CLAUDE_PLUGIN_DATA: '/data' } }))
  on('process.run', (_, e) => {
    remote.runs.push({ argv: e.argv, stdin: e.init?.stdin })
    const isSeal = e.argv.at(-1)?.includes('::Protect(')
    if (e.argv.at(-1)?.includes('System.Drawing')) return { value: { exitCode: 0, stdout: PNG, stderr: '', isStdoutTruncated: false, isStderrTruncated: false } }
    const stdout = isSeal ? `sealed-${e.init?.stdin?.length}` : 'the-key'
    return { value: { exitCode: 0, stdout, stderr: '', isStdoutTruncated: false, isStderrTruncated: false } }
  })
  on('fs.read', (_, e) => {
    const text = files.get(e.path)
    if (text === undefined) throw new Error('ENOENT')
    return { value: text }
  })
  on('fs.write', (_, e) => {
    files.set(e.path, e.text)
    remote.kept.push(e.path + e.text)
    return { value: undefined }
  })
  on('http.fetch', (_, e) => {
    if (e.url.startsWith('https://avatars.githubusercontent.com/')) {
      remote.faces.push(e.url)
      return { value: { status: 200, ok: true, headers: {}, text: 'a picture' } }
    }
    const path = e.url.slice(SERVER.length)
    const call = `${e.init?.method ?? 'GET'} ${path}`
    const body = e.init?.body ? JSON.parse(String(e.init.body)) : undefined
    const reply = (status: number, value?: unknown) => ({ value: { status, ok: status < 300, headers: {}, text: typeof value === 'string' ? value : JSON.stringify(value ?? null) } })
    remote.sent.push(JSON.stringify(e))
    if (remote.isDown) throw new Error('no connection')
    remote.calls.push(call)
    const pack = /^GET \/packs\/(\w+)\.json$/.exec(call)?.[1]
    if (pack) return remote.fails.has(pack) ? reply(503) : reply(200, remote.packs[pack])
    if (call === 'POST /sign-in') return reply(200, { id: 'abc', secret: 's3', code: 'KOD-42', url: 'https://elsewhere.test/' })
    if (call === 'POST /sign-in/abc/session') return remote.isJoined && body.secret === 's3' ? reply(200, { key: 'the-key', name: 'ada' }) : reply(202)
    if (e.init?.headers?.Authorization !== 'Bearer the-key' || remote.isOver) return reply(401)
    if (call === 'POST /me/progress') {
      if (remote.busy > 0) {
        remote.busy -= 1
        return reply(409)
      }
      // Of each topic, the one that's further.
      for (const topic of body.topics as Topics) {
        const there = remote.topics.find(t => t.id === topic.id)
        if (!there || topic.step > there.step) remote.topics = [...remote.topics.filter(t => t !== there), topic]
      }
      return reply(204)
    }
    const badge = /^(PUT|DELETE) \/me\/badges\/(\w+)\/(\w+)$/.exec(call)
    const shown = (b: NonNullable<typeof remote.badges>[number]) => ({ ...b, markdown: b.public ? { tr: `<rozet ${b.rank}>`, en: `<badge ${b.rank}>` } : null })
    if (call === 'GET /me/badges') return remote.badges ? reply(200, { badges: remote.badges.map(shown), topics: remote.counts }) : reply(404)
    if (badge) {
      const it = remote.badges?.find(b => b.track === badge[2] && b.rank === badge[3])
      if (!it) return reply(404)
      it.public = badge[1] === 'PUT'
      return it.public ? reply(200, shown(it)) : reply(204)
    }
    if (call === 'DELETE /me') {
      remote.topics = []
      remote.isOver = true
      return reply(204)
    }
    if (call === 'GET /me') return reply(200, { place: 1, gitHubId: 7, name: 'ada', score: remote.topics.reduce((sum, t) => sum + t.step, 0) })
    if (call === 'GET /me/progress') return reply(200, { topics: remote.topics })
    if (call === 'POST /answers') {
      remote.answers.push(body)
      const known = remote.topics.find(t => t.id === body.topic) ?? { id: body.topic, step: 0, level: 1, last: body.day, up: null, questions: [] }
      known.step += 1
      remote.topics = [...remote.topics.filter(t => t.id !== body.topic), { ...known, questions: [...known.questions, { id: body.question, known: true, day: body.day }] }]
      return reply(200, {})
    }
    return reply(404)
  })
  return { clock, remote }
}

/** The rules are compiled for real, which no advance of the clock waits for. */
const until = async <T,>(clock: MockClock, look: () => Promise<T | undefined>): Promise<T> => {
  for (let tries = 0; tries < 2_000; tries++) {
    await clock.settle()
    const found = await look()
    if (found !== undefined) return found
  }
  throw new Error('it never came')
}

const CARD = {
  plugin: 'learnalongai', component: 'AbovePrompt', requestId: 'band', surface: 'desktop',
  props: { hasSurvey: false, isCollapsed: false, isWorking: true, maxRows: 40, bodyColumns: 80, scroll: { offset: 0, bodyRows: 39 }, view: {} },
} as const
const PANEL = {
  plugin: 'learnalongai', component: 'Pane', requestId: 'learnalongai', surface: 'desktop',
  props: { title: 'LearnAlongAI', isFocused: false, bodyColumns: 40, placement: 'dock', scroll: { offset: 0, bodyRows: 40 }, view: {} },
} as const

type Panel = { find: (what: { type: 'Button'; key: string }) => Promise<{ props?: unknown } | undefined> }
/** How far a topic is on the map, as its row says it. */
const stepOf = async (panel: Panel, topic: string) => /(\d)\/\d/.exec(JSON.stringify((await panel.find({ type: 'Button', key: `ask:${topic}` }))?.props ?? {}))?.[1]

/** Claude edits a C# file with LINQ in it. */
const edit = { tool: 'Edit', file_path: 'C:\\x\\Orders.cs', old_string: 'a', new_string: 'b' } as const
const edited = (on: On) =>
  on('tool.call', () => ({
    result: { filePath: 'C:\\x\\Orders.cs', oldString: 'a', newString: 'b', originalFile: null, userModified: false, replaceAll: false,
      structuredPatch: [{ oldStart: 7, oldLines: 2, newStart: 7, newLines: 2, lines: [' var all = Load();', '-return all;', '+return all.Where(o => o.IsOpen);'] }] },
  }))

test('a change brings a question about it, and a click its answer', async ($, on) => {
  const { clock, remote } = await world(on, {})
  edited(on)
  await $.session.start({ cwd: '/', surface: 'desktop', isInteractive: true })
  await clock.advance(10)
  const card = await $.ui.mount(CARD)
  expect(await card.find({ type: 'Button' })).toBeUndefined()

  const ran = await $.tool.call(edit)
  expect(ran.deny).toBeUndefined()
  await clock.advance(10)
  await until(clock, () => card.find({ type: 'Text', text: /yazılan koddan/ }))
  expect((await card.find({ type: 'Code' }))?.text).toContain('+return all.Where(o => o.IsOpen);')
  expect((await card.find({ type: 'Text', text: /Orders\.cs/ }))?.text).toBe('Orders.cs:8')

  await card.press({ key: (await until(clock, () => card.find({ type: 'Button', text: 'iyi' }))).key! })
  expect(await card.find({ type: 'Text', text: /Doğru/ })).toBeDefined()
  expect(await card.find({ type: 'Text', text: /Sonraki tekrar 1 gün sonra \(1\/\d\)/ })).toBeDefined()
  // Nobody signed in: only questions were downloaded.
  expect(remote.calls).toEqual(['GET /packs/index.json', 'GET /packs/net.json'])
  await card.unmount()
})

test('a wrong answer shows the right one and why', async ($, on) => {
  const { clock } = await world(on, {})
  edited(on)
  await $.session.start({ cwd: '/', surface: 'desktop', isInteractive: true })
  await clock.advance(10)
  await $.tool.call(edit)
  await clock.advance(10)
  const card = await $.ui.mount(CARD)
  await card.press({ key: (await until(clock, () => card.find({ type: 'Button', text: 'kötü' }))).key! })
  // The letters give way to the marks, and nothing is left to press.
  const marks = (await card.findAll({ type: 'Svg' })).map(s => (s.props as { alt?: string } | undefined)?.alt)
  expect(marks.filter(m => m === '✓' || m === '✗').sort()).toEqual(['✓', '✗'])
  expect(await card.find({ type: 'Button', text: 'iyi' })).toBeUndefined()
  expect(await card.find({ type: 'Text', text: /Yanlış.*çünkü/ })).toBeDefined()
  await card.unmount()
})

test('without code the basics are asked, and code takes their place', async ($, on) => {
  const { clock } = await world(on, {})
  edited(on)
  await $.session.start({ cwd: '/', surface: 'desktop', isInteractive: true })
  await clock.advance(10)
  await $.prompt.submit({ text: 'merhaba', wait: false, origin: { kind: 'human' } } as never)
  await clock.advance(11_000)
  const card = await $.ui.mount(CARD)
  expect(await card.find({ type: 'Button' })).toBeUndefined()
  await clock.advance(2_000)
  await until(clock, () => card.find({ type: 'Text', text: /yeni konu/ }))
  await $.tool.call(edit)
  await clock.advance(10)
  await until(clock, () => card.find({ type: 'Text', text: /yazılan koddan/ }))
  await card.unmount()
})

test('without a roadmap the card offers one, and choosing it downloads its questions', async ($, on) => {
  const { clock, remote } = await world(on, { settings: { tracks: [], english: false, updated: 0 } })
  await $.session.start({ cwd: '/', surface: 'desktop', isInteractive: true })
  await clock.advance(10)
  expect(remote.calls).toEqual([])
  await $.prompt.submit({ text: 'merhaba', wait: false, origin: { kind: 'human' } } as never)
  await clock.advance(10)
  const card = await $.ui.mount(CARD)
  await card.press({ key: 'welcome:open' })
  const panel = await $.ui.mount(PANEL)
  await panel.press({ key: 'add:dotnet' })
  expect(await panel.find({ type: 'Button', text: /Temel/ })).toBeDefined()
  expect(remote.calls).toContain('GET /packs/net.json')
  await panel.press({ key: 'speak' })
  expect(await panel.find({ type: 'Button', text: /Temel \(en\)/ })).toBeDefined()
  await card.unmount()
  await panel.unmount()
})

const LOCAL = { topics: { types: { step: 2, last: TODAY - 1, up: TODAY - 1, level: 1, questions: { 'types-1': { known: true, day: TODAY - 1 } } } } }

test('signing in brings in what is known, and then the server has the record', async ($, on) => {
  const { clock, remote } = await world(on, { progress: LOCAL })
  edited(on)
  await $.session.start({ cwd: '/', surface: 'desktop', isInteractive: true })
  await clock.advance(10)
  const panel = await $.ui.mount(PANEL)
  await panel.press({ key: 'sign-in' })
  expect(await panel.find({ type: 'Text', text: 'KOD-42' })).toBeDefined()
  // The address is made here, never taken from the reply.
  expect(remote.runs.at(-1)?.argv).toEqual(['explorer.exe', `${SERVER}/sign-in/abc`])
  await clock.advance(3_100)
  expect(await panel.find({ type: 'Text', text: 'KOD-42' })).toBeDefined()
  remote.isJoined = true
  await clock.advance(3_100)
  expect(await panel.find({ type: 'Text', text: /@ada/ })).toBeDefined()
  expect(remote.topics.map(t => [t.id, t.step])).toEqual([['types', 2]])
  // The key went to be sealed on the input, never as an argument.
  expect(remote.runs.some(r => r.stdin === 'the-key')).toBe(true)
  expect(remote.runs.some(r => r.argv.join(' ').includes('the-key'))).toBe(false)

  // Learned in another editor meanwhile: it shows here with the next prompt.
  remote.topics = [{ id: 'linq', step: 4, level: 1, last: TODAY, up: TODAY, questions: [] }]
  await $.prompt.submit({ text: 'merhaba', wait: false, origin: { kind: 'human' } } as never)
  await clock.advance(10)
  expect(await stepOf(panel, 'linq')).toBe('4')
  expect(await panel.find({ type: 'Text', text: /^\d\/\d · 8 gün$/ })).toBeDefined()
  expect(await stepOf(panel, 'types')).toBe('0')

  // And an answer here goes there.
  await $.tool.call(edit)
  await clock.advance(10)
  const card = await $.ui.mount(CARD)
  await card.press({ key: (await until(clock, () => card.find({ type: 'Button', text: 'iyi' }))).key! })
  expect(remote.answers).toMatchObject([{ topic: 'linq', choice: 0, aboutCode: true, day: TODAY }])
  expect(remote.topics.find(t => t.id === 'linq')?.step).toBe(5)
  await card.unmount()
  await panel.unmount()
})

const ACCOUNT = { name: 'ada', key: 'sealed-7', isBroughtIn: true }

test('an answer without a connection waits and is sent later', async ($, on) => {
  const { clock, remote } = await world(on, { account: ACCOUNT })
  edited(on)
  await $.session.start({ cwd: '/', surface: 'desktop', isInteractive: true })
  await clock.advance(10)
  const [card, panel] = [await $.ui.mount(CARD), await $.ui.mount(PANEL)]
  await until(clock, () => panel.find({ type: 'Button', text: /Temel/ }))
  remote.isDown = true
  await $.tool.call(edit)
  await clock.advance(10)
  await card.press({ key: (await until(clock, () => card.find({ type: 'Button', text: 'iyi' }))).key! })
  expect(await card.find({ type: 'Text', text: /Doğru/ })).toBeDefined()
  expect(await panel.find({ type: 'Text', text: /1 cevap gönderilmeyi bekliyor/ })).toBeDefined()
  remote.isDown = false
  await $.prompt.submit({ text: 'merhaba', wait: false, origin: { kind: 'human' } } as never)
  await clock.advance(10)
  expect(remote.answers).toHaveLength(1)
  expect(await panel.find({ type: 'Text', text: /cevap gönderilmeyi/ })).toBeUndefined()
  await card.unmount()
  await panel.unmount()
})

test('a second computer: of each topic, the one that is further stays', async ($, on) => {
  const { clock, remote } = await world(on, {
    account: { ...ACCOUNT, isBroughtIn: false }, progress: LOCAL, waiting: [{ topic: 'types', question: 'types-1', choice: 0, aboutCode: false, day: TODAY - 1 }],
  })
  // Another editor writes at the same moment.
  remote.busy = 2
  remote.topics = [{ id: 'linq', step: 3, level: 1, last: TODAY, up: TODAY, questions: [] }]
  await $.session.start({ cwd: '/', surface: 'desktop', isInteractive: true })
  await clock.advance(10)
  const panel = await $.ui.mount(PANEL)
  await until(clock, async () => (remote.calls.includes('GET /me/progress') ? panel.find({ type: 'Button', text: /@?Temel/ }) : undefined))
  // What waited is in the record that went.
  expect(remote.answers).toHaveLength(0)
  expect(await stepOf(panel, 'linq')).toBe('3')
  expect(await stepOf(panel, 'types')).toBe('2')
  await panel.unmount()
})

test('a session the server ended signs out here and keeps what is known', async ($, on) => {
  const { clock, remote } = await world(on, { account: ACCOUNT, progress: LOCAL })
  remote.isOver = true
  await $.session.start({ cwd: '/', surface: 'desktop', isInteractive: true })
  await clock.advance(10)
  const panel = await $.ui.mount(PANEL)
  await until(clock, () => panel.find({ type: 'Text', text: /Oturumun bitmiş/ }))
  expect(await panel.find({ type: 'Button', key: 'sign-in' })).toBeDefined()
  expect(await stepOf(panel, 'types')).toBe('2')
  await panel.unmount()
})

test('a record the server did not take stays here', async ($, on) => {
  const { clock, remote } = await world(on, { account: { ...ACCOUNT, isBroughtIn: false }, progress: LOCAL })
  remote.busy = 3
  await $.session.start({ cwd: '/', surface: 'desktop', isInteractive: true })
  await clock.advance(10)
  const panel = await $.ui.mount(PANEL)
  await until(clock, () => panel.find({ type: 'Text', text: /sonra yeniden denenecek/ }))
  expect(await stepOf(panel, 'types')).toBe('2')
  expect(remote.calls).not.toContain('GET /me/progress')
  await panel.unmount()
})

test('no code, file name or prompt goes to the server or onto the disk', async ($, on) => {
  const { clock, remote } = await world(on, { account: ACCOUNT })
  edited(on)
  await $.session.start({ cwd: 'C:\\x', surface: 'desktop', isInteractive: true })
  await $.prompt.submit({ text: 'gizli-istek', wait: false, origin: { kind: 'human' } } as never)
  await clock.advance(10)
  await $.tool.call(edit)
  await clock.advance(10)
  const card = await $.ui.mount(CARD)
  await card.press({ key: (await until(clock, () => card.find({ type: 'Button', text: 'iyi' }))).key! })
  await until(clock, async () => (remote.answers.length > 0 ? true : undefined))
  expect(remote.kept.length).toBeGreaterThan(0)
  for (const out of [...remote.sent, ...remote.kept]) expect(out).not.toMatch(/Orders|IsOpen|Load\(|gizli-istek|C:\\+x/)
  expect(Object.keys(remote.answers[0]!).sort()).toEqual(['aboutCode', 'choice', 'day', 'question', 'topic'])
  await card.unmount()
})

test('a private file brings no question about it', async ($, on) => {
  const { clock } = await world(on, {})
  on('tool.call', () => ({
    result: { filePath: 'C:\\x\\secrets.cs', oldString: '', newString: '', originalFile: null, userModified: false, replaceAll: false,
      structuredPatch: [{ oldStart: 1, oldLines: 0, newStart: 1, newLines: 1, lines: ['+return all.Where(o => o.IsOpen);'] }] },
  }))
  await $.session.start({ cwd: '/', surface: 'desktop', isInteractive: true })
  await clock.advance(10)
  const [card, panel] = [await $.ui.mount(CARD), await $.ui.mount(PANEL)]
  await until(clock, () => panel.find({ type: 'Button', text: /Temel/ }))
  await $.tool.call({ ...edit, file_path: 'C:\\x\\secrets.cs' })
  await clock.advance(1_000)
  expect(await card.find({ type: 'Text', text: /yazılan koddan/ })).toBeUndefined()
  await card.unmount()
  await panel.unmount()
})

test('the map: a branch opens and closes, a rank grows the tree, a topic asks its question', async ($, on) => {
  const { clock } = await world(on, { progress: LOCAL })
  await $.session.start({ cwd: '/', surface: 'desktop', isInteractive: true })
  await clock.advance(10)
  const [card, panel] = [await $.ui.mount(CARD), await $.ui.mount(PANEL)]
  await until(clock, () => panel.find({ type: 'Button', key: 'ask:types' }))
  await panel.press({ key: 'open:net/b' })
  expect(await panel.find({ type: 'Button', key: 'ask:types' })).toBeUndefined()
  // A pressed button comes back under another key: the app then takes the focus off it.
  expect(await panel.find({ type: 'Button', key: 'open:net/b' })).toBeUndefined()
  await panel.press({ key: 'open:net/b~' })
  await panel.press({ key: 'ask:types' })
  expect(await card.find({ type: 'Text', text: 'TYPES' })).toBeDefined()
  await panel.press({ key: 'rank:dotnet:middle' })
  await clock.advance(10)
  expect(await until(clock, () => panel.find({ type: 'Text', text: 'hedefin' }))).toBeDefined()
  await card.unmount()
  await panel.unmount()
})

test('over the whole window every branch is open and the card is on it', async ($, on) => {
  const { clock } = await world(on, {})
  await $.session.start({ cwd: '/', surface: 'desktop', isInteractive: true })
  await clock.advance(10)
  const panel = await $.ui.mount({ ...PANEL, props: { ...PANEL.props, placement: 'full', bodyColumns: 140 } })
  await until(clock, () => panel.find({ type: 'Button', key: 'ask:types' }))
  expect(await panel.find({ type: 'Button', key: 'open:net/b' })).toBeUndefined()
  await panel.press({ key: 'ask:linq' })
  await panel.press({ key: (await until(clock, () => panel.find({ type: 'Button', text: 'iyi' }))).key! })
  expect(await panel.find({ type: 'Text', text: /Doğru/ })).toBeDefined()
  await panel.unmount()
})

const LOCAL_TOPICS: Topics = [{ id: 'types', step: 2, level: 1, last: TODAY - 1, up: TODAY - 1, questions: [] }]
const asked = (remote: { calls: string[] }, pack: string) => remote.calls.filter(c => c === `GET /packs/${pack}.json`).length
const says = () => ({ text: 'merhaba', wait: false, origin: { kind: 'human' } }) as never
const TROUBLE = 'Sorular şu an indirilemiyor, eldekilerle devam ediyoruz.'

test('a pack that cannot be had does not stop the others, and is not asked for at every prompt', async ($, on) => {
  const { clock, remote } = await world(on, {})
  edited(on)
  remote.packs.index = await indexOf(PACK, ['arch'])
  remote.fails.add('arch')
  await $.session.start({ cwd: '/', surface: 'desktop', isInteractive: true })
  await clock.advance(10)
  const [card, panel] = [await $.ui.mount(CARD), await $.ui.mount(PANEL)]
  await until(clock, () => panel.find({ type: 'Text', text: TROUBLE }))
  // The reason is only in the debug log.
  expect(await panel.find({ type: 'Text', text: /HTTP|503|\.json/ })).toBeUndefined()
  expect(remote.logs.filter(l => l.includes('503'))).toEqual(["debug: LearnAlongAI: arch.json couldn't be downloaded: Error: HTTP 503"])

  await $.tool.call(edit)
  await clock.advance(10)
  await until(clock, () => card.find({ type: 'Text', text: /yazılan koddan/ }))
  for (let turn = 0; turn < 5; turn++) {
    await $.prompt.submit(says())
    await $.tool.call(edit)
    await clock.advance(20_000)
  }
  expect([asked(remote, 'index'), asked(remote, 'net'), asked(remote, 'arch')]).toEqual([1, 1, 1])

  // Ten minutes later it's tried again, and now it comes.
  remote.fails.clear()
  await clock.advance(10 * 60_000)
  await card.press({ key: (await until(clock, () => card.find({ type: 'Button', text: 'iyi' }))).key! })
  await $.tool.call(edit)
  await $.prompt.submit(says())
  await clock.advance(20_000)
  await until(clock, async () => (asked(remote, 'arch') === 2 ? true : undefined))
  await until(clock, async () => ((await panel.find({ type: 'Text', text: TROUBLE })) === undefined ? true : undefined))
  await card.unmount()
  await panel.unmount()
})

test('without any question it is tried again later, or at once when the user asks', async ($, on) => {
  const { clock, remote } = await world(on, {})
  remote.fails.add('index')
  await $.session.start({ cwd: '/', surface: 'desktop', isInteractive: true })
  await clock.advance(10)
  const panel = await $.ui.mount(PANEL)
  await until(clock, () => panel.find({ type: 'Text', text: 'Sorular şu an indirilemiyor, birazdan yeniden denenecek.' }))
  for (let turn = 0; turn < 5; turn++) {
    await $.prompt.submit(says())
    await clock.advance(20_000)
  }
  expect(asked(remote, 'index')).toBe(1)
  remote.fails.clear()
  await panel.press({ key: 'retry' })
  await until(clock, () => panel.find({ type: 'Button', text: /Temel/ }))
  expect(await panel.find({ type: 'Text', text: /indirilemiyor/ })).toBeUndefined()
  await panel.unmount()
})

test('when a newer pack cannot be had, the older one goes on', async ($, on) => {
  const { clock, remote } = await world(on, {})
  edited(on)
  await $.session.start({ cwd: '/', surface: 'desktop', isInteractive: true })
  await clock.advance(10)
  await until(clock, async () => (asked(remote, 'net') === 1 ? true : undefined))
  // The next day the server has a newer pack, but it can't be downloaded.
  remote.packs.index = await indexOf(`${PACK} `)
  remote.fails.add('net')
  await clock.advance(DAY)
  await $.prompt.submit(says())
  await clock.advance(10)
  await until(clock, async () => (asked(remote, 'net') === 2 ? true : undefined))
  await $.tool.call(edit)
  await clock.advance(10)
  const card = await $.ui.mount(CARD)
  await until(clock, () => card.find({ type: 'Text', text: /yazılan koddan/ }))
  expect(asked(remote, 'net')).toBe(2)
  await card.unmount()
})

test('a roadmap without a single question here is not added, and the others stay', async ($, on) => {
  const { clock, remote } = await world(on, { settings: { tracks: [], english: false, updated: 0 } })
  remote.fails.add('net')
  await $.session.start({ cwd: '/', surface: 'desktop', isInteractive: true })
  await $.command.run({ command: 'learnalongai', args: '' } as never)
  await clock.advance(10)
  const panel = await $.ui.mount(PANEL)
  await until(clock, () => panel.find({ type: 'Button', key: 'add:dotnet' }))
  await panel.press({ key: 'add:dotnet' })
  await until(clock, async () => (asked(remote, 'net') === 1 ? true : undefined))
  await clock.advance(10)
  expect(await panel.find({ type: 'Button', key: 'add:dotnet~' })).toBeDefined()
  remote.fails.clear()
  await panel.press({ key: 'add:dotnet~' })
  await until(clock, () => panel.find({ type: 'Button', text: /Temel/ }))
  await panel.unmount()
})

test('every roadmap has its own button: the chosen ones to stop, the others to add', async ($, on) => {
  const { clock, remote } = await world(on, {})
  const index = JSON.parse(await indexOf())
  remote.packs.index = JSON.stringify({ ...index, tracks: [...index.tracks, { ...index.tracks[0], id: 'go', title: both('Go Developer') }] })
  await $.session.start({ cwd: '/', surface: 'desktop', isInteractive: true })
  await clock.advance(10)
  const panel = await $.ui.mount(PANEL)
  await panel.press({ key: (await until(clock, () => panel.find({ type: 'Button', key: 'add:go' }))).key! })
  await until(clock, () => panel.find({ type: 'Button', key: 'drop:go' }))
  expect(await panel.find({ type: 'Button', key: 'drop:dotnet' })).toBeDefined()
  await panel.press({ key: 'drop:dotnet' })
  await until(clock, () => panel.find({ type: 'Button', key: 'add:dotnet' }))
  expect(await panel.find({ type: 'Button', key: 'drop:go' })).toBeDefined()
  await panel.unmount()
})

test('packs the server changed during the day come with their new list', async ($, on) => {
  const { clock, remote } = await world(on, {})
  const withArch = async () => {
    const index = JSON.parse(await indexOf())
    return { ...index, tracks: [...index.tracks, { ...index.tracks[0], id: 'arch', title: both('Mimar'), packs: ['arch'], junior: ['cqrs'] }] }
  }
  remote.packs.index = JSON.stringify(await withArch())
  await $.session.start({ cwd: '/', surface: 'desktop', isInteractive: true })
  await clock.advance(10)
  const panel = await $.ui.mount(PANEL)
  const key = (await until(clock, () => panel.find({ type: 'Button', key: 'add:arch' }))).key!
  const newer = `${ARCH} `
  const index = await withArch()
  remote.packs.arch = newer
  remote.packs.index = JSON.stringify({ ...index, packs: [index.packs[0], await packed('arch', newer)] })
  await panel.press({ key })
  await until(clock, () => panel.find({ type: 'Button', key: 'drop:arch' }))
  expect(await panel.find({ type: 'Text', text: /indirilemiyor/ })).toBeUndefined()
  expect(asked(remote, 'index')).toBe(2)
  await panel.unmount()
})

test('a sign-in goes on after the plugin is loaded again', async ($, on) => {
  const { clock, remote } = await world(on, { progress: LOCAL })
  const start = () => $.session.start({ cwd: '/', surface: 'desktop', isInteractive: true })
  await start()
  await clock.advance(10)
  const panel = await $.ui.mount(PANEL)
  await panel.press({ key: 'sign-in' })
  await start()
  await clock.advance(10)
  expect(await panel.find({ type: 'Text', text: 'KOD-42' })).toBeDefined()
  remote.isJoined = true
  await clock.advance(3_100)
  await until(clock, () => panel.find({ type: 'Text', text: /@ada/ }))
  // Asked once: the first one's clock was stopped.
  expect(remote.calls.filter(c => c === 'POST /sign-in/abc/session')).toHaveLength(1)
  expect(remote.topics.map(t => [t.id, t.step])).toEqual([['types', 2]])
  // What it asked with was never on the disk.
  expect(remote.kept.join()).not.toContain('s3')
  await panel.unmount()
})

test('who is signed in is on top: the name, the picture and the points', async ($, on) => {
  const { clock, remote } = await world(on, { account: ACCOUNT })
  remote.topics = LOCAL_TOPICS
  await $.session.start({ cwd: '/', surface: 'desktop', isInteractive: true })
  await clock.advance(10)
  const panel = await $.ui.mount(PANEL)
  await until(clock, () => panel.find({ type: 'Image' }))
  expect(await panel.find({ type: 'Text', text: '@ada' })).toBeDefined()
  expect(await panel.find({ type: 'Text', text: 'Developer Score 2' })).toBeDefined()
  // The app lifts such a box over the panel, and the wheel stops there.
  expect(JSON.stringify(await panel.drawn())).not.toContain('"display":"none"')
  expect(await panel.find({ type: 'Button', key: 'sign-in' })).toBeUndefined()
  await $.prompt.submit(says())
  await clock.advance(20_000)
  // Once, and without the key.
  expect(remote.faces).toEqual(['https://avatars.githubusercontent.com/u/7?s=96'])
  await panel.press({ key: 'sign-out' })
  await until(clock, () => panel.find({ type: 'Button', key: 'sign-in' }))
  expect(await panel.find({ type: 'Image' })).toBeUndefined()
  await panel.unmount()
})

test('paused: the card goes, no question comes until the time is up, and it can be resumed early', async ($, on) => {
  const { clock } = await world(on, {})
  edited(on)
  await $.session.start({ cwd: '/', surface: 'desktop', isInteractive: true })
  await clock.advance(10)
  const card = await $.ui.mount(CARD)
  const panel = await $.ui.mount(PANEL)
  const work = async () => {
    await $.prompt.submit(says())
    await $.tool.call(edit)
    await clock.advance(20_000)
    // The rules run outside the clock.
    for (let tries = 0; tries < 200; tries++) await clock.settle()
  }
  const hasCard = async () => (await card.find({ type: 'Button', text: 'Sonra' })) !== undefined

  await work()
  await until(clock, async () => ((await hasCard()) ? true : undefined))
  const button = /choose:[^"]+/.exec(JSON.stringify(await card.drawn()))
  await card.press({ key: button![0] })
  for (const label of ['5 dk', '30 dk', '1 saat', '2 saat', '8 saat', '24 saat', '1 hafta', '1 ay']) expect(await card.find({ type: 'Text', text: label })).toBeDefined()
  await card.press({ key: `pause:${3_600_000}` })
  expect(await hasCard()).toBe(false)
  await work()
  expect(await hasCard()).toBe(false)
  expect(await panel.find({ type: 'Text', text: /1 saat kaldı|60 dk kaldı/ })).toBeDefined()
  await panel.press({ key: 'resume' })
  await work()
  await until(clock, async () => ((await hasCard()) ? true : undefined))

  await panel.press({ key: 'pause' })
  await panel.press({ key: `pause:${300_000}` })
  expect(await hasCard()).toBe(false)
  await clock.advance(200_000)
  await work()
  expect(await hasCard()).toBe(false)
  await clock.advance(100_000)
  await work()
  await until(clock, async () => ((await hasCard()) ? true : undefined))
  await card.unmount()
  await panel.unmount()
})

test('a project in a folder named for secrets has ordinary files', async ($, on) => {
  const { clock, remote } = await world(on, {})
  const pack = JSON.stringify({ ...JSON.parse(PACK), files: ['cs', 'yaml'] })
  remote.packs = { ...remote.packs, index: await indexOf(pack), net: pack }
  remote.cwd = 'C:\\x\\secrets-rotator'
  on('tool.call', () => ({
    result: { filePath: 'C:\\x\\secrets-rotator\\app.yaml', oldString: '', newString: '', originalFile: null, userModified: false, replaceAll: false,
      structuredPatch: [{ oldStart: 1, oldLines: 0, newStart: 1, newLines: 1, lines: ['+query: all.Where(o)'] }] },
  }))
  await $.session.start({ cwd: 'C:\\x\\secrets-rotator', surface: 'desktop', isInteractive: true })
  await clock.advance(10)
  const card = await $.ui.mount(CARD)
  await $.tool.call({ ...edit, file_path: 'C:\\x\\secrets-rotator\\app.yaml' })
  await clock.advance(10)
  await until(clock, () => card.find({ type: 'Text', text: /yazılan koddan/ }))
  await card.unmount()
})

test('a badge is public only after a yes, its line is copied, and it can be made private again', async ($, on) => {
  const { clock, remote } = await world(on, { account: ACCOUNT })
  remote.badges = [
    { track: 'dotnet', language: null, rank: 'junior', earnedOn: null, percent: 12, public: false },
    { track: 'dotnet', language: null, rank: 'middle', earnedOn: null, percent: 0, public: false },
  ]
  await $.session.start({ cwd: '/', surface: 'desktop', isInteractive: true })
  await clock.advance(10)
  const panel = await $.ui.mount(PANEL)
  await until(clock, () => panel.find({ type: 'Button', key: 'share:dotnet::junior' }))
  // Only the rank aimed at, until another is earned.
  expect(await panel.find({ type: 'Button', key: 'share:dotnet::middle' })).toBeUndefined()

  await panel.press({ key: 'share:dotnet::junior' })
  expect(await panel.find({ type: 'Text', text: /Rozeti herkes görebilir/ })).toBeDefined()
  await panel.press({ key: 'keep:dotnet::junior' })
  await panel.press({ key: 'share:dotnet::junior' })
  expect(remote.calls.filter(c => c.startsWith('PUT'))).toEqual([])
  expect(remote.copied).toEqual([])

  await panel.press({ key: 'show-badge:dotnet::junior' })
  await until(clock, () => panel.find({ type: 'Button', key: 'hide:dotnet::junior' }))
  expect(remote.calls.filter(c => c.startsWith('PUT'))).toEqual(['PUT /me/badges/dotnet/junior'])
  expect(remote.copied).toEqual(['<rozet junior>'])

  await panel.press({ key: 'hide:dotnet::junior' })
  await until(clock, () => panel.find({ type: 'Button', key: 'share:dotnet::junior' }))
  expect(remote.badges[0]!.public).toBe(false)
  await panel.press({ key: 'sign-out' })
  await until(clock, () => panel.find({ type: 'Button', key: 'sign-in' }))
  expect(await panel.find({ type: 'Text', text: 'Rozetler' })).toBeUndefined()
  await panel.unmount()
})

test('a server without badges shows none and says nothing', async ($, on) => {
  const { clock, remote } = await world(on, { account: ACCOUNT })
  await $.session.start({ cwd: '/', surface: 'desktop', isInteractive: true })
  await clock.advance(10)
  const panel = await $.ui.mount(PANEL)
  await until(clock, async () => (remote.calls.includes('GET /me/badges') ? true : undefined))
  await clock.settle()
  expect(await panel.find({ type: 'Text', text: 'Rozetler' })).toBeUndefined()
  expect(await panel.find({ type: 'Button', key: 'retry' })).toBeUndefined()
  await panel.unmount()
})

test('a green topic is asked again for a badge, only when that is on and its day has come', async ($, on) => {
  const green = (id: string) => ({ id, step: 8, level: 3, last: TODAY - 9, up: TODAY - 9, questions: [{ id: `${id}-1`, known: true, day: TODAY - 9 }] })
  const { clock, remote } = await world(on, { account: ACCOUNT })
  remote.topics = [green('types'), green('linq')]
  remote.badges = [{ track: 'dotnet', language: null, rank: 'junior', earnedOn: null, percent: 12, public: false }]
  remote.counts = [{ id: 'types', step: 2, next: TODAY + 1 }, { id: 'linq', step: 2, next: TODAY }]
  await $.session.start({ cwd: '/', surface: 'desktop', isInteractive: true })
  await clock.advance(10)
  const [card, panel] = [await $.ui.mount(CARD), await $.ui.mount(PANEL)]
  await until(clock, () => panel.find({ type: 'Button', key: 'repeat' }))
  const work = async () => {
    await $.prompt.submit(says())
    await clock.advance(20_000)
    for (let tries = 0; tries < 200; tries++) await clock.settle()
  }
  await work()
  expect(await card.find({ type: 'Button', text: 'Sonra' })).toBeUndefined()

  await panel.press({ key: 'repeat' })
  expect(await panel.find({ type: 'Button', text: '✓ Rozet için tekrar sor' })).toBeDefined()
  await work()
  await until(clock, () => card.find({ type: 'Text', text: 'rozetin için tekrar' }))
  expect(await card.find({ type: 'Text', text: 'LINQ' })).toBeDefined()
  await card.press({ key: (await until(clock, () => card.find({ type: 'Button', text: 'iyi' }))).key! })
  await until(clock, () => card.find({ type: 'Text', text: /Rozetin için sayılır/ }))
  await until(clock, async () => (remote.answers.length > 0 ? true : undefined))
  expect(remote.answers[0]).toMatchObject({ topic: 'linq', aboutCode: false })
  // Once a day, and the other's day hasn't come.
  await work()
  expect(await card.find({ type: 'Text', text: 'rozetin için tekrar' })).toBeUndefined()
  await card.unmount()
  await panel.unmount()
})

test('leaving deletes the account only after a yes, and what is known here stays', async ($, on) => {
  const { clock, remote } = await world(on, { account: ACCOUNT })
  remote.topics = LOCAL_TOPICS
  await $.session.start({ cwd: '/', surface: 'desktop', isInteractive: true })
  await clock.advance(10)
  const panel = await $.ui.mount(PANEL)
  await until(clock, () => panel.find({ type: 'Image' }))
  const before = await stepOf(panel, 'types')

  await panel.press({ key: 'leave' })
  await panel.press({ key: 'leave-no' })
  expect(await panel.find({ type: 'Button', key: 'leave-yes' })).toBeUndefined()
  expect(remote.calls).not.toContain('DELETE /me')

  await panel.press({ key: 'leave' })
  remote.isDown = true
  await panel.press({ key: 'leave-yes' })
  await until(clock, () => panel.find({ type: 'Button', key: 'leave' }))
  expect(await panel.find({ type: 'Text', text: '@ada' })).toBeDefined()

  remote.isDown = false
  await panel.press({ key: 'leave' })
  await panel.press({ key: 'leave-yes' })
  await until(clock, () => panel.find({ type: 'Button', key: 'sign-in' }))
  expect(remote.calls).toContain('DELETE /me')
  expect(await panel.find({ type: 'Button', key: 'leave' })).toBeUndefined()
  expect(await stepOf(panel, 'types')).toBe(before)
  await panel.unmount()
})
