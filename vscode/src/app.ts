// What happens when: the card, the panel, signing in. Knows nothing of VS
// Code, which extension.ts brings, so all of it is tested without one.
import { randomInt, randomUUID } from 'node:crypto'

import type { Store } from './kept.ts'
import type { Packs } from './packs.ts'
import { lasting } from './pause.ts'
import { hunksOf, type Pick, type Rules } from './rules.ts'
import { type Server, SignedOut, type Started } from './server.ts'
import type { Both, Card, Change, Chosen, Done, Panel, Report, Shown } from './types.ts'

/** The editor around it. */
export type Host = {
  /** VS Code's own language, until the user chooses one. */
  isEnglish: boolean
  show(shown: Shown): void
  /** Whether the card is before the user's eyes. */
  isSeen(): boolean
  /** The least time between two questions that come by themselves. */
  gap(): number
  openUrl(url: string): void
  openCode(file: string, line: number): void
  enlarge(): void
  /** A short message that goes by itself. */
  tell(words: string): void
  log(line: string): void
}

const ASK_SIGN_IN_EVERY = 3_000
/** As long as the server keeps a sign-in open. */
const SIGN_IN_LASTS = 15 * 60_000
/** Coming back to the window asks the server no more often. */
const SYNC_EVERY = 5 * 60_000
const DAY = 86_400_000

const SOME_MISSING = { tr: 'Bazı sorular şu an indirilemiyor, eldekilerle devam ediyoruz.', en: "Some questions can't be downloaded right now, so we go on with the ones here." }
const NONE_HERE = { tr: 'Sorular şu an indirilemiyor. Sonra yeniden denenecek.', en: "Questions can't be downloaded right now. It will be tried again later." }
const NO_MORE = { tr: 'Bugünlük sorulacak soru kalmadı.', en: 'No more questions for today.' }
const LEFT = { tr: 'Sunucudaki verilerin silindi. Bu bilgisayardaki ilerlemen kaldı.', en: 'Your data on the server is deleted. The progress on this computer stays.' }
const NOT_LEFT = { tr: 'Silme tamamlanamadı, sonra yeniden dene.', en: "The deletion couldn't be completed, try again later." }
// The account may already be gone, for one from another editor.
const LEFT_UNSURE = { tr: 'Oturumun bitmiş, silme doğrulanamadı. Yeniden gir ve tekrar dene.', en: "Your session has ended, so the deletion couldn't be confirmed. Sign in and try again." }
const NOT_KEPT = { tr: 'İlerlemen kaydedilemedi, yeniden dene.', en: "Your progress couldn't be saved, try again." }

/** Whole days since 1970, UTC, as every editor counts them. */
export const today = () => Math.floor(Date.now() / DAY)

const shuffled = (length: number) => {
  const order = Array.from({ length }, (_, ix) => ix)
  for (let ix = length - 1; ix > 0; ix--) {
    const at = randomInt(ix + 1)
    ;[order[ix], order[at]] = [order[at]!, order[ix]!]
  }
  return order
}

export class App {
  #rules: Rules
  #store: Store
  #packs: Packs
  #server: Server
  #host: Host

  #card: Card | null = null
  /** The file the card's code is in. */
  #file: string | null = null
  /** Code a question can be asked about. Only here, never on the disk. */
  #written: Change[] = []
  /** When a question last came by itself, or was last answered or closed. */
  #quietSince = 0
  #timer: NodeJS.Timeout | undefined
  #pauseTimer: NodeJS.Timeout | undefined

  #roads: Panel['roads'] = null
  #trouble: Both | null = null
  #note: Both | null = null
  #report: Report | null = null
  #profile: Shown['profile'] = null
  #started: Started | null = null
  #signInTimer: NodeJS.Timeout | undefined
  #busy = 0
  #syncedAt = 0

  constructor(rules: Rules, store: Store, packs: Packs, server: Server, host: Host) {
    this.#rules = rules
    this.#store = store
    this.#packs = packs
    this.#server = server
    this.#host = host
  }

  async start() {
    await this.show()
    const { tracks } = await this.#store.read()
    if (tracks.length > 0) await this.#prepare(tracks)
    await this.sync()
  }

  /** The user came back to this window: what another editor counted meanwhile comes in, now and then. */
  async comeBack() {
    if (Date.now() - this.#syncedAt < SYNC_EVERY) return this.show()
    await this.sync()
  }

  dispose() {
    clearTimeout(this.#timer)
    clearTimeout(this.#pauseTimer)
    clearInterval(this.#signInTimer)
    this.#written = []
  }

  // ---- What shows ----

  async show() {
    const { tracks, progress, account, waiting, english, pausedUntil } = await this.#store.read()
    const pausedFor = pausedUntil - Date.now()
    clearTimeout(this.#pauseTimer)
    // Shown again when it's over. A timer can't be set for a month, so it looks once a day.
    if (pausedFor > 0) this.#pauseTimer = setTimeout(() => void this.show().catch(error => this.#host.log(String(error))), Math.min(pausedFor, DAY)).unref()
    let skills: Panel['skills'] = null
    try {
      if (tracks.length > 0 && this.#roads) skills = this.#rules('view', { tracks, progress, today: today() })
    } catch (error) {
      this.#host.log(`The tree can't be drawn: ${error}`)
    }
    this.#host.show({
      panel: { english: english ?? this.#host.isEnglish, tracks, roads: this.#roads, skills, name: account?.name ?? null, waiting: waiting.length, trouble: this.#trouble },
      card: this.#card && { ...this.#card, path: this.#card.path?.split(/[\\/]/).pop() ?? null },
      hasCode: this.#written.length > 0,
      signIn: this.#started && { code: this.#started.code },
      profile: account && this.#profile,
      report: this.#report,
      note: this.#note,
      pausedUntil: pausedFor > 0 ? pausedUntil : 0,
      isBusy: this.#busy > 0,
    })
  }

  /** The reason goes only to the log; the user reads it in plain words. */
  #fail(error: unknown, trouble: Both) {
    this.#host.log(`${trouble.en} ${error}`)
    this.#trouble = trouble
  }

  /** The chosen roadmaps' questions, here and up to date; whether there's any to ask. */
  async #prepare(tracks: Chosen[], isAsked = false) {
    try {
      const { roads, here } = await this.#packs.ready(tracks, isAsked)
      this.#roads = roads
      if (here !== 'all') this.#trouble = here === 'some' ? SOME_MISSING : NONE_HERE
      else if (this.#trouble === SOME_MISSING || this.#trouble === NONE_HERE) this.#trouble = null
      return here !== 'none'
    } catch (error) {
      this.#fail(error, NONE_HERE)
      return false
    } finally {
      await this.show()
    }
  }

  /** Nothing is said of a lost connection but in the panel. */
  async sync() {
    this.#syncedAt = Date.now()
    try {
      if (!(await this.#store.read()).account) return
      await this.#server.sync()
      this.#profile = await this.#server.whoAmI()
      this.#trouble = null
    } catch (error) {
      if (error instanceof SignedOut) this.#fail(error, { tr: 'Oturumun bitmiş, yeniden gir.', en: 'Your session has ended, sign in again.' })
      else this.#fail(error, { tr: 'Ortak kayda ulaşılamadı, sonra yeniden denenecek.', en: "Couldn't reach your record, it will be tried again." })
    } finally {
      await this.show()
    }
  }

  // ---- Asking ----

  async #pick(about: { change?: Change; topic?: string } = {}): Promise<Pick | null> {
    const { tracks, progress } = await this.#store.read()
    if (tracks.length === 0 || !(await this.#prepare(tracks))) return null
    const { change, topic } = about
    return this.#rules('pick', { tracks, progress, today: today(), ...(change && { path: change.path, root: change.root, hunks: hunksOf(change) }), ...(topic !== undefined && { topic }) })
  }

  /** A question about the first of the written files that has one. */
  async #pickWritten() {
    for (const change of this.#written) {
      const found = await this.#pick({ change })
      if (found) return { found, change }
    }
    return null
  }

  #put(found: Pick, change: Change | null) {
    this.#card = { ...found, path: change?.path ?? null, id: randomUUID(), order: shuffled(found.options.length), picked: null, outcome: null }
    this.#file = change?.file ?? null
    this.#written = []
    this.#report = null
    this.#note = null
    this.#quietSince = Date.now()
    return this.show()
  }

  /** Files were written: a question about them comes, if it doesn't interrupt. */
  async changed(changes: Change[]) {
    if ((await this.#store.read()).tracks.length === 0) return
    this.#written = changes
    await this.#askQuietly()
  }

  /**
   * Never in place of a question that waits, and never soon after the last
   * one. New code that fits no topic brings a repeat, or the next question
   * from the basics up, as in every editor.
   */
  async #askQuietly() {
    clearTimeout(this.#timer)
    if (this.#written.length === 0) return
    const waits = this.#card !== null && this.#card.picked === null
    // One that isn't about code gives its place to one that is, unless it's being read.
    const mayReplace = waits && this.#card!.why !== 'Code' && !this.#host.isSeen()
    if (waits && !mayReplace) return this.show()
    const left = this.#quietSince + this.#host.gap() - Date.now()
    if (left > 0) {
      this.#timer = setTimeout(() => void this.#askQuietly().catch(error => this.#host.log(String(error))), left)
      return this.show()
    }
    const before = this.#card
    const about = await this.#pickWritten()
    const found = about?.found ?? (waits ? null : await this.#pick())
    const isPaused = await this.#isPaused()
    // The user did something meanwhile.
    if (this.#card !== before) return
    if (found && !isPaused) return this.#put(found, about?.change ?? null)
    this.#written = []
    return this.show()
  }

  /** Asked of the store, right before a question comes: another window may have paused them, or gone on. */
  async #isPaused() {
    return (await this.#store.read()).pausedUntil > Date.now()
  }

  /** No question comes by itself for so long, in any window, and the one here goes with its code. */
  async #pause(ms: number) {
    await this.#store.change(now => ({ ...now, pausedUntil: Date.now() + ms }))
    clearTimeout(this.#timer)
    this.#card = null
    this.#file = null
    this.#written = []
    // Once it's over, new code needn't wait any longer.
    this.#quietSince = 0
    const isEnglish = await this.#isEnglish()
    const time = lasting((tr, en) => (isEnglish ? en : tr), ms)
    this.#host.tell(isEnglish ? `No questions for ${time}.` : `${time} soru gelmeyecek.`)
  }

  /** The user wants one now, paused or not. */
  async #ask(topic?: string) {
    const about = topic === undefined ? await this.#pickWritten() : null
    const found = about?.found ?? (await this.#pick({ topic }))
    if (found) return this.#put(found, about?.change ?? null)
    if (this.#card?.picked != null) this.#card = null
    this.#written = []
    this.#note = NO_MORE
  }

  async #answer(id: string, choice: number) {
    const asked = this.#card
    if (asked?.id !== id || asked.picked !== null || !asked.order.includes(choice)) return
    const answer = { topic: asked.topic, question: asked.question, choice, aboutCode: asked.why === 'Code', day: today() }
    this.#card = { ...asked, picked: choice }
    this.#quietSince = Date.now()
    try {
      let outcome: Card['outcome'] = null
      // Counted here and noted for the server at once: one is never without the other.
      await this.#store.change(now => {
        const { progress, ...rest } = this.#rules('answer', { ...answer, progress: now.progress, today: answer.day })
        outcome = rest
        return { ...now, progress, answers: now.answers + 1, waiting: now.account ? [...now.waiting, answer] : [] }
      })
      if (this.#card?.id === id) this.#card = { ...this.#card, outcome }
    } catch (error) {
      if (this.#card?.id === id) this.#card = asked
      this.#fail(error, NOT_KEPT)
      return
    }
    await this.show()
    void this.sync()
  }

  // ---- The panel ----

  /** Goes over to these roadmaps; when a new one has no question to ask, all stays as it was. */
  async #study(make: (now: Chosen[]) => Chosen[]) {
    const { tracks } = await this.#store.read()
    const next = make(tracks)
    await this.#prepare(next, true)
    const added = next.filter(c => !tracks.some(t => t.track === c.track && t.language === c.language))
    if (this.#roads && added.every(c => this.#packs.hasAny(c))) await this.#store.change(now => ({ ...now, tracks: make(now.tracks) }))
  }

  async #sendReport(id: string, note: string) {
    const [card, words] = [this.#card, note.trim()]
    if (card?.id !== id || words.length < 3 || words.length > 1000 || this.#report === 'sending') return
    this.#report = 'sending'
    await this.show()
    const report = await this.#server.report(card.question, words, (await this.#isEnglish()) ? 'en' : 'tr').catch(error => {
      this.#host.log(`The report wasn't sent: ${error}`)
      return 'failed' as const
    })
    if (this.#card?.id === id) this.#report = report
  }

  async #isEnglish() {
    return (await this.#store.read()).english ?? this.#host.isEnglish
  }

  #cancelSignIn() {
    clearInterval(this.#signInTimer)
    this.#started = null
  }

  async #signIn() {
    this.#cancelSignIn()
    try {
      const started = await this.#server.start()
      this.#started = started
      this.#trouble = null
      this.#host.openUrl(this.#server.pageOf(started))
      const until = Date.now() + SIGN_IN_LASTS
      let isChecking = false
      this.#signInTimer = setInterval(async () => {
        if (isChecking) return
        isChecking = true
        try {
          await this.#checkSignIn(started, until)
        } finally {
          isChecking = false
        }
      }, ASK_SIGN_IN_EVERY)
    } catch (error) {
      this.#fail(error, { tr: 'Giriş başlatılamadı, sonra yeniden dene.', en: "The sign-in couldn't begin, try again later." })
    }
  }

  /** Asks the server whether the browser is done. */
  async #checkSignIn(started: Started, until: number) {
    try {
      const state = Date.now() > until ? 'over' : await this.#server.check(started)
      if (state === 'waiting' || this.#started !== started) return
      this.#cancelSignIn()
      if (state === 'over') this.#fail('over', { tr: 'Giriş tamamlanmadı, yeniden dene.', en: "The sign-in wasn't finished, try again." })
      else await this.sync()
    } catch (error) {
      this.#cancelSignIn()
      this.#fail(error, { tr: 'Anahtar güvenle saklanamadı, giriş yapılmadı.', en: "The key couldn't be kept safely, so you're not signed in." })
    }
    await this.show()
  }

  async #leave() {
    let words = LEFT
    try {
      await this.#server.leave()
      this.#trouble = null
    } catch (error) {
      this.#host.log(`Leaving failed: ${error}`)
      words = error instanceof SignedOut ? LEFT_UNSURE : NOT_LEFT
    }
    this.#host.tell((await this.#isEnglish()) ? words.en : words.tr)
    if (!(await this.#store.read()).account) this.#profile = null
  }

  /** What the user did in the view. */
  async did(done: Done) {
    this.#note = null
    this.#busy++
    try {
      await this.#did(done)
    } catch (error) {
      this.#fail(error, { tr: 'Bir şeyler ters gitti, yeniden dene.', en: 'Something went wrong, try again.' })
    } finally {
      this.#busy--
      await this.show()
    }
  }

  async #did(done: Done): Promise<unknown> {
    const change = (track: string, to: Partial<Chosen>) => this.#study(now => now.map(c => (c.track === track ? { ...c, ...to } : c)))
    switch (done.do) {
      case 'ready': return this.#roads ? undefined : this.#prepare((await this.#store.read()).tracks)
      case 'retry':
        await this.#prepare((await this.#store.read()).tracks, true)
        return this.sync()
      case 'speak': return this.#store.change(now => ({ ...now, english: !(now.english ?? this.#host.isEnglish) }))
      case 'pick': return this.#answer(done.card, done.choice)
      case 'more': return this.#ask()
      case 'ask': return this.#ask(done.topic)
      case 'close':
        this.#card = null
        this.#written = []
        this.#quietSince = Date.now()
        return
      case 'pause': return this.#pause(done.ms)
      case 'resume': return this.#store.change(now => ({ ...now, pausedUntil: 0 }))
      case 'add': return this.#study(now => (now.some(c => c.track === done.track) ? now : [...now, { track: done.track, language: null, rank: 'junior' }]))
      case 'drop': return this.#study(now => now.filter(c => c.track !== done.track))
      case 'set': return change(done.track, done.to)
      case 'report': return this.#sendReport(done.card, done.note)
      case 'openCode': return this.#card?.code && this.#file && this.#host.openCode(this.#file, this.#card.code.line)
      case 'openDocs': return this.#card?.docs?.startsWith('https://') && this.#host.openUrl(this.#card.docs)
      case 'enlarge': return this.#host.enlarge()
      case 'signIn': return this.#signIn()
      case 'openSignIn': return this.#started && this.#host.openUrl(this.#server.pageOf(this.#started))
      case 'cancelSignIn': return this.#cancelSignIn()
      case 'leave': return this.#leave()
      case 'signOut':
        await this.#server.signOut()
        this.#profile = null
        this.#trouble = null
        return
    }
  }
}

