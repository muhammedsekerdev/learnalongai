// A stand-in for the LearnAlongAI server, on this computer: the real packs,
// and as much of the rest as the extension asks. It notes all it's sent.
import { rmSync } from 'node:fs'
import { mkdtemp, readFile } from 'node:fs/promises'
import { createServer } from 'node:http'
import type { AddressInfo } from 'node:net'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

import { App, type Host } from '../src/app.ts'
import { Store } from '../src/kept.ts'
import { Packs } from '../src/packs.ts'
import { loadRules } from '../src/rules.ts'
import { Server } from '../src/server.ts'
import type { Shown } from '../src/types.ts'

const repo = join(import.meta.dirname, '..', '..')
export const rules = async () => loadRules(new Uint8Array(await readFile(join(repo, 'claude/hooks/learnalongai.wasm'))))
export const packFile = (name: string) => readFile(join(repo, 'packs', `${name}.json`), 'utf8')
export const folder = async () => {
  const made = await mkdtemp(join(tmpdir(), 'learnalongai-'))
  process.on('exit', () => rmSync(made, { recursive: true, force: true, maxRetries: 3 }))
  return made
}
process.setMaxListeners(50)

export type Sent = { method: string; path: string; body: string; key: string | undefined }

export async function standIn() {
  const sent: Sent[] = []
  const state = {
    /** Answers with this instead, by `METHOD /path`. */
    instead: new Map<string, number>(),
    packs: new Map<string, string>(),
    topics: [] as unknown[],
    isConfirmed: false,
    key: 'a-key-only-for-tests',
  }
  const http = createServer(async (request, reply) => {
    let body = ''
    for await (const part of request) body += part
    const [method, path] = [request.method!, request.url!]
    const key = request.headers.authorization?.replace('Bearer ', '')
    sent.push({ method, path, body, key })
    const say = (status: number, value?: unknown) => reply.writeHead(status, { 'Content-Type': 'application/json' }).end(value === undefined ? undefined : typeof value === 'string' ? value : JSON.stringify(value))
    const instead = state.instead.get(`${method} ${path}`)
    if (instead !== undefined) return say(instead)
    const pack = /^\/packs\/([\w-]+)\.json$/.exec(path)?.[1]
    if (pack) return packText(pack).then(text => say(200, text), () => say(404))
    if (path === '/sign-in') return say(200, { id: 'one', secret: 'two', code: 'AB-12', url: 'https://elsewhere.example/' })
    if (path === '/sign-in/one/session') return state.isConfirmed ? say(200, { key: state.key, name: 'tester' }) : say(202)
    if (path === '/sign-in/one') return reply.writeHead(200, { 'Content-Type': 'text/plain; charset=utf-8' }).end('LearnAlongAI: only a try. You can close this tab.')
    if (path === '/reports') return say(204)
    if (key !== state.key) return say(401)
    if (path === '/answers') return say(200, {})
    if (path === '/me/progress' && method === 'POST') {
      state.topics = JSON.parse(body).topics
      return say(204)
    }
    if (path === '/me/progress') return say(200, { topics: state.topics })
    if (path === '/me' && method === 'DELETE') {
      state.key = ''
      state.topics = []
      return say(204)
    }
    if (path === '/me') return say(200, { gitHubId: 1, name: 'tester', score: 7, place: 3 })
    if (path === '/session') return say(204)
    say(404)
  })
  const packText = async (name: string) => state.packs.get(name) ?? packFile(name)
  await new Promise<void>(done => http.listen(0, '127.0.0.1', done))
  const address = `http://127.0.0.1:${(http.address() as AddressInfo).port}`
  return { address, sent, state, close: () => (http.closeAllConnections(), http.close()) }
}

/** The whole extension but for VS Code. */
export async function setUp(host: Partial<Host> = {}, at?: string) {
  const server = await standIn()
  const place = at ?? (await folder())
  const store = new Store(place)
  let key: string | undefined
  const secrets = { get: async () => key, set: async (next: string) => void (key = next), forget: async () => void (key = undefined) }
  const remote = new Server(() => server.address, store, secrets)
  const engine = await rules()
  const packs = new Packs(join(place, 'packs'), engine, name => remote.pack(name), () => {})
  const opened: string[] = []
  const told: string[] = []
  const now: { shown?: Shown } = {}
  const app = new App(engine, store, packs, remote, {
    isEnglish: true, isSeen: () => false, gap: () => 60_000, openUrl: url => opened.push(url), openCode: () => {}, enlarge: () => {}, tell: words => told.push(words), log: () => {},
    show: shown => (now.shown = shown), ...host,
  })
  return { app, engine, opened, packs, place, remote, secrets, server, store, told, shown: () => now.shown!, close: () => (app.dispose(), server.close()) }
}
export const LINQ = 'using System.Linq;\nvar big = numbers.Where(n => n > 10).Select(n => n * 2).ToList();\n'
export const dotnet = { track: 'dotnet', language: null, rank: 'junior' }
