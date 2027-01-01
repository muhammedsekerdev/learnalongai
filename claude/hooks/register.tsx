// LearnAlongAI in Claude Code: asks about the code Claude just wrote on a card above
// the prompt, and brings each topic back until it's known. No model is called,
// and Claude never waits for any of it.
//
// - rules.ts: the rules, Rust as WebAssembly, the same ones for every editor;
// - kept.ts, packs.ts: what's kept, and the downloaded questions;
// - server.ts, secret.ts: signing in, and one record for every editor;
// - draw.tsx, panel.tsx: what shows; this file: what happens when.
import { atom, read, update } from 'claude-code'
import type { EngineInterface, Register } from 'claude-code'

import type { Badge, Card, Chosen, Panel } from '../types'
import { kindOf } from './art'
import { type CardView, drawCard, drawWelcome, lasting, sayIn } from './draw'
import { faceOf } from './face'
import { letGo, rekey } from './focus'
import { change, get, today } from './kept'
import { hasAny, ready } from './packs'
import { badgeKey, drawPanel } from './panel'
import { type Hunk, type Pick, type Progress, rules } from './rules'
import { addressOf, badgesOf, checkSignIn, hideBadge, leave, note, openBrowser, showBadge, SignedOut, signOut, startSignIn, sync, whoAmI } from './server'

const PANE = 'learnalongai'
/** How long Claude has to write something to ask about, before a repeat or the next basic question. */
const WAIT_FOR_CODE = 12_000
const ASK_SIGN_IN_EVERY = 3_000
/** The most lines of one change looked at. */
const MOST_LINES = 2_000

const card = atom({ plugin: 'learnalongai', key: 'card' } as const, null, { shape: 'card-1' })
const panel = atom(
  { plugin: 'learnalongai', key: 'panel' } as const,
  { english: false, tracks: [], roads: null, skills: null, name: null, waiting: 0, trouble: null },
  { shape: 'panel-2' },
)
const signIn = atom({ plugin: 'learnalongai', key: 'signIn' } as const, null)
const started = atom({ plugin: 'learnalongai', key: 'started' } as const, null)
const profile = atom({ plugin: 'learnalongai', key: 'profile' } as const, null)
const badges = atom({ plugin: 'learnalongai', key: 'badges' } as const, null)
const counts = atom({ plugin: 'learnalongai', key: 'counts' } as const, null)
const isRepeating = atom({ plugin: 'learnalongai', key: 'isRepeating' } as const, false)
const sharing = atom({ plugin: 'learnalongai', key: 'sharing' } as const, null)
const isLeaving = atom({ plugin: 'learnalongai', key: 'isLeaving' } as const, false)
const pausedUntil = atom({ plugin: 'learnalongai', key: 'pausedUntil' } as const, 0)
const choosing = atom({ plugin: 'learnalongai', key: 'choosing' } as const, null)
const released = atom({ plugin: 'learnalongai', key: 'released' } as const, null)
const branch = atom({ plugin: 'learnalongai', key: 'branch' } as const, null)
const road = atom({ plugin: 'learnalongai', key: 'road' } as const, null)
const isWelcome = atom({ plugin: 'learnalongai', key: 'isWelcome' } as const, false)

type Change = { path: string; hunks: Hunk[] }

const shuffled = (length: number) => {
  const order = Array.from({ length }, (_, ix) => ix)
  for (let ix = length - 1; ix > 0; ix--) {
    const at = crypto.getRandomValues(new Uint32Array(1))[0]! % (ix + 1)
    ;[order[ix], order[at]] = [order[at]!, order[ix]!]
  }
  return order
}

/** Code of this turn that a question can be asked about. Only here, never in the store. */
let written: Change | null = null
/** Whether this turn brought its question. */
let isAsked = false
let stopSignIn = () => {}
let syncing: Promise<void> | undefined

const SOME_MISSING = { tr: 'Sorular şu an indirilemiyor, eldekilerle devam ediyoruz.', en: "Questions can't be downloaded right now, so we go on with the ones here." }
const NONE_HERE = { tr: 'Sorular şu an indirilemiyor, birazdan yeniden denenecek.', en: "Questions can't be downloaded right now. It will be tried again soon." }

let setting: unknown
const server = () => addressOf(setting)

/** Draws the panel again from what's kept. */
const show = async ($: EngineInterface, more: { roads?: Panel['roads']; trouble?: Panel['trouble'] } = {}) => {
  const { tracks, english } = await get($, 'settings')
  const [progress, account, waiting] = [await get($, 'progress'), await get($, 'account'), await get($, 'waiting')]
  const skills = tracks.length === 0 ? null : await rules($, 'view', { tracks, progress, today: await today($) }).catch(() => null)
  const until = await get($, 'pausedUntil')
  await update($, pausedUntil, () => until)
  const isOn = await get($, 'isRepeating')
  await update($, isRepeating, () => isOn)
  await update($, panel, now => ({ ...now, ...more, tracks, english, skills, name: account?.name ?? null, waiting: account ? waiting.length : 0 }))
  $.ui.status(skills?.due ? sayIn(english)(`LearnAlongAI · ${skills.due} tekrar`, `LearnAlongAI · ${skills.due} to repeat`) : undefined)
}

/** Says it in the panel in plain words; the reason goes only to the debug log. */
const trouble = async ($: EngineInterface, error: unknown, tr: string, en: string) => {
  $.ui.log(`${en} ${error instanceof Error ? error.message : error}`, { to: 'debug' })
  await show($, { trouble: { tr, en } })
}

/** The roadmaps whose questions are here, or on their way. */
let prepared: { tracks: string; done: Promise<boolean> } | undefined

/** The chosen roadmaps' questions, here and up to date; whether there's any to ask. What's missing is tried again later: see `ready`. */
const prepare = async ($: EngineInterface, tracks: Chosen[], isAsked = false) => {
  const done = (async () => {
    try {
      const { roads, here } = await ready($, server(), tracks, isAsked)
      const isAll = here === 'all'
      if (!isAll) prepared = undefined
      await show($, { roads, trouble: isAll ? null : here === 'some' ? SOME_MISSING : NONE_HERE })
      return here !== 'none'
    } catch (error) {
      prepared = undefined
      await trouble($, error, NONE_HERE.tr, NONE_HERE.en)
      return false
    }
  })()
  prepared = { tracks: JSON.stringify(tracks), done }
  return done
}

/** As `prepare`, but once for the same roadmaps. */
const have = async ($: EngineInterface, tracks: Chosen[]) => (prepared?.tracks === JSON.stringify(tracks) ? prepared.done : prepare($, tracks))

/** The points move with every answer, the picture is fetched once. */
const showProfile = async ($: EngineInterface) => {
  const me = await whoAmI($, server()).catch(() => null)
  if (!me) return
  const before = await read($, profile)
  const known = before?.gitHubId === me.gitHubId ? before.face : null
  await update($, profile, () => ({ ...me, face: known }))
  const face = known ?? (await faceOf($, me.gitHubId))
  await update($, profile, now => now && { ...now, face })
}

const noBadges = async ($: EngineInterface) => {
  await update($, badges, () => null)
  await update($, counts, () => null)
}

/** Without a connection the ones shown stay. */
const showBadges = async ($: EngineInterface) => {
  try {
    const now = await badgesOf($, server())
    if (!now) return await noBadges($)
    await update($, badges, () => now.badges)
    await update($, counts, () => now.counts)
  } catch (error) {
    $.ui.log(`LearnAlongAI: no badges: ${error}`, { to: 'debug' })
  }
}

const copyBadge = async ($: EngineInterface, { markdown }: Badge) => {
  const say = sayIn((await get($, 'settings')).english)
  const { isCopied } = markdown ? await $.ui.copy({ text: say(markdown.tr, markdown.en) }) : { isCopied: false }
  $.ui.toast(isCopied ? say("Kopyalandı. GitHub'daki README dosyana yapıştır.", 'Copied. Paste it into your README on GitHub.') : say('Kopyalanamadı, yeniden dene.', "It couldn't be copied, try again."))
}

/** Changes one badge at the server, and shows them as they are there now. */
const withBadge = async ($: EngineInterface, work: () => Promise<Badge | void>) => {
  try {
    const shown = await work()
    if (shown) await copyBadge($, shown)
    await update($, sharing, () => null)
  } catch (error) {
    $.ui.log(`LearnAlongAI: ${error}`, { to: 'debug' })
    const say = sayIn((await get($, 'settings')).english)
    $.ui.toast(say('Rozet değiştirilemedi, sonra yeniden dene.', "The badge couldn't be changed, try again later."))
  }
  await showBadges($)
}

const signedOut = async ($: EngineInterface) => {
  await update($, isLeaving, () => false)
  await update($, profile, () => null)
  await noBadges($)
  await show($, { trouble: null })
}

const leaveRanking = async ($: EngineInterface) => {
  await syncing
  try {
    await leave($, server())
    await signedOut($)
  } catch (error) {
    await update($, isLeaving, () => false)
    if (error instanceof SignedOut) return await trouble($, error, 'Oturumun bitmiş, hiçbir şey silinmedi. Yeniden gir ve tekrar dene.', 'Your session has ended and nothing was deleted. Sign in and try again.')
    $.ui.log(`LearnAlongAI: ${error}`, { to: 'debug' })
    const say = sayIn((await get($, 'settings')).english)
    $.ui.toast(say('Hesabın silinemedi, sonra yeniden dene.', "Your account couldn't be deleted, try again later."))
  }
}

/** One at a time; nothing is said of a lost connection but in the panel. */
const synced = ($: EngineInterface) =>
  (syncing ??= (async () => {
    try {
      if ((await get($, 'account')) === null) {
        await update($, profile, () => null)
        await noBadges($)
        return
      }
      await sync($, server())
      await show($, { trouble: null })
      await showProfile($)
      await showBadges($)
    } catch (error) {
      if (error instanceof SignedOut) await trouble($, error, 'Oturumun bitmiş, yeniden gir.', 'Your session has ended, sign in again.')
      else await trouble($, error, 'Ortak kayda ulaşılamadı, sonra yeniden denenecek.', "Couldn't reach your record, it will be tried again.")
    } finally {
      syncing = undefined
    }
  })())

// ---- Asking ----

const pick = async ($: EngineInterface, about: Partial<Change> & { topic?: string } = {}): Promise<Pick | null> => {
  const { tracks } = await get($, 'settings')
  if (tracks.length === 0) return null
  // Another session may have chosen others, and a change can come before the first ones are read.
  if (!(await have($, tracks))) return null
  const forBadges = (await get($, 'isRepeating')) ? await read($, counts) : null
  return rules($, 'pick', { counts: forBadges, tracks, progress: await get($, 'progress'), today: await today($), ...about, root: about.path === undefined ? '' : await $.session.cwd() })
}

const put = async ($: EngineInterface, found: Pick, path: string | null) => {
  isAsked = true
  const asked: Card = { ...found, path, id: crypto.randomUUID(), order: shuffled(found.options.length), picked: null, outcome: null }
  await update($, card, () => asked)
}

/** `put`, for a question nobody asked for: none comes while they're paused. */
const offer = async ($: EngineInterface, found: Pick, path: string | null) => {
  if (!(await isPaused($))) await put($, found, path)
}

/** Claude changed a file: its question takes the place of one that isn't about code, but never of one being read. */
const changed = async ($: EngineInterface, change: Change) => {
  const now = await read($, card)
  if (now?.why === 'Code' && now.picked === null) return
  const found = await pick($, change)
  if (!found) return
  if (now?.picked != null) written = change
  else await offer($, found, change.path)
}

/** Nothing written to ask about: a repeat, or the next question from the basics up. */
const askAnything = async ($: EngineInterface) => {
  if (isAsked || (await read($, card)) !== null) return
  const found = await pick($)
  if (found) await offer($, found, null)
}

const more = async ($: EngineInterface, topic?: string) => {
  const now = await read($, card)
  const change = topic === undefined ? written : null
  written = null
  const found = (change && (await pick($, change))) ?? (await pick($, topic === undefined ? {} : { topic }))
  if (found) return put($, found, found.why === 'Code' && change ? change.path : null)
  if (now?.picked != null) await update($, card, () => null)
  const { english } = await get($, 'settings')
  $.ui.toast(sayIn(english)('Bugünlük sorulacak soru kalmadı', 'No more questions for today'))
}

const answered = async ($: EngineInterface, id: string, choice: number) => {
  const asked = await read($, card)
  if (asked?.id !== id || asked.picked !== null) return
  await update($, card, now => (now?.id === id ? { ...now, picked: choice } : now))
  const day = await today($)
  const answer = { topic: asked.topic, question: asked.question, choice, aboutCode: asked.why === 'Code', day }
  // Noted for the server before it's counted here: see `sync`.
  await note($, answer)
  let outcome: Card['outcome'] = null
  await change($, 'progress', async (progress): Promise<Progress> => {
    const { progress: next, ...rest } = await rules($, 'answer', { ...answer, progress, today: day })
    outcome = rest
    return next
  })
  await update($, card, now => (now?.id === id ? { ...now, outcome } : now))
  await show($)
  void synced($)
}

// ---- Pausing ----

/** Asked of the store: another session may have paused them, or gone on. */
const isPaused = async ($: EngineInterface) => (await get($, 'pausedUntil')) > (await $.clock.now())

const choose = ($: EngineInterface, where: 'card' | 'panel') => update($, choosing, now => (now === where ? null : where))

const pauseUntil = async ($: EngineInterface, until: number) => {
  await change($, 'pausedUntil', () => until)
  await update($, pausedUntil, () => until)
  await update($, choosing, () => null)
}

/** No question comes by itself for so long, in any session, and the one here goes. */
const pause = async ($: EngineInterface, ms: number) => {
  await pauseUntil($, (await $.clock.now()) + ms)
  written = null
  await update($, card, () => null)
  await update($, isWelcome, () => false)
  const say = sayIn((await get($, 'settings')).english)
  $.ui.toast(say(`${lasting(say, ms)} soru gelmeyecek. Erken açmak için: /learnalongai`, `No questions for ${lasting(say, ms)}. To resume early: /learnalongai`))
}

// ---- The panel ----

const openPanel = async ($: EngineInterface) => {
  await update($, isWelcome, () => false)
  await $.ui.open({ id: PANE, title: 'LearnAlongAI' })
  await prepare($, (await get($, 'settings')).tracks, true)
  void synced($)
}

const speak = async ($: EngineInterface) => {
  await change($, 'settings', now => ({ ...now, english: !now.english }))
  await show($)
}

/** Goes over to these roadmaps; when a new one has no question to ask, all stays as it was. */
const study = async ($: EngineInterface, make: (now: Chosen[]) => Chosen[]) => {
  const { tracks } = await get($, 'settings')
  const next = make(tracks)
  await prepare($, next, true)
  const added = next.filter(c => !tracks.some(t => t.track === c.track && t.language === c.language))
  const has = await Promise.all(added.map(c => hasAny($, c).catch(() => false)))
  if (has.every(Boolean)) {
    await change($, 'settings', now => ({ ...now, tracks: make(now.tracks) }))
  }
  await show($)
}

const cancelSignIn = async ($: EngineInterface) => {
  stopSignIn()
  await update($, started, () => null)
  await update($, signIn, () => null)
}

/** Asks the server until the browser is done. What it asks with is in the state, so a reload of the plugin goes on with it. */
const awaitSignIn = async ($: EngineInterface) => {
  stopSignIn()
  const now = await read($, started)
  if (!now) return cancelSignIn($)
  let isChecking = false
  const timer = $.clock.every(ASK_SIGN_IN_EVERY, async () => {
    if (isChecking) return
    isChecking = true
    try {
      const state = await checkSignIn($, now.server, now)
      if (state === 'waiting') return
      await cancelSignIn($)
      if (state === 'over') return await trouble($, 'over', 'Giriş tamamlanmadı, yeniden dene.', "The sign-in wasn't finished, try again.")
      $.ui.toast(sayIn((await get($, 'settings')).english)(`@${state.name} olarak girdin`, `Signed in as @${state.name}`))
      await show($, { trouble: null })
      await synced($)
    } catch (error) {
      await cancelSignIn($)
      await trouble($, error, 'Anahtar güvenle saklanamadı, giriş yapılmadı.', "The key couldn't be kept safely, so you're not signed in.")
    } finally {
      isChecking = false
    }
  })
  stopSignIn = () => timer.cancel()
}

const beginSignIn = async ($: EngineInterface) => {
  try {
    stopSignIn()
    const address = server()
    const begun = await startSignIn($, address)
    await update($, started, () => ({ server: address, id: begun.id, secret: begun.secret }))
    await update($, signIn, () => ({ code: begun.code, url: begun.url }))
    await awaitSignIn($)
    await openBrowser($, begun.url)
  } catch (error) {
    await trouble($, error, 'Giriş başlatılamadı.', "The sign-in couldn't begin.")
  }
}

const cardActions = ($: EngineInterface, id: string) => ({
  pick: (choice: number) => answered($, id, choice),
  more: () => more($),
  close: () => {
    written = null
    return update($, card, () => null)
  },
  openPanel: () => openPanel($),
  choose: () => choose($, 'card'),
  pause: (ms: number) => pause($, ms),
})

const cardView = ({ skills }: Panel, { topic }: Card, columns: number, isChoosing: boolean): CardView => {
  const place = skills?.roadmaps.flatMap(r => r.branches).find(b => b.topics.some(t => t.id === topic))
  return { kind: kindOf(place?.id ?? ''), sides: (skills?.repeats ?? 6) + 1, columns, hasCode: written !== null, isChoosing }
}

// ---- What happens when ----

/** Runs outside the event, so nothing waits for it and nothing it does can fail the event. */
const later = ($: EngineInterface, work: () => Promise<unknown>, ms = 1) =>
  $.clock.after(ms, () => void work().catch(error => $.ui.log(`LearnAlongAI: ${error}`, { to: 'debug' })))

export const register: Register = (on, options) => {
  setting = options.server

  on('session.start', async ($, e, next) => {
    await $.command.register({ name: 'learnalongai', description: 'LearnAlongAI: your skills, roadmaps and sign-in' })
    later($, () => awaitSignIn($))
    later($, async () => {
      const { tracks } = await get($, 'settings')
      await show($)
      if (tracks.length > 0) await have($, tracks)
      await synced($)
    })
    return next(e)
  })

  on('command.run', { command: 'learnalongai' }, async $ => {
    await openPanel($)
    return { text: 'LearnAlongAI' }
  })

  on('prompt.submit', ($, e, next) => {
    later($, async () => {
      ;[isAsked, written] = [false, null]
      if ((await read($, card))?.picked != null) await update($, card, () => null)
      const [{ tracks, updated }, isQuiet] = [await get($, 'settings'), await isPaused($)]
      if (tracks.length === 0) await update($, isWelcome, () => !isQuiet)
      else if (updated !== (await today($))) await prepare($, tracks)
      void synced($)
    })
    later($, () => askAnything($), WAIT_FOR_CODE)
    return next(e)
  })

  on('tool.call', { tool: ['Edit', 'Write'] }, async ($, e, next) => {
    const ran = await next(e)
    if (ran.deny === undefined && !ran.isError) {
      const { filePath: path, structuredPatch: patch, content } = ran.result as { filePath: string; structuredPatch: { newStart: number; lines: string[] }[]; content?: string }
      later($, async () => {
        const hunks = patch.map(({ newStart, lines }) => ({ line: newStart, lines: lines.slice(0, MOST_LINES) }))
        // A new file has no diff.
        const isNew = hunks.length === 0 && content !== undefined
        await changed($, { path, hunks: isNew ? [{ line: 1, lines: content.split(/\r?\n/, MOST_LINES).map(l => `+${l}`) }] : hunks })
      })
    }
    return ran
  })

  on('turn.complete', ($, e, next) => {
    if (e.agentId === undefined) later($, () => askAnything($))
    return next(e)
  })

  // ---- What shows ----

  on('ui.render', { component: 'AbovePrompt' }, async ($, e, next) => {
    if (e.props.hasSurvey || e.surface !== 'desktop') return next(e)
    const [asked, now, hasWelcome] = [await read($, card), await read($, panel), await read($, isWelcome)]
    const elements = $.ui.resolve(e)
    const say = sayIn(now.english)
    const columns = e.props.bodyColumns
    if (asked) return drawCard(elements, say, asked, cardView(now, asked, columns, (await read($, choosing)) === 'card'), cardActions($, asked.id))
    if (!hasWelcome) return next(e)
    return drawWelcome(elements, say, columns, { openPanel: () => openPanel($), speak: () => speak($), close: () => update($, isWelcome, () => false) })
  })

  on('ui.press', { component: 'Pane', requestId: PANE }, async ($, e, next) => {
    await update($, released, () => letGo(e.element))
    return next(e)
  })

  on('ui.render', { component: 'Pane', requestId: PANE }, async ($, e, next) => {
    if (e.surface !== 'desktop') return next(e)
    const [now, asked, elements] = [await read($, panel), await read($, card), $.ui.resolve(e)]
    const [say, isFull] = [sayIn(now.english), e.props.placement === 'full']
    const pausedFor = Math.max(0, (await read($, pausedUntil)) - (await $.clock.now()))
    const open = await read($, choosing)
    const view = { badges: await read($, badges), isRepeating: await read($, isRepeating), sharing: await read($, sharing), isLeaving: await read($, isLeaving), pausedFor, isChoosing: open === 'panel', signIn: await read($, signIn), profile: await read($, profile), open: await read($, branch), shown: await read($, road), columns: e.props.bodyColumns, isFull }
    const set = (track: string, to: Partial<Chosen>) => void study($, tracks => tracks.map(c => (c.track === track ? { ...c, ...to } : c)))
    const drawn = rekey(drawPanel(elements, say, now, view, {
      speak: () => speak($),
      ask: topic => more($, topic),
      add: track => {
        void study($, tracks => [...tracks, { track, language: null, rank: 'junior' }]).then(() => update($, road, () => track))
      },
      drop: track => study($, tracks => tracks.filter(c => c.track !== track)),
      setRank: (track, rank) => set(track, { rank }),
      setLanguage: (track, language) => set(track, { language }),
      show: track => update($, road, () => track),
      toggle: id => update($, branch, () => id),
      enlarge: () => $.ui.open({ id: PANE, title: 'LearnAlongAI', placement: 'full', closeOnEscape: true }),
      signIn: () => beginSignIn($),
      cancelSignIn: () => cancelSignIn($),
      signOut: async () => {
        await signOut($, server())
        await signedOut($)
      },
      askToLeave: isOn => update($, isLeaving, () => isOn),
      leave: () => leaveRanking($),
      retry: () => openPanel($),
      repeat: async () => {
        const isOn = await change($, 'isRepeating', now => !now)
        await update($, isRepeating, () => isOn)
      },
      share: badge => update($, sharing, () => badge && badgeKey(badge)),
      showBadge: badge => withBadge($, () => showBadge($, server(), badge)),
      copyBadge: badge => copyBadge($, badge),
      hideBadge: badge => withBadge($, () => hideBadge($, server(), badge)),
      choose: () => choose($, 'panel'),
      pause: ms => pause($, ms),
      resume: () => pauseUntil($, 0),
    }), await read($, released))
    // Over the whole window the prompt is out of sight, and the card with it.
    if (!isFull || !asked) return drawn
    return <elements.Box flexDirection="column" gap="lg">{drawCard(elements, say, asked, cardView(now, asked, e.props.bodyColumns, open === 'card'), cardActions($, asked.id))}{drawn}</elements.Box>
  })
}
