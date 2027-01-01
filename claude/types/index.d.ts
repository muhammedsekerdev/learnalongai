export type Both = { tr: string; en: string }

/** A roadmap being studied, as every editor keeps it. */
export type Chosen = { track: string; language: string | null; rank: string }

/** A rank's badge, as the server has it: earned, or on the way. */
export type Badge = {
  track: string
  language: string | null
  rank: string
  earnedOn: unknown
  percent: number
  /** Whether everyone can see it; only then there's a Markdown line for it. */
  public: boolean
  markdown: Both | null
}

/** By topic: the step it's on for badges, and the first day a right answer counts again. */
export type Counts = Record<string, { step: number; next: number | null }>

/** What the rules did with an answer. */
export type Outcome = {
  right: boolean
  from: number
  to: number
  /** Points won, or lost when below zero. */
  gained: number
  /** Until the next repeat; none before the first right answer and once green. */
  inDays: number | null
  green: boolean
  repeats: number
}

export type Card = {
  id: string
  topic: string
  title: Both
  docs: string | null
  question: string
  text: Both
  /** The version it's true from ("C# 14"). */
  since: string | null
  /** The question's own code. */
  sample: string | null
  options: Both[]
  answer: number
  explain: Both
  why: 'Code' | 'Due' | 'Basics' | 'Badge'
  step: number
  /** The changed lines it's about, each beginning with ` `, `+` or `-`. */
  code: { line: number; lines: string[] } | null
  path: string | null
  /** The options as shown, by their place in the pack. */
  order: number[]
  picked: number | null
  outcome: Outcome | null
}

export type Topic = { id: string; title: Both; step: number; inDays: number | null }
export type Branch = {
  id: string
  title: Both
  pack: string
  packTitle: Both
  /** How many branches stand above it, each building on the one before. */
  level: number
  /** The branches it builds on. */
  needs: string[]
  green: number
  isBegun: boolean
  topics: Topic[]
}
/** A rank's own topics: the ones the rank before doesn't ask for. */
export type Rank = {
  id: string
  title: Both
  green: number
  topics: number
  /** Right answers, of all it takes. */
  done: number
  total: number
  points: number
  most: number
  isGoal: boolean
  isHere: boolean
}
export type Road = { track: string; language: string | null; rank: string; green: number; topics: number; ranks: Rank[]; branches: Branch[] }
export type Skills = {
  score: number
  due: number
  repeats: number
  roadmaps: Road[]
}
export type Roads = {
  tracks: { id: string; title: Both; language: Both; languages: string[] }[]
  ranks: { id: string; title: Both }[]
}

/** Who's signed in, as the server ranks them over all roadmaps. */
export type Profile = {
  gitHubId: number
  name: string
  score: number
  place: number
  /** Base64 of a PNG. */
  face: string | null
}

export type Panel = {
  english: boolean
  tracks: Chosen[]
  roads: Roads | null
  skills: Skills | null
  /** The GitHub name signed in with. */
  name: string | null
  /** Answers the server hasn't had yet. */
  waiting: number
  /** What went wrong last, until it goes right. */
  trouble: Both | null
}

declare module 'claude-code' {
  interface PluginState {
    learnalongai: {
      card: Shaped<Card | null>
      panel: Shaped<Panel>
      /** A sign-in that waits for the browser. */
      signIn: { code: string; url: string } | null
      /** What it's asked about with; only in memory. */
      started: { server: string; id: string; secret: string } | null
      profile: Profile | null
      /** null: nobody is signed in, or the server has no badges. */
      badges: Badge[] | null
      /** What the server counts for them; null as above. */
      counts: Counts | null
      /** Whether green topics are asked again for the badges. */
      isRepeating: boolean
      /** The badge about to be shown to everyone, once the user says yes. */
      sharing: string | null
      isLeaving: boolean
      /** Until when no question comes by itself, in milliseconds since 1970. */
      pausedUntil: number
      /** Where the times to pause for are open. */
      choosing: 'card' | 'panel' | null
      /** The pressed button of the panel, drawn under another key to lose the focus. */
      released: string | null
      /** The branch opened by hand, '' for none; null for the one the user has come to. */
      branch: string | null
      /** The roadmap whose tree shows; null for the first. */
      road: string | null
      /** No roadmap yet, and a prompt was sent: the card offers one. */
      isWelcome: boolean
    }
  }
}
