// What's kept between sessions, in one file of the extension's own folder.
// VS Code's `globalState` would do for one window; with two open, each writes
// back all it read at its start, and one's answers are lost. So every change
// here is made on what the file says now, one window at a time.
import { mkdir, open, readFile, rename, rm, stat, writeFile } from 'node:fs/promises'
import { join } from 'node:path'
import { setTimeout as wait } from 'node:timers/promises'

import type { Progress } from './rules.ts'
import type { Chosen } from './types.ts'

export type Waiting = { topic: string; question: string; choice: number; aboutCode: boolean; day: number }
export type Kept = {
  tracks: Chosen[]
  /** Null until chosen: then it's VS Code's own language. */
  english: boolean | null
  progress: Progress
  /** Its key is in VS Code's `SecretStorage`, not here. `isBroughtIn`: what was learned here before signing in is in the server's record. */
  account: { name: string; isBroughtIn: boolean } | null
  /** Answers the server hasn't had yet. */
  waiting: Waiting[]
  /** One more with each answer. */
  answers: number
  /** Until when no question comes by itself, in milliseconds since 1970. Only here, never sent. */
  pausedUntil: number
}

const FRESH: Kept = { tracks: [], english: null, progress: {}, account: null, waiting: [], answers: 0, pausedUntil: 0 }
/** A window that closed in the middle of a change leaves its lock behind. */
const STALE = 10_000
const PATIENCE = 15_000

const codeOf = (error: unknown) => (error as NodeJS.ErrnoException)?.code

export class Store {
  readonly file: string
  #lock: string
  #turn: Promise<unknown> = Promise.resolve()

  constructor(folder: string) {
    this.file = join(folder, 'state.json')
    this.#lock = join(folder, 'state.lock')
  }

  async read(): Promise<Kept> {
    const text = await readFile(this.file, 'utf8').catch(error => {
      if (codeOf(error) === 'ENOENT') return undefined
      throw error
    })
    if (text === undefined) return FRESH
    try {
      return { ...FRESH, ...(JSON.parse(text) as Partial<Kept>) }
    } catch {
      // Put aside, so what was learned can still be saved by hand.
      await rename(this.file, `${this.file}.broken-${Date.now()}`)
      return FRESH
    }
  }

  /** `make` gets what stands there now; no other window changes it meanwhile. */
  change(make: (now: Kept) => Kept): Promise<Kept> {
    const done = this.#turn.then(async () => {
      await this.#take()
      try {
        const next = make(await this.read())
        const fresh = `${this.file}.new`
        await writeFile(fresh, JSON.stringify(next))
        await replace(fresh, this.file)
        return next
      } finally {
        await rm(this.#lock, { force: true })
      }
    })
    this.#turn = done.catch(() => {})
    return done
  }

  async #take() {
    await mkdir(join(this.file, '..'), { recursive: true })
    for (const start = Date.now(); ; await wait(20)) {
      try {
        await (await open(this.#lock, 'wx')).close()
        return
      } catch (error) {
        // Windows says EPERM while another window is just deleting it.
        if (codeOf(error) !== 'EEXIST' && codeOf(error) !== 'EPERM') throw error
        if (Date.now() - start > PATIENCE) throw error
      }
      const age = await stat(this.#lock).then(s => Date.now() - s.mtimeMs, () => 0)
      if (age > STALE) await rm(this.#lock, { force: true })
    }
  }
}

/** Windows refuses for a moment while someone reads the old one. */
export async function replace(from: string, to: string) {
  for (let tries = 1; ; tries++) {
    try {
      return await rename(from, to)
    } catch (error) {
      if (tries === 20 || !['EPERM', 'EACCES', 'EBUSY'].includes(codeOf(error) ?? '')) throw error
      await wait(25)
    }
  }
}
