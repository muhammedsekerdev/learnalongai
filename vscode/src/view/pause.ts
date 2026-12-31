// The button that pauses the questions, the times to choose from, and what's
// said while they're paused.
import { badge, type Kind, PAUSE, RESUME, SOFT } from '../../../claude/hooks/art.ts'
import { lasting, PAUSES } from '../pause.ts'
import { el, picture } from './dom.ts'
import type { Say, View } from './view.ts'

/** A button with its sign, in its color. */
export const signed = (kind: Kind, key: string, label: string, onClick: () => void, expanded?: boolean) =>
  el('button', { class: 'signed', key, color: kind.color, expanded, onClick }, picture(badge(kind), 24), label)

/** '' when they aren't paused. */
export const sayPaused = (say: Say, until: number) => {
  const left = until - Date.now()
  return left > 0 ? say(`Sorular ertelendi: ${lasting(say, left)} kaldı`, `Questions are paused: ${lasting(say, left)} left`) : ''
}

export const drawPauses = ({ say, send, change }: View) =>
  el('div', { class: 'row pauses' }, PAUSES.map((ms, ix) => el('button', { class: 'soft', key: `pause:${ms}`, color: SOFT.letters[ix % SOFT.letters.length]!, onClick: () => {
    change({ choosing: null }, false)
    send({ do: 'pause', ms })
  } }, lasting(say, ms))))

/** `paused` is what `sayPaused` says. */
export const drawPauseButton = ({ say, send, here, change }: View, paused: string) => {
  const isChoosing = here.choosing === 'panel'
  return paused === ''
    ? signed(PAUSE, 'pause', say('Ertele', 'Pause'), () => change({ choosing: isChoosing ? null : 'panel' }), isChoosing)
    : signed(RESUME, 'resume', say('Devam et', 'Resume'), () => send({ do: 'resume' }))
}
