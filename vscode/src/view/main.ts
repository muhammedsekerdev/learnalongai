// The view: the card on top, and under it the panel. It draws what the
// extension tells, and tells it what the user did.
import { badge, INK, initial, LANGUAGE, LEAVE, roadKind, SIGN_IN, SIGN_OUT, SOFT } from '../../../claude/hooks/art.ts'
import { LOGO } from '../../../claude/hooks/logo.ts'
import type { Done, Road, Shown } from '../types.ts'
import { drawCard, drawWelcome } from './card.ts'
import { bar, el, picture } from './dom.ts'
import { drawPauseButton, drawPauses, sayPaused, signed } from './pause.ts'
import { drawHero, drawRanks, drawTree } from './tree.ts'
import { type Here, of, type Say, type View } from './view.ts'

/** VS Code's own, or what another editor that shows this same view puts in `window.learnalongai`: see ../../PORTING.md. */
type Editor = { postMessage(done: Done): void; getState?(): Here | undefined; setState?(here: Here): void }
declare const acquireVsCodeApi: (() => Editor) | undefined
const editor: Editor = typeof acquireVsCodeApi === 'function' ? acquireVsCodeApi() : (window as unknown as { learnalongai: Editor }).learnalongai
const page = document.getElementById('app')!

let here: Here = { road: null, branch: null, reporting: null, words: '', choosing: null, isLeaving: false, scroll: 0, ...editor.getState?.() }
let shown: Shown | undefined
let cardAsked: string | null = null
let isFirst = true
/** What was said of the pause when last drawn. */
let paused = ''
const sayIn = ({ panel: { english } }: Shown): Say => (tr, en) => (english ? en : tr)

const change = (to: Partial<Here>, isDrawn = true) => {
  here = { ...here, ...to }
  editor.setState?.(here)
  if (isDrawn) draw()
}

const draw = () => {
  if (!shown) return
  const { panel, card, note } = shown
  const { roads, skills, tracks, trouble } = panel
  const say = sayIn(shown)
  paused = sayPaused(say, shown.pausedUntil)
  document.documentElement.lang = say('tr', 'en')
  const view: View = { say, send: done => editor.postMessage(done), here, change, width: page.clientWidth, isLarge: document.body.classList.contains('large') }
  const titleOf = (id: string) => of(say, roads?.tracks.find(t => t.id === id)?.title ?? { tr: id, en: id })
  const road = skills?.roadmaps.find(r => r.track === here.road) ?? skills?.roadmaps[0]

  const [focused, scroll] = [(document.activeElement as HTMLElement | null)?.dataset.key, isFirst ? here.scroll : window.scrollY]
  const place = document.activeElement instanceof HTMLTextAreaElement ? document.activeElement.selectionStart : null
  const parts = [
    drawTop(view, shown),
    note && el('p', { class: 'note' }, of(say, note)),
    trouble && el('div', { class: 'row trouble' }, el('span', { class: 'warning grow' }, of(say, trouble)), el('button', { key: 'retry', disabled: shown.isBusy, onClick: () => view.send({ do: 'retry' }) }, say('Yeniden dene', 'Try again'))),
    card ? drawCard(view, card, shown) : tracks.length === 0 && paused === '' && drawWelcome(view),
    road && skills && drawHero(view, skills, road, titleOf(road.track)),
    skills && skills.roadmaps.length > 1 && drawTabs(view, skills.roadmaps, road, titleOf),
    road && drawRanks(view, road),
    road && drawLanguages(view, road, shown),
    road && skills && drawTree(view, road, skills.repeats),
    drawRoadmaps(view, shown, titleOf),
    drawFoot(view, shown),
  ]
  page.replaceChildren(...parts.filter((p): p is HTMLElement => p instanceof HTMLElement))
  page.setAttribute('aria-busy', String(shown.isBusy))

  // As it was before: the place, and the button or the words in hand.
  const again = focused ? page.querySelector<HTMLElement>(`[data-key="${CSS.escape(focused)}"]`) : null
  again?.focus({ preventScroll: true })
  if (again instanceof HTMLTextAreaElement && place !== null) again.setSelectionRange(place, place)
  // A question the user asked for from further down is at the top.
  const isNew = card !== null && cardAsked !== null && card.id !== cardAsked && card.picked === null
  window.scrollTo(0, isNew && document.hasFocus() ? 0 : scroll)
  cardAsked = card?.id ?? ''
  isFirst = false
}

/** LearnAlongAI on the left; on the right the button to pause, and who's signed in or the button to sign in, which go under it when it's narrow. */
const drawTop = (view: View, { panel: { name, waiting }, profile, signIn }: Shown) => {
  const { say, send, here } = view
  return el('header', { class: 'top' },
    el('div', { class: 'row' },
      picture(LOGO, 32),
      el('h1', { class: 'grow' }, 'LearnAlongAI'),
      drawPauseButton(view, paused),
      name !== null && el('div', { class: 'me' }, el('strong', {}, `@${name}`), profile && el('small', { class: 'own', color: INK.yellow }, `Developer Score ${profile.score.toLocaleString(say('tr', 'en'))}`)),
      name !== null && face(name, profile?.gitHubId),
      name === null && !signIn && signed(SIGN_IN, 'sign-in', say('GitHub ile gir', 'Sign in with GitHub'), () => send({ do: 'signIn' })),
    ),
    paused !== '' ? el('small', { class: 'own', color: SOFT.gold }, paused) : here.choosing === 'panel' && drawPauses(view),
    name === null && !signIn && el('small', { class: 'dim' }, say("GitHub ile girersen ilerlemen, LearnAlongAI kullandığın diğer kod editörleri ve IDE'lerle ortak olur. Yalnızca GitHub adın, GitHub Id'n ve profil fotoğrafın alınır.", 'Sign in with GitHub to share your progress with the other code editors and IDEs where you use LearnAlongAI. Only your GitHub name, GitHub ID and picture are taken.')),
    signIn && el('div', { class: 'sign-in' },
      el('span', {}, say('Tarayıcıda onayla. Orada da bu kod yazmalı:', 'Confirm in the browser. It must show this code too:')),
      el('code', {}, signIn.code),
      el('div', { class: 'row' },
        el('button', { class: 'link', key: 'open-sign-in', onClick: () => send({ do: 'openSignIn' }) }, say('Tarayıcı açılmadıysa buraya tıkla', "Click here if the browser didn't open")),
        el('button', { key: 'cancel-sign-in', onClick: () => send({ do: 'cancelSignIn' }) }, say('Vazgeç', 'Cancel')),
      ),
    ),
    name !== null && waiting > 0 && el('small', { class: 'dim' }, say(`${waiting} cevap gönderilmeyi bekliyor`, `${waiting} answers wait to be sent`)),
  )
}

const face = (name: string, gitHubId: number | undefined) => {
  const letter = picture(initial(name), 36)
  letter.className = 'face'
  if (gitHubId !== undefined) {
    const own = new Image()
    own.addEventListener('load', () => (letter.src = own.src))
    own.src = `https://avatars.githubusercontent.com/u/${Math.trunc(gitHubId)}?s=96`
    if (own.complete && own.naturalWidth > 0) letter.src = own.src
  }
  return letter
}

/** The chosen roadmaps, to go from one to another. */
const drawTabs = ({ change }: View, roadmaps: Road[], road: Road | undefined, titleOf: (id: string) => string) =>
  el('div', { class: 'tabs' }, roadmaps.map(r => el('button', { class: 'signed', key: `tab:${r.track}`, color: roadKind(r.track).color, pressed: r === road, onClick: () => change({ road: r.track, branch: null }) }, picture(badge(roadKind(r.track)), 24), titleOf(r.track))))

const drawLanguages = ({ say, send }: View, { track, language }: Road, { panel: { roads } }: Shown) => {
  const languages = roads?.tracks.find(t => t.id === track)?.languages ?? []
  if (languages.length === 0) return null
  const nameOf = (id: string) => of(say, roads?.tracks.find(t => t.id === id)?.language ?? { tr: id, en: id })
  const select = el('select', { key: 'language' }, [['', say('yalnızca ortak konular', 'shared topics only')], ...languages.map(id => [id, nameOf(id)])].map(([id, name]) => new Option(name, id, false, id === (language ?? ''))))
  select.addEventListener('change', () => send({ do: 'set', track, to: { language: select.value || null } }))
  return el('label', { class: 'row' }, say('Dil', 'Language'), select)
}

/** Every roadmap there is, each with its own button: the chosen ones to stop, the others to add. */
const drawRoadmaps = ({ say, send, change }: View, { isBusy, panel: { roads, skills, tracks } }: Shown, titleOf: (id: string) => string) => {
  if (!roads) return isBusy && el('p', { class: 'dim' }, say('Roadmap listesi indiriliyor…', 'Downloading the list of roadmaps…'))
  const chosen = tracks.map(c => c.track)
  const all = [...chosen, ...roads.tracks.map(t => t.id).filter(id => !chosen.includes(id))]
  return el('section', { class: 'roadmaps' },
    el('h3', {}, say("Roadmap'ler", 'Roadmaps')),
    all.map(id => {
      const kind = roadKind(id)
      const isMine = chosen.includes(id)
      const road = skills?.roadmaps.find(r => r.track === id)
      const word = isMine ? say('Bırak', 'Stop') : say('+ Ekle', '+ Add')
      return el('div', { class: isMine ? 'plate lit row' : 'plate row', color: kind.color },
        picture(badge(kind), 32),
        el('div', { class: 'grow' },
          el(isMine ? 'strong' : 'span', {}, titleOf(id)),
          road && bar(road.green / Math.max(1, road.topics), kind.color),
          road && el('small', { class: 'dim' }, say(`${road.green}/${road.topics} konu tamam`, `${road.green}/${road.topics} topics done`)),
        ),
        el('button', { class: 'soft', key: `road:${id}`, color: isMine ? SOFT.red : SOFT.green, label: `${titleOf(id)}: ${word}`, disabled: isBusy, onClick: () => {
          if (!isMine) change({ road: id, branch: null }, false)
          send({ do: isMine ? 'drop' : 'add', track: id })
        } }, word),
      )
    }),
  )
}

const drawFoot = (view: View, { isBusy, panel: { name } }: Shown) => {
  const { say, send, here, change } = view
  return el('footer', {},
    el('div', { class: 'row' },
      signed(LANGUAGE, 'speak', say('English', 'Türkçe'), () => send({ do: 'speak' })),
      name !== null && signed(SIGN_OUT, 'sign-out', say('Çıkış yap', 'Sign out'), () => send({ do: 'signOut' })),
      name !== null && !here.isLeaving && signed(LEAVE, 'leave', say('Sıralamadan ayrıl', 'Leave the ranking'), () => {
        change({ isLeaving: true })
        page.querySelector('.leaving')?.scrollIntoView({ block: 'nearest' })
        page.querySelector<HTMLElement>('[data-key="leave-no"]')?.focus({ preventScroll: true })
      }),
    ),
    name !== null && here.isLeaving && el('div', { class: 'leaving' },
      el('strong', {}, say(`@${name} sunucudan silinsin mi?`, `Delete @${name} from the server?`)),
      el('span', {}, say('Puanın, ilerlemen, cevapların ve rozetlerin sunucudan silinir, bütün editörlerde çıkış yapılır. Geri alınamaz. Bu bilgisayardaki ilerlemen kalır.', 'Your score, progress, answers and badges are deleted from the server, and you are signed out in every editor. This cannot be undone. The progress on this computer stays.')),
      el('div', { class: 'row' },
        el('button', { class: 'main', key: 'leave-no', onClick: () => change({ isLeaving: false }) }, say('Vazgeç', 'Cancel')),
        el('button', { key: 'leave-yes', disabled: isBusy, onClick: () => {
          change({ isLeaving: false })
          send({ do: 'leave' })
        } }, say('Evet, sil ve ayrıl', 'Yes, delete and leave')),
      ),
    ),
  )
}

window.addEventListener('message', ({ data }: MessageEvent<Shown>) => {
  shown = data
  draw()
})
// The time left goes on while nothing else happens.
setInterval(() => shown && sayPaused(sayIn(shown), shown.pausedUntil) !== paused && draw(), 5_000)
let width = 0
new ResizeObserver(() => {
  if (page.clientWidth === width) return
  width = page.clientWidth
  draw()
}).observe(page)
let scrolling: ReturnType<typeof setTimeout> | undefined
window.addEventListener('scroll', () => {
  clearTimeout(scrolling)
  scrolling = setTimeout(() => change({ scroll: window.scrollY }, false), 200)
})
editor.postMessage({ do: 'ready' })
