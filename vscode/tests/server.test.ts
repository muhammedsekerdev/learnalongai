import assert from 'node:assert/strict'
import { test } from 'node:test'

import { Store } from '../src/kept.ts'
import { addressOf, SignedOut } from '../src/server.ts'
import { folder, setUp } from './standin.ts'

const answer = (question: string, day = 100) => ({ topic: 'linq', question, choice: 0, aboutCode: true, day })
const topic = (step: number) => ({ step, last: 100, up: 100, level: 1, questions: { q: { known: true, day: 100 } } })

test('the key goes only to a secure address or this computer', () => {
  assert.equal(addressOf('https://learn.example/'), 'https://learn.example')
  assert.equal(addressOf('http://127.0.0.1:5179'), 'http://127.0.0.1:5179')
  for (const bad of ['http://learn.example', 'https://a@b.example', 'https://a.example/path', 'ftp://a', '', undefined]) assert.throws(() => addressOf(bad), String(bad))
})

async function signedIn() {
  const s = await setUp()
  s.server.state.isConfirmed = true
  await s.store.change(now => ({ ...now, progress: { topics: { linq: topic(3) } } }))
  assert.deepEqual(await s.remote.check(await s.remote.start()), { name: 'tester' })
  return s
}

test('what was learned before signing in goes first, then the record is shared', async t => {
  const s = await signedIn()
  t.after(s.close)
  await s.remote.sync()
  assert.deepEqual(s.server.sent.slice(2).map(r => `${r.method} ${r.path}`), ['POST /me/progress', 'GET /me/progress'])
  assert.deepEqual((await s.store.read()).progress, { topics: { linq: topic(3) } })
  // Another editor went on meanwhile.
  s.server.state.topics = [{ id: 'linq', ...topic(4), questions: [{ id: 'q', known: true, day: 101 }] }]
  await s.remote.sync()
  assert.equal((await s.store.read()).progress.topics!.linq!.step, 4)
  assert.deepEqual(await s.remote.whoAmI(), { gitHubId: 1, name: 'tester', score: 7, place: 3 })
})

test('answers wait for a server that is away, and go once', async t => {
  const s = await signedIn()
  t.after(s.close)
  await s.remote.sync()
  await s.store.change(now => ({ ...now, answers: 2, waiting: [answer('a'), answer('b')] }))
  s.server.state.instead.set('POST /answers', 503)
  await assert.rejects(s.remote.sync())
  assert.equal((await s.store.read()).waiting.length, 2)
  s.server.state.instead.clear()
  const before = s.server.sent.length
  await Promise.all([s.remote.sync(), s.remote.sync()])
  assert.deepEqual(s.server.sent.slice(before).filter(r => r.path === '/answers').map(r => JSON.parse(r.body)), [answer('a'), answer('b')])
  assert.equal((await s.store.read()).waiting.length, 0)
})

test('a question the server does not know is let go; two editors at once are tried again', async t => {
  const s = await signedIn()
  t.after(s.close)
  await s.remote.sync()
  await s.store.change(now => ({ ...now, waiting: [answer('gone')] }))
  s.server.state.instead.set('POST /answers', 404)
  await s.remote.sync()
  assert.equal((await s.store.read()).waiting.length, 0)
  const before = s.server.sent.length
  s.server.state.instead.set('GET /me/progress', 409)
  await assert.rejects(s.remote.sync())
  assert.equal(s.server.sent.length - before, 3)
})

test('a session that ended signs out here, and keeps what is known', async t => {
  const s = await signedIn()
  t.after(s.close)
  await s.remote.sync()
  s.server.state.key = 'another'
  await assert.rejects(s.remote.sync(), SignedOut)
  const now = await s.store.read()
  assert.deepEqual([now.account, await s.secrets.get(), now.progress.topics!.linq!.step], [null, undefined, 3])
})

test('signing out works without a connection too', async t => {
  const s = await signedIn()
  s.close()
  t.after(s.close)
  await s.remote.signOut()
  assert.deepEqual([(await s.store.read()).account, await s.secrets.get()], [null, undefined])
})

test('the key is in no file', async t => {
  const s = await signedIn()
  t.after(s.close)
  assert.ok(!JSON.stringify(await s.store.read()).includes(s.server.state.key))
})

test('two windows lose no answer of each other', async () => {
  const at = await folder()
  const windows = [new Store(at), new Store(at), new Store(at)]
  await Promise.all(Array.from({ length: 60 }, (_, n) => windows[n % 3]!.change(now => ({ ...now, answers: now.answers + 1 }))))
  assert.equal((await windows[0]!.read()).answers, 60)
})
