// The LearnAlongAI server: signing in with GitHub, and one record of what's
// known for every editor. Before signing in, nothing goes there but the
// download of packs and the reports a user writes.
import type { Kept, Store, Waiting } from './kept.ts'
import type { Progress } from './rules.ts'
import type { Profile, Report } from './types.ts'

/** Where the key is kept: VS Code's `SecretStorage`. */
export type Secrets = { get(): PromiseLike<string | undefined>; set(key: string): PromiseLike<void>; forget(): PromiseLike<void> }
export type Started = { id: string; secret: string; code: string }

export class SignedOut extends Error {}

const PATIENCE = 20_000

/** The key goes there, so only a secure address or the user's own computer. */
export const addressOf = (setting: unknown) => {
  const address = String(setting ?? '').trim().replace(/\/+$/, '')
  if (!/^https:\/\/[^/\s?#@]+$/.test(address) && !/^http:\/\/127\.0\.0\.1(:\d+)?$/.test(address)) throw new Error('the server address must begin with https://')
  return address
}

type Known = { topics: { id: string; step: number; level: number; last: number; up: number | null; questions: { id: string; known: boolean; day: number }[] | null }[] }

const toServer = (progress: Progress): Known => ({
  topics: Object.entries(progress.topics ?? {}).map(([id, { questions, ...rest }]) => ({ id, ...rest, questions: Object.entries(questions).map(([id, asked]) => ({ id, ...asked })) })),
})
const fromServer = ({ topics }: Known): Progress => ({
  topics: Object.fromEntries(
    topics.map(({ id, step, level, last, up, questions }) => [id, { step, level, last, up, questions: Object.fromEntries((questions ?? []).map(({ id, known, day }) => [id, { known, day }])) }]),
  ),
})

const unexpected = (what: string, { status }: Response) => new Error(`${what}: HTTP ${status}`)
const same = (a: Waiting, b: Waiting) => a.question === b.question && a.day === b.day && a.choice === b.choice && a.aboutCode === b.aboutCode
/** All but the first that's the same as this one. */
const without = (all: Waiting[], one: Waiting) => {
  const at = all.findIndex(a => same(a, one))
  return at < 0 ? all : all.toSpliced(at, 1)
}

export class Server {
  #address: () => string
  #store: Store
  #secrets: Secrets
  #syncing: Promise<void> | undefined

  constructor(address: () => string, store: Store, secrets: Secrets) {
    this.#address = address
    this.#store = store
    this.#secrets = secrets
  }

  #send(method: string, path: string, body?: unknown, key?: string) {
    return fetch(this.#address() + path, {
      method,
      // With the key on it, a redirect elsewhere isn't followed.
      redirect: 'manual',
      signal: AbortSignal.timeout(PATIENCE),
      headers: {
        Accept: 'application/json',
        ...(body === undefined ? {} : { 'Content-Type': 'application/json' }),
        ...(key === undefined ? {} : { Authorization: `Bearer ${key}` }),
      },
      ...(body === undefined ? {} : { body: JSON.stringify(body) }),
    })
  }

  async pack(name: string) {
    const reply = await fetch(`${this.#address()}/packs/${name}.json`, { signal: AbortSignal.timeout(PATIENCE) })
    if (!reply.ok) throw unexpected(name, reply)
    return reply.text()
  }

  /** With the name of who's signed in, as the privacy page says. */
  async report(question: string, note: string, language: 'tr' | 'en'): Promise<Report> {
    const reply = await this.#send('POST', '/reports', { question, note, language }, await this.#secrets.get())
    return reply.status === 204 ? 'sent' : reply.status === 429 ? 'tooMany' : 'failed'
  }

  // ---- Signing in ----

  async start(): Promise<Started> {
    const reply = await this.#send('POST', '/sign-in')
    if (reply.status !== 200) throw unexpected('sign-in', reply)
    const { id, secret, code } = (await reply.json()) as Started
    // It becomes part of an address the browser opens.
    if (!/^[\w-]+$/.test(id)) throw new Error('sign-in: a strange id')
    return { id, secret, code }
  }

  pageOf({ id }: Started) {
    return `${this.#address()}/sign-in/${id}`
  }

  /** Whether the browser is done: the name when it is. */
  async check({ id, secret }: Started): Promise<'waiting' | 'over' | { name: string }> {
    // Without a connection just now, the next time asks again.
    const reply = await this.#send('POST', `/sign-in/${id}/session`, { secret }).catch(() => undefined)
    if (!reply || reply.status === 202 || reply.status === 429 || reply.status >= 500) return 'waiting'
    if (reply.status !== 200) return 'over'
    const { key, name } = (await reply.json()) as { key: string; name: string }
    await this.#secrets.set(key)
    await this.#store.change(now => ({ ...now, account: { name, isBroughtIn: false }, waiting: [] }))
    return { name }
  }

  async #forget() {
    await this.#secrets.forget()
    await this.#store.change(now => ({ ...now, account: null, waiting: [] }))
  }

  /** Signed out here even when the server can't be told. What's known stays. */
  async signOut() {
    const key = await this.#secrets.get()
    if (key) await this.#send('DELETE', '/session', undefined, key).catch(() => undefined)
    await this.#forget()
  }

  async leave() {
    await this.#syncing?.catch(() => {})
    const reply = await this.#mine('DELETE', '/me')
    if (reply.status !== 204) throw unexpected('leave', reply)
    await this.#forget()
  }

  // ---- One record for every editor ----

  /** One at a time. */
  sync(): Promise<void> {
    return (this.#syncing ??= this.#sync().finally(() => (this.#syncing = undefined)))
  }

  async #mine(method: string, path: string, body?: unknown) {
    const key = await this.#secrets.get()
    for (let tries = 1; ; tries++) {
      const reply = key ? await this.#send(method, path, body, key) : undefined
      if (!reply || reply.status === 401) {
        await this.#forget()
        throw new SignedOut('the session has ended')
      }
      // Another editor wrote at that moment.
      if (reply.status !== 409 || tries === 3) return reply
    }
  }

  /**
   * Sends what waits, then takes the server's record in place of this
   * computer's: an answer given in another editor shows here, and the other
   * way round. After signing in, what was learned here goes first; the server
   * keeps, of each topic, the one that's further.
   */
  async #sync(): Promise<void> {
    let now: Kept = await this.#store.read()
    if (!now.account) return

    if (!now.account.isBroughtIn) {
      const { progress, waiting: inIt } = now
      const reply = await this.#mine('POST', '/me/progress', toServer(progress))
      if (reply.status !== 204) throw unexpected('progress', reply)
      now = await this.#store.change(now => ({ ...now, account: now.account && { ...now.account, isBroughtIn: true }, waiting: inIt.reduce(without, now.waiting) }))
    }

    for (;;) {
      for (let sent = now.waiting[0]; sent; sent = now.waiting[0]) {
        const reply = await this.#mine('POST', '/answers', sent)
        // A question the server doesn't have (any more) can't count.
        if (![200, 400, 404].includes(reply.status)) throw unexpected('answers', reply)
        const gone = sent
        now = await this.#store.change(now => ({ ...now, waiting: without(now.waiting, gone) }))
      }
      const { answers } = now
      const reply = await this.#mine('GET', '/me/progress')
      if (reply.status !== 200) throw unexpected('progress', reply)
      const progress = fromServer((await reply.json()) as Known)
      // An answer given meanwhile isn't in it: once more.
      let isTaken = false
      now = await this.#store.change(now => {
        isTaken = now.answers === answers && now.waiting.length === 0
        return isTaken && now.account ? { ...now, progress } : now
      })
      if (isTaken || !now.account) return
    }
  }

  /** Who's signed in, with the points and the place over all roadmaps. */
  async whoAmI(): Promise<Omit<Profile, 'face'> | null> {
    if (!(await this.#store.read()).account) return null
    const reply = await this.#mine('GET', '/me')
    if (reply.status !== 200) throw unexpected('me', reply)
    const { gitHubId, name, score, place } = (await reply.json()) as Omit<Profile, 'face'>
    return { gitHubId, name, score, place }
  }
}
