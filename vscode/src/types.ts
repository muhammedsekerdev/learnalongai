// What the parts of the extension tell each other. The shapes the rules answer
// with are the Claude plugin's: both read the same WebAssembly.
import type { Both, Card, Chosen, Panel, Profile } from '../../claude/types/index.d.ts'

export type { Both, Branch, Card, Chosen, Outcome, Panel, Profile, Rank, Road, Roads, Skills, Topic } from '../../claude/types/index.d.ts'

/** A file before and after a change. Only in memory, never kept or sent. */
export type Change = {
  /** Where it is on this computer. */
  file: string
  /** The same from the project's folder on. */
  path: string
  /** The project's folder. */
  root: string
  old: string
  text: string
}

export type Report = 'sending' | 'sent' | 'failed' | 'tooMany'

/** All that shows, as the extension tells the view. */
export type Shown = {
  panel: Panel
  /** `path` is the file's name alone. */
  card: Card | null
  /** New code waits that a question could be about. */
  hasCode: boolean
  /** A sign-in that waits for the browser. */
  signIn: { code: string } | null
  profile: Omit<Profile, 'face'> | null
  report: Report | null
  /** Said once under the top: nothing left to ask, for one. */
  note: Both | null
  /** Until when no question comes by itself, in milliseconds since 1970; 0 when they come. */
  pausedUntil: number
  isBusy: boolean
}

/** What the user did in the view. */
export type Done =
  | { do: 'ready' | 'speak' | 'more' | 'close' | 'openCode' | 'openDocs' | 'enlarge' | 'signIn' | 'openSignIn' | 'cancelSignIn' | 'signOut' | 'leave' | 'retry' | 'resume' }
  | { do: 'pause'; ms: number }
  | { do: 'pick'; card: string; choice: number }
  | { do: 'ask'; topic: string }
  | { do: 'add' | 'drop'; track: string }
  | { do: 'set'; track: string; to: Partial<Pick<Chosen, 'rank' | 'language'>> }
  | { do: 'report'; card: string; note: string }
