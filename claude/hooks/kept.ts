// What LearnAlongAI keeps between sessions, in the plugin's own store. Several
// sessions share it, so every change is made on what stands there now.
import type { EngineInterface } from 'claude-code'

import type { Chosen } from '../types'
import type { Progress } from './rules'

export type Settings = { tracks: Chosen[]; english: boolean; updated: number }
/** `key` is sealed for this user of this computer; see secret.ts. */
export type Account = {
  name: string
  key: string
  /** What was learned here before signing in is in the server's record. */
  isBroughtIn: boolean
}
export type Waiting = { topic: string; question: string; choice: number; aboutCode: boolean; day: number }

type Kept = {
  settings: Settings
  progress: Progress
  account: Account | null
  waiting: Waiting[]
  /** Until when no question comes by itself, in milliseconds since 1970. */
  pausedUntil: number
  /** Whether green topics are asked again for the badges. */
  isRepeating: boolean
}

const fresh: Kept = {
  settings: { tracks: [], english: false, updated: 0 },
  progress: {},
  account: null,
  waiting: [],
  pausedUntil: 0,
  isRepeating: false,
}

export async function get<K extends keyof Kept>($: EngineInterface, key: K) {
  return ((await $.store.get(key)) ?? fresh[key]) as Kept[K]
}

export async function versionOf($: EngineInterface, key: keyof Kept) {
  return (await $.store.get(key, { isVersioned: true })).version
}

export async function setAt<K extends keyof Kept>($: EngineInterface, key: K, value: Kept[K], version: number) {
  return (await $.store.set(key, value, { ifVersion: version })).isSet
}

export async function change<K extends keyof Kept>($: EngineInterface, key: K, make: (now: Kept[K]) => Kept[K] | Promise<Kept[K]>): Promise<Kept[K]> {
  for (;;) {
    const { value, version } = await $.store.get(key, { isVersioned: true })
    const next = await make((value ?? fresh[key]) as Kept[K])
    if (await setAt($, key, next, version)) return next
  }
}

/** Whole days since 1970, UTC. */
export async function today($: EngineInterface) {
  return Math.floor((await $.clock.now()) / 86_400_000)
}
