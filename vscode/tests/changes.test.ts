import assert from 'node:assert/strict'
import { test } from 'node:test'
import { setTimeout as wait } from 'node:timers/promises'

import { BULK, Changes, type Look, REWRITTEN } from '../src/changes.ts'
import type { Change } from '../src/types.ts'
import { rules } from './standin.ts'

const engine = await rules()

/** `head`: the last commit, or null where there's no Git. */
function project(head: Record<string, string> | null, ignored: string[] = [], root = 'C:\\shop') {
  const disk: Record<string, string> = { ...head }
  const read: string[] = []
  const found: Change[][] = []
  const git = { isBusy: false, head }
  const look: Look = {
    pathOf: file => file.replace('C:\\shop\\', '').replaceAll('\\', '/'),
    rootOf: () => root,
    isPrivate: (path, root) => engine('private', { paths: [path], root })[0]!,
    read: async file => (read.push(file), disk[file] ?? null),
    committed: async file => (git.head === null ? undefined : (git.head[file] ?? null)),
    ignored: async files => new Set(files.filter(f => ignored.includes(f))),
    isGitBusy: async () => git.isBusy,
  }
  const changes = new Changes(look, now => found.push(now), error => assert.fail(String(error)), () => {}, 20)
  const write = (file: string, text: string, isNew = !(file in disk)) => {
    disk[file] = text
    changes.touched(file, isNew)
  }
  return { changes, disk, found, git, read, write, settle: () => wait(120) }
}

test('only what is new in a file is found, against the last commit and then against the last look', async () => {
  const p = project({ 'a.cs': 'one\ntwo\n' })
  p.write('a.cs', 'one\r\ntwo\r\nthree\r\n')
  await p.settle()
  assert.deepEqual(p.found, [[{ file: 'a.cs', path: 'a.cs', root: 'C:\\shop', old: 'one\ntwo\n', text: 'one\ntwo\nthree\n' }]])
  p.write('a.cs', 'one\ntwo\nthree\nfour\n')
  await p.settle()
  assert.equal(p.found[1]![0]!.old, 'one\ntwo\nthree\n')
  p.write('a.cs', 'one\ntwo\nthree\nfour\n')
  await p.settle()
  assert.equal(p.found.length, 2, 'saved again without a change')
})

test('writes close together are one change, the last file first', async () => {
  const p = project({})
  p.write('a.cs', 'a')
  p.write('b.cs', 'b')
  p.write('a.cs', 'aa')
  await p.settle()
  assert.deepEqual(p.found.map(c => c.map(f => [f.path, f.old, f.text])), [[['a.cs', '', 'aa'], ['b.cs', '', 'b']]])
})

test('another branch, a pull or an undo brings nothing', async () => {
  const p = project({ 'a.cs': 'main\n' })
  p.write('a.cs', 'main\nmine\n')
  await p.settle()
  assert.equal(p.found.length, 1)
  p.git.isBusy = true
  p.write('a.cs', 'other\n')
  await p.settle()
  p.git.head = { 'a.cs': 'other\n' }
  p.git.isBusy = false
  await p.settle()
  assert.equal(p.found.length, 1)
  p.write('a.cs', 'other\nnew\n')
  await p.settle()
  assert.equal(p.found[1]![0]!.old, 'other\n', 'and goes on from there')
})

test('many files at once are a program at work', async () => {
  const p = project({})
  for (let n = 0; n <= BULK; n++) p.write(`${n}.cs`, 'x')
  await p.settle()
  assert.deepEqual([p.found, p.read], [[], []])
})

test('a file written over from end to end is a program at work', async () => {
  const lines = (word: string, count: number) => Array.from({ length: count }, (_, n) => `${word}${n}`).join('\n')
  const p = project({ 'a.cs': lines('a', REWRITTEN + 1), 'b.cs': lines('b', REWRITTEN) })
  p.write('a.cs', lines('x', REWRITTEN + 1))
  p.write('b.cs', lines('x', REWRITTEN))
  p.write('new.cs', lines('x', 4 * REWRITTEN))
  await p.settle()
  assert.deepEqual(p.found.map(c => c.map(f => f.path)), [['new.cs', 'b.cs']])
})

test('installed, built, locked and ignored files bring nothing', async () => {
  const p = project({}, ['secret-plans.cs'])
  for (const file of ['node_modules/a/index.js', 'src/node_modules/b.js', '.git/HEAD', 'vendor/x.php', 'obj/a.cs', 'package-lock.json', 'composer.lock', 'secret-plans.cs']) p.write(file, 'x')
  await p.settle()
  assert.deepEqual([p.found, p.read], [[], []])
})

test('private files are never even read', async () => {
  const p = project({})
  for (const file of ['.env', '.env.local', 'certs/server.pem', 'id_rsa', 'secrets.json', '.aws/credentials', 'C:\\shop\\prod.env', 'k8s/secrets/db.yaml']) p.write(file, 'PASSWORD=hunter2')
  p.write('src/SecretService.cs', 'class A {}')
  await p.settle()
  assert.deepEqual(p.read, ['src/SecretService.cs'])
  assert.deepEqual(p.found.map(c => c.map(f => f.path)), [['src/SecretService.cs']])
})

test('a folder of keys opened as the project is never read', async () => {
  const p = project({}, [], 'C:\\Users\\a\\.ssh')
  p.write('config', 'Host a')
  p.write('notes.cs', 'class A {}')
  await p.settle()
  assert.deepEqual([p.read, p.found.length], [[], 0])
})

test('without Git, a file that was here before is known from its second change on', async () => {
  const p = project(null)
  p.write('old.cs', 'long ago\n', false)
  p.write('bin/x.cs', 'built', true)
  await p.settle()
  assert.equal(p.found.length, 0)
  p.write('old.cs', 'long ago\nnow\n', false)
  p.write('new.cs', 'new\n', true)
  await p.settle()
  assert.deepEqual(p.found[0]!.map(f => [f.path, f.old]), [['new.cs', ''], ['old.cs', 'long ago\n']])
})
