// The roadmap as a game's skill tree: the ranks as medals, and under them the
// branches, each with its crest and its topics as gems that light up a side for
// each right answer. In a narrow view it's one path down; wide enough, the
// branches of a level stand side by side.
import { crest, gem, INK, kindOf, medal, metalOf, roots } from '../../../claude/hooks/art.ts'
import type { Branch, Road, Skills, Topic } from '../types.ts'
import { bar, el, picture } from './dom.ts'
import { inDays, inPoints, of, type View } from './view.ts'

/** Pixels, from which on the branches stand side by side. */
const WIDE = 620
const COLUMN = { most: 340, least: 200, gap: 20 }

const isDone = (branch: Branch) => branch.green === branch.topics.length
const shareOf = ({ topics }: Branch, repeats: number) => topics.reduce((sum, t) => sum + t.step, 0) / Math.max(1, topics.length * (repeats + 1))

/** Who the user is on this roadmap: the medal, the points, and how far the rank is. */
export const drawHero = ({ say, send, isLarge }: View, { due, score }: Skills, { ranks }: Road, title: string) => {
  const here = ranks.findIndex(r => r.isHere)
  // All of them done: the last one stands.
  const place = here < 0 ? ranks.length - 1 : here
  const rank = ranks[place]
  if (!rank) return null
  return el('section', { class: 'hero', color: metalOf(place) },
    el('div', { class: 'row' },
      picture(medal(place, true), 56),
      el('div', { class: 'grow' },
        el('h2', {}, title),
        el('small', {}, el('strong', { class: 'own' }, of(say, rank.title)), ` · ${inPoints(say, score)}`),
        bar(rank.most === 0 ? 0 : rank.points / rank.most, metalOf(place), true),
        el('small', { class: 'dim' }, say(`${rank.points.toLocaleString('tr')} / ${rank.most.toLocaleString('tr')} kademe puanı`, `${rank.points.toLocaleString('en')} / ${rank.most.toLocaleString('en')} rank points`)),
      ),
    ),
    el('div', { class: 'row' },
      el('button', { class: 'main', key: 'ask', onClick: () => send({ do: 'more' }) }, say('Soru sor', 'Ask me now')),
      !isLarge && el('button', { key: 'enlarge', onClick: () => send({ do: 'enlarge' }) }, say('Ağacı büyüt', 'Enlarge the tree')),
      due > 0 ? el('small', { class: 'own', color: INK.yellow }, say(`! ${due} tekrar bekliyor`, `! ${due} to repeat`)) : el('small', { class: 'dim' }, say('bekleyen tekrar yok', 'nothing to repeat')),
    ),
  )
}

/** The one aimed at is in a frame; a click aims at another. */
export const drawRanks = ({ say, send }: View, { track, ranks }: Road) =>
  el('div', { class: 'ranks' },
    ranks.map((rank, ix) => {
      const isAll = rank.topics > 0 && rank.green === rank.topics
      const place = rank.isHere ? say('buradasın', 'you are here') : rank.isGoal ? say('hedefin', 'your goal') : isAll ? say('tamam', 'done') : '\u00a0'
      return el('button', { class: 'rank', key: `rank:${rank.id}`, color: metalOf(ix), pressed: rank.isGoal, title: say('Hedefin yap', 'Make it your goal'), onClick: () => send({ do: 'set', track, to: { rank: rank.id } }) },
        picture(medal(ix, isAll || rank.isHere || rank.done > 0), 40),
        el('strong', {}, of(say, rank.title)),
        bar(rank.total === 0 ? 0 : rank.done / rank.total, metalOf(ix)),
        el('small', { class: 'dim' }, `${rank.green}/${rank.topics}`),
        el('small', { class: 'own' }, place),
      )
    }),
  )

export const drawTree = (view: View, road: Road, repeats: number) => {
  const packs = [...new Set(road.branches.map(b => b.pack))].map(id => road.branches.filter(b => b.pack === id))
  // The first that isn't all green: where the user has come to.
  const here = road.branches.find(b => !isDone(b))?.id
  const chosen = view.here.branch
  const open = chosen !== null && (chosen === '' || road.branches.some(b => b.id === chosen)) ? chosen : here
  return el('div', { class: 'tree' },
    packs.map(branches => el('section', {},
      packs.length > 1 && el('h3', {}, of(view.say, branches[0]!.packTitle)),
      view.width >= WIDE ? drawLevels(view, branches, here, repeats) : branches.map(b => drawStop(view, b, b.id === here, b.id === open, repeats)),
    )),
  )
}

const countOf = ({ say }: View, branch: Branch, isHere: boolean) =>
  el('small', { class: isHere ? 'own' : 'dim' }, `${isHere ? say('buradasın · ', 'you are here · ') : ''}${branch.green}/${branch.topics.length}`)

/** One branch on the path down: its crest on the line, its gems beside it when open. */
const drawStop = (view: View, branch: Branch, isHere: boolean, isOpen: boolean, repeats: number) => {
  const kind = kindOf(branch.id)
  const color = isDone(branch) ? INK.gold : kind.color
  return el('div', { class: branch.isBegun ? 'stop begun' : 'stop', color },
    el('div', { class: 'path' }, picture(crest(kind, branch.isBegun, isDone(branch)), 40)),
    el('div', { class: 'grow' },
      el('button', { class: 'branch', key: `branch:${branch.id}`, expanded: isOpen, onClick: () => view.change({ branch: isOpen ? '' : branch.id }) },
        el('span', { class: 'between' }, el('strong', {}, of(view.say, branch.title)), el('span', {}, countOf(view, branch, isHere), isOpen ? ' ▾' : ' ▸')),
        bar(shareOf(branch, repeats), color),
      ),
      isOpen && drawGems(view, branch, repeats),
    ),
  )
}

/** Room for it: each level's branches in a row, with the lines down from the ones they build on. */
const drawLevels = (view: View, branches: Branch[], here: string | undefined, repeats: number) => {
  const levels = [...new Set(branches.map(b => b.level))].sort((a, b) => a - b).map(level => branches.filter(b => b.level === level))
  const fits = Math.floor((view.width + COLUMN.gap) / (COLUMN.least + COLUMN.gap))
  const across = Math.max(1, Math.min(fits, 5, Math.max(...levels.map(l => l.length))))
  const width = Math.min(COLUMN.most, Math.floor((view.width - COLUMN.gap * (across - 1)) / across))
  const rows = levels.flatMap(level => Array.from({ length: Math.ceil(level.length / across) }, (_, ix) => level.slice(ix * across, (ix + 1) * across)))
  /** The middle of a branch, as a part of the whole width. */
  const middle = (row: Branch[], ix: number) => 0.5 + ((ix - (row.length - 1) / 2) * (width + COLUMN.gap)) / view.width
  return rows.map((row, at) => {
    const above = rows[at - 1] ?? []
    const lines = row.flatMap((branch, ix) =>
      above.flatMap((up, upIx) => (branch.needs.includes(up.id) ? [{ from: middle(above, upIx), to: middle(row, ix), color: isDone(up) ? INK.gold : up.isBegun ? kindOf(up.id).color : null }] : [])),
    )
    const roof = at > 0 && el('div', { class: 'roots' }, lines.length > 0 && picture(roots(lines), 40))
    return el('div', {}, roof, el('div', { class: 'level' }, row.map(branch => {
      const kind = kindOf(branch.id)
      const isHere = branch.id === here
      const color = isDone(branch) ? INK.gold : kind.color
      const drawn = el('div', { class: isDone(branch) || branch.isBegun || isHere ? 'plate lit' : 'plate', color },
        el('div', { class: 'row' },
          picture(crest(kind, branch.isBegun, isDone(branch)), 40),
          el('div', { class: 'grow' }, el('span', { class: 'between' }, el('strong', {}, of(view.say, branch.title)), countOf(view, branch, isHere)), bar(shareOf(branch, repeats), color)),
        ),
        drawGems(view, branch, repeats),
      )
      drawn.style.width = `${width}px`
      return drawn
    })))
  })
}

const drawGems = (view: View, branch: Branch, repeats: number) => el('div', { class: 'gems' }, branch.topics.map(topic => drawGem(view, branch, topic, repeats)))

/** A topic: its gem, its name, and when it comes back. One click asks its question. */
const drawGem = ({ say, send }: View, branch: Branch, topic: Topic, repeats: number) => {
  const kind = kindOf(branch.id)
  const title = of(say, topic.title)
  const sides = repeats + 1
  const isGreen = topic.step >= sides
  const isDue = topic.inDays === 0 && !isGreen
  const back = isGreen ? say('tamam', 'done') : topic.inDays === null ? '' : isDue ? say('tekrar!', 'due!') : say(`${topic.inDays} gün`, inDays(topic.inDays))
  const inside = [
    picture(gem(title, kind, topic.step, sides, isDue), 48),
    el('span', { class: topic.step === 0 ? 'dim' : '' }, title),
    back !== '' && el('small', { class: isDue || isGreen ? 'own' : 'dim', color: isDue ? INK.yellow : INK.green }, isGreen ? back : `${topic.step}/${sides} · ${back}`),
  ]
  // Green: it isn't asked again.
  if (isGreen) return el('div', { class: 'gem' }, ...inside)
  return el('button', { class: 'gem', key: `gem:${topic.id}`, color: kind.color, title: say(`${title}: bu konudan soru sor`, `${title}: ask about this topic`), onClick: () => send({ do: 'ask', topic: topic.id }) }, ...inside)
}
