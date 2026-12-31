// The question packs: only those of the chosen roadmaps, kept in the plugin's
// data folder. The rules take a pack only when its checksum is the index's.
import type { EngineInterface } from 'claude-code'

import type { Chosen, Roads } from '../types'
import { change, get, today } from './kept'
import { rules } from './rules'

/** What's ready: the roadmaps there are, and how much of the chosen ones' questions. */
export type Ready = { roads: Roads; here: 'all' | 'some' | 'none' }

let roads: Roads | undefined
let folder: string | undefined
/** When the list was last asked for, and each pack last couldn't be had: not again at every turn. */
const triedAt = new Map<string, number>()
const AGAIN = 10 * 60_000

async function file($: EngineInterface, name: string) {
  folder ??= `${(await $.process.hookEnv()).CLAUDE_PLUGIN_DATA}/packs`
  return `${folder}/${name}.json`
}

async function read($: EngineInterface, name: string) {
  return $.fs.read(await file($, name)).catch(() => undefined)
}

/** The file once `take` accepts it; nothing when it can't be had, or was tried a moment ago. `version`: a pack's newer one is tried at once. */
async function download<T>($: EngineInterface, server: string, name: string, take: (text: string) => Promise<T>, version = '') {
  const now = await $.clock.now()
  if (now - (triedAt.get(name + version) ?? -AGAIN) < AGAIN) return undefined
  triedAt.set(name + version, now)
  try {
    const { ok, status, text } = await $.http.fetch(`${server}/packs/${name}.json`)
    if (!ok) throw new Error(`HTTP ${status}`)
    return { text, taken: await take(text) }
  } catch (error) {
    $.ui.log(`LearnAlongAI: ${name}.json couldn't be downloaded: ${error}`, { to: 'debug' })
    return undefined
  }
}

/** Brings in what these roadmaps need and isn't here: from the folder, else from the server. One that can't be had doesn't stop the others. */
async function complete($: EngineInterface, server: string, tracks: Chosen[]) {
  const brought: [id: string, text: string][] = []
  /** An older one is in the folder, which only the older list can read. */
  let isOlderBetter = false
  for (const { id, here, sha256 } of await rules($, 'needs', { tracks })) {
    if (here) continue
    const kept = await read($, id)
    const add = (text: string) => rules($, 'add', { id, text })
    if (kept !== undefined && (await add(kept).then(() => true, () => false))) continue
    const found = await download($, server, id, add, sha256)
    if (found) brought.push([id, found.text])
    else if (kept !== undefined) isOlderBetter = true
  }
  const keep = async () => {
    for (const [id, text] of brought) await $.fs.write(await file($, id), text)
  }
  return { isAll: (await rules($, 'needs', { tracks })).every(n => n.here), isOlderBetter, keep }
}

/** Whether any question of this roadmap is here. */
export async function hasAny($: EngineInterface, chosen: Chosen) {
  return (await rules($, 'needs', { tracks: [chosen] })).some(n => n.here)
}

/**
 * The roadmaps there are, with the packs of these ones as far as they can be
 * had. The list is downloaded once a day, and when a pack isn't the one it
 * tells of; without a connection, what's here goes on working. `isAsked`: the
 * user wants it now, so nothing is waited for.
 */
export async function ready($: EngineInterface, server: string, tracks: Chosen[], isAsked: boolean): Promise<Ready> {
  if (isAsked) triedAt.clear()
  const day = await today($)
  const kept = await read($, 'index')
  const openKept = async () => {
    if (kept === undefined) throw new Error('no list of packs')
    roads ??= await rules($, 'open', { index: kept })
    const { isAll, keep } = await complete($, server, tracks)
    await keep()
    return isAll
  }
  const isToday = kept !== undefined && (await get($, 'settings')).updated === day
  if (!isToday || !(await openKept())) {
    const index = await download($, server, 'index', text => rules($, 'open', { index: text }))
    const { isOlderBetter, keep } = index ? await complete($, server, tracks) : { isOlderBetter: true, keep: undefined }
    if (index && keep && (kept === undefined || !isOlderBetter)) {
      roads = index.taken
      await keep()
      await $.fs.write(await file($, 'index'), index.text)
      await change($, 'settings', now => ({ ...now, updated: day }))
    } else {
      // The list kept here, with the packs it knows, until the new ones can be had.
      if (index) roads = undefined
      await openKept()
    }
  }
  const needs = await rules($, 'needs', { tracks })
  return { roads: roads!, here: needs.every(n => n.here) ? 'all' : needs.some(n => n.here) ? 'some' : 'none' }
}
