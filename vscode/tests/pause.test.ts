import assert from 'node:assert/strict'
import { type TestContext, test } from 'node:test'

import { lasting, PAUSES } from '../src/pause.ts'
import { dotnet, LINQ, setUp } from './standin.ts'

const HOUR = 3_600_000
const change = { file: 'C:\\work\\a.cs', path: 'a.cs', root: 'C:\\work', old: '', text: LINQ }
/** The clock goes on only by `tick`; no time is asked between two questions but the least. */
const studying = async (t: TestContext) => {
  t.mock.timers.enable({ apis: ['Date'], now: Date.now() })
  const s = await setUp({ gap: () => 1 })
  t.after(s.close)
  await s.app.did({ do: 'add', track: 'dotnet' })
  return { ...s, write: async () => (t.mock.timers.tick(1_000), await s.app.changed([change]), s.shown().card) }
}

test('the times to pause for, and the time left, in words', () => {
  const [tr, en] = [(ms: number) => lasting(tr => tr, ms), (ms: number) => lasting((_, en) => en, ms)]
  assert.deepEqual(PAUSES.map(tr), ['5 dk', '30 dk', '1 saat', '2 saat', '8 saat', '24 saat', '1 hafta', '1 ay'])
  assert.deepEqual(PAUSES.map(en), ['5 minutes', '30 minutes', '1 hour', '2 hours', '8 hours', '24 hours', '1 week', '1 month'])
  assert.deepEqual([1, HOUR - 1, 90 * 60_000, 25 * HOUR].map(tr), ['1 dk', '60 dk', '2 saat', '2 gün'])
})

test('paused: the card goes, and none comes until the time is up', async t => {
  const s = await studying(t)
  assert.ok(await s.write())
  await s.app.did({ do: 'pause', ms: HOUR })
  assert.deepEqual([s.shown().card, s.shown().hasCode, s.told], [null, false, ['No questions for 1 hour.']])
  assert.equal(s.shown().pausedUntil, Date.now() + HOUR)
  assert.equal(await s.write(), null)
  assert.equal(s.shown().hasCode, false, 'its code is not kept')
  t.mock.timers.tick(HOUR - 5_000)
  assert.equal(await s.write(), null, 'just before the end')
  t.mock.timers.tick(5_000)
  assert.equal((await s.write())?.why, 'Code')
  assert.equal(s.shown().pausedUntil, 0)
})

test('paused: resumed early, new code brings a question at once', async t => {
  const s = await studying(t)
  await s.app.did({ do: 'pause', ms: PAUSES.at(-1)! })
  assert.equal(await s.write(), null)
  await s.app.did({ do: 'resume' })
  assert.equal(s.shown().pausedUntil, 0)
  assert.equal((await s.write())?.why, 'Code')
})

test('paused: a question the user asks for still comes', async t => {
  const s = await studying(t)
  await s.app.did({ do: 'pause', ms: HOUR })
  await s.app.did({ do: 'more' })
  const card = s.shown().card!
  await s.app.did({ do: 'ask', topic: s.shown().panel.skills!.roadmaps[0]!.branches[0]!.topics[0]!.id })
  assert.ok(s.shown().card!.id !== card.id && s.shown().pausedUntil > 0)
})

test('paused: in every window, and after a new start', async t => {
  const s = await studying(t)
  const other = await setUp({ gap: () => 1 }, s.place)
  t.after(other.close)
  await other.app.did({ do: 'ready' })
  await s.app.did({ do: 'pause', ms: HOUR })
  await other.app.changed([change])
  assert.deepEqual([other.shown().card, other.shown().pausedUntil > 0], [null, true])
  await other.app.did({ do: 'resume' })
  assert.equal((await s.write())?.why, 'Code', 'resumed there, it goes on here')
})

test('paused: the server hears nothing of it', async t => {
  const s = await studying(t)
  s.server.state.isConfirmed = true
  await s.remote.check(await s.remote.start())
  await s.app.sync()
  const before = s.server.sent.length
  await s.app.did({ do: 'pause', ms: HOUR })
  await s.app.did({ do: 'resume' })
  assert.equal(s.server.sent.length, before)
  assert.deepEqual((await s.store.read()).tracks, [dotnet])
})
