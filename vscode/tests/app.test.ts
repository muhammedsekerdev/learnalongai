import assert from 'node:assert/strict'
import { readdir, readFile, stat } from 'node:fs/promises'
import { join } from 'node:path'
import { test } from 'node:test'
import { setTimeout as wait } from 'node:timers/promises'

import { hunksOf } from '../src/rules.ts'
import { dotnet, LINQ, rules, setUp } from './standin.ts'

const change = (text = LINQ, path = 'src/Shop/VerySecretProject.cs', old = '') => ({ file: `C:\\work\\${path}`, path, root: 'C:\\work', old, text })
const studying = async (host = {}) => {
  const s = await setUp(host)
  await s.app.did({ do: 'add', track: 'dotnet' })
  assert.deepEqual(s.shown().panel.tracks, [dotnet])
  return s
}

test('new code brings a question about it, with its lines', async t => {
  const s = await studying()
  t.after(s.close)
  await s.app.changed([change('nothing to ask\n', 'notes.txt'), change()])
  const card = s.shown().card!
  assert.deepEqual([card.why, card.path], ['Code', 'VerySecretProject.cs'])
  assert.ok(card.code!.lines.some(l => l.startsWith('+') && l.includes('.Where(')))
  assert.deepEqual(card.order.toSorted(), card.options.map((_, ix) => ix))
})

test('only the new lines count, and passwords are hidden', async () => {
  const engine = await rules()
  const old = 'var a = numbers.Where(n => n > 1);\n'
  assert.deepEqual(hunksOf({ old: '', text: 'a\n' }), [{ line: 1, lines: ['+a', '+'] }])
  const s = await studying()
  const pick = (from: string, text: string) => s.engine('pick', { tracks: [dotnet], progress: {}, today: 1, path: 'a.cs', hunks: hunksOf({ old: from, text }) })
  assert.equal(pick(old, `${old}// done\n`), null, 'LINQ was there before')
  const shown = JSON.stringify(pick('', `var password = "hunter2-hunter2";\n${LINQ}`)!.code)
  assert.ok(shown.includes('…') && !shown.includes('hunter2'), shown)
  assert.deepEqual(engine('private', { paths: ['src/a.cs', '.env', 'a/secrets.json'], root: '' }), [false, true, true])
  s.close()
})

test('a question that waits is not replaced, and the next one leaves time', async t => {
  const s = await studying({ gap: () => 150 })
  t.after(s.close)
  await s.app.changed([change()])
  const first = s.shown().card!
  await s.app.changed([change('await Task.Delay(1);\nasync Task Go() {}\n')])
  assert.equal(s.shown().card!.id, first.id)
  await s.app.did({ do: 'close' })
  await s.app.changed([change('public async Task Go() { await Task.Delay(1); }\n')])
  assert.equal(s.shown().card, null, 'not right after the last one')
  assert.equal(s.shown().hasCode, true)
  await wait(400)
  assert.equal(s.shown().card?.why, 'Code', 'then by itself')
})

test('a wrong answer teaches, a right one moves the topic', async t => {
  const s = await studying()
  t.after(s.close)
  await s.app.changed([change()])
  const asked = s.shown().card!
  await s.app.did({ do: 'pick', card: 'another', choice: 0 })
  assert.equal(s.shown().card!.picked, null)
  await s.app.did({ do: 'pick', card: asked.id, choice: asked.order.find(ix => ix !== asked.answer)! })
  const wrong = s.shown().card!
  assert.deepEqual([wrong.outcome!.right, wrong.outcome!.to, wrong.explain.en.length > 0], [false, 0, true])
  await s.app.did({ do: 'pick', card: asked.id, choice: asked.answer })
  assert.equal(s.shown().card!.picked, wrong.picked, 'one answer each')
  await s.app.did({ do: 'ask', topic: asked.topic })
  const next = s.shown().card!
  await s.app.did({ do: 'pick', card: next.id, choice: next.answer })
  assert.deepEqual([s.shown().card!.outcome!.to, s.shown().panel.skills!.score], [1, 1])
})

test('nothing of the code is sent or written to the disk', async t => {
  const s = await studying()
  t.after(s.close)
  s.server.state.isConfirmed = true
  await s.remote.check(await s.remote.start())
  await s.app.sync()
  await s.app.changed([change()])
  const card = s.shown().card!
  await s.app.did({ do: 'pick', card: card.id, choice: 0 })
  await s.app.did({ do: 'report', card: card.id, note: 'The answer is wrong' })
  await s.app.sync()
  assert.equal(s.shown().report, 'sent')
  const paths = s.server.sent.map(r => `${r.method} ${r.path}`)
  for (const path of ['POST /answers', 'POST /reports', 'POST /me/progress']) assert.ok(paths.includes(path), path)
  const files = await readdir(s.place, { recursive: true })
  const texts = await Promise.all(files.map(async f => ((await stat(join(s.place, f))).isFile() && !f.includes('packs') ? readFile(join(s.place, f), 'utf8') : '')))
  const all = JSON.stringify(s.server.sent) + texts.join()
  for (const word of ['VerySecretProject', 'numbers.Where', 'Shop', 'work']) assert.ok(!all.includes(word), word)
})

test('a report without signing in has no name', async t => {
  const s = await studying()
  t.after(s.close)
  await s.app.did({ do: 'more' })
  const card = s.shown().card!
  await s.app.did({ do: 'report', card: card.id, note: '  no  ' })
  assert.equal(s.shown().report, null, 'too short')
  s.server.state.instead.set('POST /reports', 429)
  await s.app.did({ do: 'report', card: card.id, note: 'It is wrong' })
  assert.equal(s.shown().report, 'tooMany')
  s.server.state.instead.clear()
  await s.app.did({ do: 'report', card: card.id, note: 'It is wrong' })
  const sent = s.server.sent.at(-1)!
  assert.deepEqual([JSON.parse(sent.body), sent.key], [{ question: card.question, note: 'It is wrong', language: 'en' }, undefined])
})

test('without questions there is a plain error, and the roadmap is not taken', async t => {
  const s = await setUp()
  t.after(s.close)
  s.server.state.instead.set('GET /packs/index.json', 500)
  await s.app.did({ do: 'ready' })
  assert.match(s.shown().panel.trouble!.tr, /indirilemiyor/)
  s.server.state.instead.clear()
  s.server.state.instead.set('GET /packs/go.json', 500).set('GET /packs/git.json', 500).set('GET /packs/design.json', 500)
  await s.app.did({ do: 'add', track: 'go' })
  assert.deepEqual(s.shown().panel.tracks, [])
  assert.match(s.shown().panel.trouble!.en, /can't be downloaded/)
  s.server.state.instead.clear()
  await s.app.did({ do: 'add', track: 'go' })
  assert.deepEqual([s.shown().panel.tracks.length, s.shown().panel.trouble], [1, null])
})

test('languages, ranks and dropping a roadmap keep what is known', async t => {
  const s = await studying()
  t.after(s.close)
  await s.app.did({ do: 'speak' })
  assert.equal(s.shown().panel.english, false)
  await s.app.did({ do: 'add', track: 'backend' })
  await s.app.did({ do: 'set', track: 'backend', to: { language: 'dotnet', rank: 'middle' } })
  const road = s.shown().panel.skills!.roadmaps[1]!
  assert.deepEqual([road.track, road.language, road.rank], ['backend', 'dotnet', 'middle'])
  await s.app.did({ do: 'drop', track: 'dotnet' })
  assert.deepEqual(s.shown().panel.tracks.map(c => c.track), ['backend'])
})

test('signing in opens our own page, and the key never reaches the view', async t => {
  const s = await studying()
  t.after(s.close)
  await s.app.did({ do: 'signIn' })
  assert.deepEqual([s.shown().signIn, s.opened], [{ code: 'AB-12' }, [`${s.server.address}/sign-in/one`]])
  s.server.state.isConfirmed = true
  await wait(3_600)
  assert.deepEqual([s.shown().signIn, s.shown().panel.name, s.shown().profile!.score], [null, 'tester', 7])
  assert.ok(!JSON.stringify(s.shown()).includes(s.server.state.key))
  await s.app.did({ do: 'signOut' })
  assert.deepEqual([s.shown().panel.name, s.shown().profile], [null, null])
})

test('a long file is looked at fast', async t => {
  const s = await studying()
  t.after(s.close)
  // As much as changes.ts lets through.
  const lines = (word: string) => Array.from({ length: 8_000 }, (_, n) => `var ${n % 8 === 0 ? word : 'same'}${n} = ${n * 7};`).join('\n')
  const start = performance.now()
  await s.app.changed([change(lines('b'), 'a.cs', lines('a'))])
  const took = performance.now() - start
  t.diagnostic(`${Math.round(took)} ms`)
  assert.ok(took < 1_000, `${took} ms`)
})

test('a topic that was green before there was a repeat less stays green', async t => {
  const s = await studying()
  t.after(s.close)
  const [branch] = s.shown().panel.skills!.roadmaps[0]!.branches
  const { id } = branch!.topics[0]!
  await s.store.change(now => ({ ...now, progress: { topics: { [id]: { step: 8, last: 1, up: 1, level: 1, questions: {} } } } }))
  await s.app.show()
  const { due, roadmaps } = s.shown().panel.skills!
  assert.deepEqual([due, roadmaps[0]!.green, roadmaps[0]!.branches[0]!.green], [0, 1, 1])
})

test('leaving deletes the account on the server, and what is known here stays', async t => {
  const s = await studying()
  t.after(s.close)
  await s.app.did({ do: 'more' })
  const card = s.shown().card!
  await s.app.did({ do: 'pick', card: card.id, choice: card.answer })
  s.server.state.isConfirmed = true
  await s.remote.check(await s.remote.start())
  await s.app.sync()
  const before = (await s.store.read()).progress
  assert.equal(before.topics![card.topic]!.step, 1)

  s.server.state.instead.set('DELETE /me', 503)
  await s.app.did({ do: 'leave' })
  assert.equal(s.shown().panel.name, 'tester')
  assert.match(s.told.at(-1)!, /couldn't be completed/)

  s.server.state.instead.clear()
  await s.app.did({ do: 'leave' })
  assert.deepEqual([s.shown().panel.name, s.shown().profile, await s.secrets.get()], [null, null, undefined])
  assert.match(s.told.at(-1)!, /is deleted/)
  assert.deepEqual((await s.store.read()).progress, before)
})

test('leaving after the session has ended does not say it is deleted', async t => {
  const s = await studying()
  t.after(s.close)
  s.server.state.isConfirmed = true
  await s.remote.check(await s.remote.start())
  await s.app.sync()
  s.server.state.key = 'another'
  await s.app.did({ do: 'leave' })
  assert.deepEqual([s.shown().panel.name, s.shown().profile], [null, null])
  assert.match(s.told.at(-1)!, /couldn't be confirmed/)
})
