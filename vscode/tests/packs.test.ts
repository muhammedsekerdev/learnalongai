import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readdir, utimes, writeFile } from 'node:fs/promises'
import { join } from 'node:path'
import { test } from 'node:test'

import { Packs } from '../src/packs.ts'
import { dotnet, folder, packFile, rules, setUp } from './standin.ts'

const names = (sent: { path: string }[]) => sent.map(s => s.path.replace('/packs/', '').replace('.json', '')).sort()

test('only the packs of the chosen roadmap are downloaded, and once', async t => {
  const s = await setUp()
  t.after(s.close)
  const { here, roads } = await s.packs.ready([dotnet])
  assert.equal(here, 'all')
  assert.equal(roads.tracks.length, 7)
  assert.deepEqual(names(s.server.sent), ['design', 'dotnet', 'git', 'index'])
  await s.packs.ready([dotnet], true)
  assert.equal(s.server.sent.length, 4)
  // Another session finds them in the folder.
  const again = new Packs(join(s.place, 'packs'), await rules(), () => assert.fail('downloaded'), () => {})
  assert.equal((await again.ready([dotnet])).here, 'all')
})

test('a pack that is missing stops no other, and is tried again seldom', async t => {
  const s = await setUp()
  t.after(s.close)
  s.server.state.instead.set('GET /packs/git.json', 500)
  assert.equal((await s.packs.ready([dotnet])).here, 'some')
  const count = () => s.server.sent.filter(r => r.path === '/packs/git.json').length
  assert.equal(count(), 1)
  for (let n = 0; n < 5; n++) await s.packs.ready([dotnet])
  assert.equal(count(), 1, 'not at every turn')
  s.server.state.instead.clear()
  assert.equal((await s.packs.ready([dotnet], true)).here, 'all', 'at once when the user asks')
})

test('a pack that is not the one the list names is refused', async t => {
  const s = await setUp()
  t.after(s.close)
  s.server.state.packs.set('git', (await packFile('git')).replace('commit', 'c0mmit'))
  assert.equal((await s.packs.ready([dotnet])).here, 'some')
  assert.ok(!(await readdir(join(s.place, 'packs'))).some(f => f.startsWith('git-')))
})

test('without a connection the questions here go on; without any there is an error', async t => {
  const s = await setUp()
  t.after(s.close)
  await s.packs.ready([dotnet])
  const old = new Date(Date.now() - 3 * 86_400_000)
  await utimes(join(s.place, 'packs', 'index.json'), old, old)
  const gone = () => Promise.reject(new Error('no connection'))
  assert.equal((await new Packs(join(s.place, 'packs'), await rules(), gone, () => {}).ready([dotnet])).here, 'all')
  await assert.rejects(new Packs(await folder(), await rules(), gone, () => {}).ready([dotnet]))
})

test('a newer list is taken only when its packs can be had', async t => {
  const s = await setUp()
  t.after(s.close)
  await s.packs.ready([dotnet])
  const files = join(s.place, 'packs')
  const old = new Date(Date.now() - 3 * 86_400_000)
  const before = await readdir(files)
  const git = (await packFile('git')) + ' '
  const index = JSON.parse(await packFile('index'))
  index.packs.find((p: { id: string }) => p.id === 'git').sha256 = createHash('sha256').update(git).digest('hex')
  s.server.state.packs.set('index', JSON.stringify(index))
  s.server.state.instead.set('GET /packs/git.json', 503)
  await utimes(join(files, 'index.json'), old, old)
  assert.equal((await s.packs.ready([dotnet])).here, 'all', 'with the older ones')
  assert.deepEqual(await readdir(files), before)
  s.server.state.instead.clear()
  s.server.state.packs.set('git', git)
  assert.equal((await s.packs.ready([dotnet], true)).here, 'all')
  const after = await readdir(files)
  assert.equal(after.length, before.length, 'the older one is gone')
  assert.notDeepEqual(after, before)
})

test('names from the server never leave the folder', async () => {
  const index = JSON.parse(await packFile('index'))
  const bad = JSON.stringify(index).replaceAll('"git"', '"../git"')
  const asked: string[] = []
  const at = await folder()
  await writeFile(join(at, 'index.json'), bad)
  await assert.rejects(new Packs(at, await rules(), async name => (asked.push(name), bad), () => {}).ready([dotnet]))
  assert.ok(!asked.some(name => name.includes('..')))
})
