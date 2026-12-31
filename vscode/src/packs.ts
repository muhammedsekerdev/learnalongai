// The question packs: only those of the chosen roadmaps, kept in the
// extension's own folder. The rules take one only when its checksum is the one
// the list names.
import { mkdir, readdir, readFile, rm, stat, utimes, writeFile } from 'node:fs/promises'
import { join } from 'node:path'

import { replace } from './kept.ts'
import type { Rules } from './rules.ts'
import type { Chosen, Roads } from './types.ts'

export type Ready = { roads: Roads; here: 'all' | 'some' | 'none' }

const DAY = 24 * 60 * 60_000
/** What couldn't be had isn't asked for again before this. */
const AGAIN = 10 * 60_000

export class Packs {
  #folder: string
  #rules: Rules
  #download: (name: string) => Promise<string>
  #log: (line: string) => void
  #triedAt = new Map<string, number>()
  #opened: { text: string; roads: Roads } | undefined
  #turn: Promise<unknown> = Promise.resolve()

  constructor(folder: string, rules: Rules, download: (name: string) => Promise<string>, log: (line: string) => void) {
    this.#folder = folder
    this.#rules = rules
    this.#download = download
    this.#log = log
  }

  /**
   * The roadmaps there are, with the packs of these ones as far as they can be
   * had: one that can't doesn't stop the others. The list is downloaded once a
   * day, and when a pack isn't the one it tells of. `isAsked`: the user wants
   * it now, so nothing is waited for.
   */
  ready(tracks: Chosen[], isAsked = false): Promise<Ready> {
    const done = this.#turn.then(() => this.#ready(tracks, isAsked))
    this.#turn = done.catch(() => {})
    return done
  }

  hasAny(chosen: Chosen) {
    return this.#rules('needs', { tracks: [chosen] }).some(n => n.here)
  }

  async #ready(tracks: Chosen[], isAsked: boolean): Promise<Ready> {
    if (isAsked) this.#triedAt.clear()
    const kept = await this.#read('index')
    const isKept = kept !== undefined && this.#open(kept)
    const isFresh = isKept && Date.now() - (await stat(this.#at('index'))).mtimeMs < DAY
    if (!isFresh || !(await this.#fill(tracks))) {
      const text = await this.#get('index', '', text => this.#rules('open', { index: text }))
      if (text !== undefined && this.#open(text)) {
        const isAll = await this.#fill(tracks)
        // The list kept here goes on, with the packs it knows, until the new ones can be had.
        if (!isAll && isKept && text !== kept && (await this.#hasOlder(tracks))) this.#open(kept)
        else await this.#adopt(text, text === kept)
      }
      await this.#fill(tracks)
    }
    if (!this.#opened) throw new Error('no list of packs')
    const needs = this.#rules('needs', { tracks })
    return { roads: this.#opened.roads, here: needs.every(n => n.here) ? 'all' : needs.some(n => n.here) ? 'some' : 'none' }
  }

  #at(name: string) {
    // The names come from the server, and become names of files.
    if (!/^[\w-]+$/.test(name)) throw new Error('a strange name of a pack')
    return join(this.#folder, `${name}.json`)
  }

  #read(name: string) {
    return readFile(this.#at(name), 'utf8').catch(() => undefined)
  }

  async #write(name: string, text: string) {
    await mkdir(this.#folder, { recursive: true })
    const fresh = `${this.#at(name)}.${process.pid}.new`
    await writeFile(fresh, text)
    await replace(fresh, this.#at(name))
  }

  #open(text: string) {
    if (this.#opened?.text === text) return true
    try {
      this.#opened = { text, roads: this.#rules('open', { index: text }) }
      return true
    } catch (error) {
      this.#log(`The list of packs can't be read: ${error}`)
      return false
    }
  }

  /** The file once `check` takes it; nothing when it can't be had, or was tried a moment ago. */
  async #get(name: string, version: string, check: (text: string) => unknown) {
    const key = name + version
    if (Date.now() - (this.#triedAt.get(key) ?? -AGAIN) < AGAIN) return undefined
    this.#triedAt.set(key, Date.now())
    try {
      const text = await this.#download(name)
      check(text)
      return text
    } catch (error) {
      this.#log(`${name}.json couldn't be downloaded: ${error}`)
      return undefined
    }
  }

  /** Brings in what these roadmaps need and isn't here, from the folder or else from the server; whether that's all. */
  async #fill(tracks: Chosen[]) {
    await Promise.all(
      this.#rules('needs', { tracks }).filter(n => !n.here).map(async ({ id, sha256 }) => {
        const add = (text: string) => this.#rules('add', { id, text })
        const kept = await this.#read(`${id}-${sha256}`)
        try {
          if (kept !== undefined) return void add(kept)
        } catch {
          // Damaged on the disk: downloaded again.
        }
        const text = await this.#get(id, sha256, add)
        if (text !== undefined) await this.#write(`${id}-${sha256}`, text)
      }),
    )
    return this.#rules('needs', { tracks }).every(n => n.here)
  }

  async #files() {
    return readdir(this.#folder).catch(() => [])
  }

  /** Whether a pack that's missing is here in the version of the older list. */
  async #hasOlder(tracks: Chosen[]) {
    const files = await this.#files()
    return this.#rules('needs', { tracks }).some(({ id, sha256, here }) => !here && files.some(f => f.startsWith(`${id}-`) && !f.includes(sha256) && f.endsWith('.json')))
  }

  /** From now on this is the list; packs of older ones go. */
  async #adopt(text: string, isSame: boolean) {
    if (isSame) return utimes(this.#at('index'), new Date(), new Date())
    await this.#write('index', text)
    const named = (JSON.parse(text) as { packs: { id: string; sha256: string }[] }).packs.map(p => `${p.id}-${p.sha256}.json`)
    for (const file of await this.#files()) if (file.endsWith('.json') && file !== 'index.json' && !named.includes(file)) await rm(join(this.#folder, file), { force: true })
  }
}
