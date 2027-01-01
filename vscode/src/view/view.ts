// What every part of the view gets, and the words they share.
import type { Both, Done } from '../types.ts'

export type Say = (tr: string, en: string) => string
export const of = (say: Say, both: Both) => say(both.tr, both.en)
export const inPoints = (say: Say, n: number) => say(`${n.toLocaleString('tr')} puan`, `${n.toLocaleString('en')} ${n === 1 ? 'point' : 'points'}`)
export const inDays = (n: number) => (n === 1 ? '1 day' : `${n} days`)

/** What's the view's own: kept by VS Code while the view is hidden. */
export type Here = {
  /** The roadmap whose tree shows; the first when it isn't one of them. */
  road: string | null
  /** The branch opened by hand, '' for none; null for the one the user has come to. */
  branch: string | null
  /** The card a report is being written about. */
  reporting: string | null
  words: string
  /** Where the times to pause for are open: 'panel', or the card's id. */
  choosing: string | null
  isLeaving: boolean
  scroll: number
}

export type View = {
  say: Say
  send: (done: Done) => void
  here: Here
  change: (to: Partial<Here>, isDrawn?: boolean) => void
  /** Pixels across. */
  width: number
  isLarge: boolean
}
