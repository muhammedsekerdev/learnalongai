// How long questions can be paused for, and how that's said: the same times
// and words as in the Claude plugin (claude/hooks/draw.tsx).
import type { Say } from './view/view.ts'

const MINUTE = 60_000
const HOUR = 60 * MINUTE
const DAY = 24 * HOUR
export const PAUSES = [5 * MINUTE, 30 * MINUTE, HOUR, 2 * HOUR, 8 * HOUR, DAY, 7 * DAY, 30 * DAY]

/** A time as it's said, rounded up in its largest unit. */
export const lasting = (say: Say, ms: number) => {
  const units = [[30 * DAY, 'ay', 'month'], [7 * DAY, 'hafta', 'week'], [DAY, 'gün', 'day'], [HOUR, 'saat', 'hour'], [MINUTE, 'dk', 'minute']] as const
  // 24 hours is asked for as such; a week that has begun is said in days.
  const [unit, tr, en] = units.find(([size]) => (size > DAY ? ms % size === 0 : size === DAY ? ms > DAY : ms >= size)) ?? units[4]
  const count = Math.max(1, Math.ceil(ms / unit))
  return say(`${count} ${tr}`, `${count} ${en}${count === 1 ? '' : 's'}`)
}
