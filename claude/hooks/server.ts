// The LearnAlongAI server: signing in with GitHub, and one record of what's known for
// every editor. Nothing goes there before signing in but the download of packs.
import type { EngineInterface, HttpResponse } from 'claude-code'

import { type Account, change, get, setAt, type Waiting, versionOf } from './kept'
import type { Badge, Counts, Profile } from '../types'
import type { Progress } from './rules'
import { open, seal } from './secret'

/** Answers kept for the server while there's no connection, or nobody signed in. */
const MOST_WAITING = 500

export class SignedOut extends Error {}

/** The key goes there, so only a secure address or the user's own computer. */
export const addressOf = (setting: unknown) => {
  const address = String(setting ?? '').trim().replace(/\/+$/, '')
  if (!/^https:\/\/[^/\s]+$/.test(address) && !/^http:\/\/127\.0\.0\.1(:\d+)?$/.test(address)) {
    throw new Error('the server address must begin with https://')
  }
  return address
}

function send($: EngineInterface, server: string, method: string, path: string, body?: unknown, key?: string) {
  return $.http.fetch(server + path, {
      method,
      // With the key on it, a redirect elsewhere isn't followed.
      redirect: 'manual',
      headers: {
        Accept: 'application/json',
        ...(body === undefined ? {} : { 'Content-Type': 'application/json' }),
        ...(key === undefined ? {} : { Authorization: `Bearer ${key}` }),
      },
      ...(body === undefined ? {} : { body: JSON.stringify(body) }),
    })
}

const unexpected = (what: string, { status }: HttpResponse) => new Error(`${what}: HTTP ${status}`)

// ---- Signing in ----

export type Started = { id: string; secret: string; code: string; url: string }

export async function startSignIn($: EngineInterface, server: string): Promise<Started> {
  const reply = await send($, server, 'POST', '/sign-in')
  if (reply.status !== 200) throw unexpected('sign-in', reply)
  const { id, secret, code } = JSON.parse(reply.text) as Started
  // It becomes part of an address a program is run with.
  if (!/^[\w-]+$/.test(id)) throw new Error('sign-in: a strange id')
  return { id, secret, code, url: `${server}/sign-in/${id}` }
}

/** Opens the page in the user's own browser; false when that can't be done here. */
export async function openBrowser($: EngineInterface, url: string) {
  for (const program of ['explorer.exe', 'open', 'xdg-open']) {
    // What it answers says nothing (explorer's is 1 when all is well).
    if (await $.process.run([program, url]).then(() => true, () => false)) return true
  }
  return false
}

/** Whether the browser is done: the name when it is. */
export async function checkSignIn($: EngineInterface, server: string, { id, secret }: Pick<Started, 'id' | 'secret'>): Promise<'waiting' | 'over' | { name: string }> {
  // Without a connection just now, the next time asks again.
  const reply = await send($, server, 'POST', `/sign-in/${id}/session`, { secret }).catch(() => undefined)
  if (!reply || reply.status === 202 || reply.status === 429 || reply.status >= 500) return 'waiting'
  if (reply.status !== 200) return 'over'
  const { key, name } = JSON.parse(reply.text) as { key: string; name: string }
  await $.store.set('account', { name, key: await seal($, key), isBroughtIn: false } satisfies Account)
  return { name }
}

let opened: { sealed: string; key: string } | undefined

async function keyOf($: EngineInterface, { key: sealed }: Account) {
  if (opened?.sealed !== sealed) opened = { sealed, key: await open($, sealed) }
  return opened.key
}

/** Forgets who's signed in, on this computer. What's known stays. */
async function forget($: EngineInterface) {
  opened = undefined
  await $.store.set('account', null)
}

export async function signOut($: EngineInterface, server: string) {
  const account = await get($, 'account')
  // Signed out here even when the server can't be told.
  if (account) await keyOf($, account).then(key => send($, server, 'DELETE', '/session', undefined, key)).catch(() => undefined)
  await forget($)
}

export async function leave($: EngineInterface, server: string) {
  const reply = await ask($, server, 'DELETE', '/me')
  if (reply?.status === 401) {
    await forget($)
    throw new SignedOut('the session has ended')
  }
  if (reply?.status !== 204) throw new Error(`leave: HTTP ${reply?.status}`)
  await forget($)
}
// ---- One record for every editor ----

export function note($: EngineInterface, answer: Waiting) {
  return change($, 'waiting', now => [...now, answer].slice(-MOST_WAITING))
}

const same = (a: Waiting) => (b: Waiting) => a.question === b.question && a.day === b.day && a.choice === b.choice

type Known = { topics: { id: string; step: number; level: number; last: number; up: number | null; questions: { id: string; known: boolean; day: number }[] | null }[] }

const toServer = (progress: Progress): Known => ({
  topics: Object.entries(progress.topics ?? {}).map(([id, { step, level, last, up, questions }]) => ({
    id, step, level, last, up, questions: Object.entries(questions).map(([id, { known, day }]) => ({ id, known, day })),
  })),
})

const fromServer = ({ topics }: Known): Progress => ({
  topics: Object.fromEntries(
    topics.map(({ id, step, level, last, up, questions }) => [
      id, { step, level, last, up, questions: Object.fromEntries((questions ?? []).map(({ id, known, day }) => [id, { known, day }])) },
    ]),
  ),
})

/**
 * Sends what waits, then takes the server's record in place of this
 * computer's: an answer given in another editor shows here, and the other way round.
 * After signing in, what was learned here goes first; the server keeps, of
 * each topic, the one that's further.
 */
export async function sync($: EngineInterface, server: string): Promise<void> {
  const account = await get($, 'account')
  if (!account) return
  const key = await keyOf($, account)
  const mine = async (method: string, path: string, body?: unknown) => {
    for (let tries = 1; ; tries++) {
      const reply = await send($, server, method, path, body, key)
      if (reply.status === 401) {
        await forget($)
        throw new SignedOut('the session has ended')
      }
      // Another editor wrote at that moment.
      if (reply.status !== 409 || tries === 3) return reply
    }
  }

  if (!account.isBroughtIn) {
    const progress = await get($, 'progress')
    const reply = await mine('POST', '/me/progress', toServer(progress))
    // Not taken: what's here stays as it is, and the next time tries again.
    if (reply.status !== 204) throw unexpected('progress', reply)
    // The answers that wait are in it, but for one given meanwhile.
    await change($, 'waiting', now => now.filter(a => (progress.topics?.[a.topic]?.questions[a.question]?.day ?? -1) < a.day))
    await change($, 'account', now => now && { ...now, isBroughtIn: true })
  }

  for (let next = (await get($, 'waiting'))[0]; next; next = (await get($, 'waiting'))[0]) {
    const sent = next
    const reply = await mine('POST', '/answers', sent)
    // A question the server doesn't have (any more) can't count.
    if (![200, 400, 404].includes(reply.status)) throw unexpected('answers', reply)
    await change($, 'waiting', now => now.filter(a => !same(sent)(a)))
  }

  // An answer given meanwhile isn't in the server's record yet: it's noted as
  // waiting before it's counted here, so one of the two checks sees it.
  const version = await versionOf($, 'progress')
  if ((await get($, 'waiting')).length > 0) return sync($, server)
  const reply = await mine('GET', '/me/progress')
  if (reply.status !== 200) throw unexpected('progress', reply)
  if ((await get($, 'waiting')).length > 0) return sync($, server)
  if (!(await setAt($, 'progress', fromServer(JSON.parse(reply.text)), version))) return sync($, server)
}

/** One request for who's signed in; undefined when nobody is. */
async function ask($: EngineInterface, server: string, method: string, path: string) {
  const account = await get($, 'account')
  return account ? send($, server, method, path, undefined, await keyOf($, account)) : undefined
}

/** null when the server has none: an older one doesn't know of them. */
export async function badgesOf($: EngineInterface, server: string): Promise<{ badges: Badge[]; counts: Counts } | null> {
  const reply = await ask($, server, 'GET', '/me/badges')
  if (!reply || reply.status === 404) return null
  if (reply.status !== 200) throw unexpected('badges', reply)
  const { badges, topics } = JSON.parse(reply.text) as { badges: Badge[]; topics: { id: string; step: number; next: number | null }[] }
  return { badges, counts: Object.fromEntries(topics.map(({ id, step, next }) => [id, { step, next }])) }
}

const pathOf = ({ track, language, rank }: Badge) =>
  `/me/badges/${encodeURIComponent(track)}/${encodeURIComponent(rank)}${language === null ? '' : `?language=${encodeURIComponent(language)}`}`

/** Shows it to everyone. Only for a user who was told what that shows, and said yes. */
export async function showBadge($: EngineInterface, server: string, badge: Badge): Promise<Badge> {
  const reply = await ask($, server, 'PUT', pathOf(badge))
  if (reply?.status !== 200) throw new Error(`badge: HTTP ${reply?.status}`)
  return JSON.parse(reply.text) as Badge
}

export async function hideBadge($: EngineInterface, server: string, badge: Badge) {
  const reply = await ask($, server, 'DELETE', pathOf(badge))
  // 404: it's gone already.
  if (reply?.status !== 204 && reply?.status !== 404) throw new Error(`badge: HTTP ${reply?.status}`)
}

/** Who's signed in: the name, and the points and the place over all roadmaps. */
export async function whoAmI($: EngineInterface, server: string): Promise<Omit<Profile, 'face'> | null> {
  const reply = await ask($, server, 'GET', '/me')
  if (!reply) return null
  if (reply.status !== 200) throw unexpected('me', reply)
  const { gitHubId, name, score, place } = JSON.parse(reply.text) as Omit<Profile, 'face'>
  return { gitHubId, name, score, place }
}
