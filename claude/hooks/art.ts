// The skill tree's drawings: a gem for each topic, a crest for each branch, a
// medal for each rank, and the lines between branches. Each is an image of its
// own, so it can't use the theme's colors; these read on light and dark.

export const INK = { grey: '#7d7f88', red: '#ef5f7a', yellow: '#f2b13c', green: '#5fc26a', gold: '#f3c552', night: '#1d1f27' }

const svg = (size: number, body: string) => `<svg xmlns="http://www.w3.org/2000/svg" width="${size}" height="${size}" viewBox="0 0 ${size} ${size}" fill="none">${body}</svg>`
const text = (words: string) => words.replace(/[&<>"]/g, c => `&#${c.charCodeAt(0)};`)

/** The corners of an even shape, the first two making its top side. */
const corners = (sides: number, middle: number, radius: number) =>
  Array.from({ length: sides }, (_, ix) => {
    const at = ((ix - 0.5) / sides) * 2 * Math.PI - Math.PI / 2
    return [(middle + radius * Math.cos(at)).toFixed(1), (middle + radius * Math.sin(at)).toFixed(1)] as const
  })
const shape = (points: readonly (readonly [string, string])[]) => points.map(p => p.join(',')).join(' ')

// ---- What a branch is about: its color and its sign ----

export type Kind = { color: string; sign: string }
const CODE: Kind = { color: '#4aa3f5', sign: 'M9 7l-5 5 5 5M15 7l5 5-5 5' }
const STAR: Kind = { color: '#c065f2', sign: 'M12 3.500l2.500 5.300 5.800.7-4.300 3.900 1.200 5.700-5.200-2.900-5.200 2.900 1.200-5.700-4.300-3.900 5.800-.7z' }
/** The first that a branch's id fits. */
const KINDS: [RegExp, Kind][] = [
  [/security/, { color: '#ee5b5b', sign: 'M12 3l7 3v5.500c0 4.500-3 7.500-7 9-4-1.500-7-4.500-7-9V6zM9 12l2 2 4-4' }],
  [/testing/, { color: '#e667b5', sign: 'M10 3v6.500L5 18c-.7 1.300.2 2.500 1.500 2.500h11c1.300 0 2.200-1.200 1.500-2.500l-5-8.500V3M8.500 3h7M7.500 14.500h9' }],
  [/performance/, { color: '#ff9f3d', sign: 'M13 3L5 13.500h6L10 21l8-10.500h-6z' }],
  [/background|queues|history/, { color: '#7d8bff', sign: 'M12 3.500a8.500 8.500 0 100 17 8.500 8.500 0 000-17zM12 7.500V12l3 2' }],
  [/team|leadership/, { color: '#f28a4b', sign: 'M9 5a3 3 0 100 6 3 3 0 000-6zM3 19.500c0-7 12-7 12 0M16 5.300a3 3 0 010 5.400M17.500 14c2.300.7 3.500 2.500 3.500 5.500' }],
  [/git-advanced/, STAR],
  [/git/, { color: '#fb7050', sign: 'M7 8v8M7 3.500a2.200 2.200 0 100 4.400 2.200 2.200 0 000-4.400zM7 16a2.200 2.200 0 100 4.400A2.200 2.200 0 007 16zM17 5.500a2.200 2.200 0 100 4.400 2.200 2.200 0 000-4.400zM17 10c0 4-10 2-10 6' }],
  [/injection|integration|rest-api/, { color: '#2fc4ae', sign: 'M9 3v5M15 3v5M6.500 8h11v3.500a5.500 5.500 0 01-11 0zM12 17v4' }],
  [/ef-core|eloquent|sqlalchemy|database|mysql|tables/, { color: '#36bfe0', sign: 'M5 6.500c0-4 14-4 14 0s-14 4-14 0v11c0 4 14 4 14 0v-11M5 12c0 4 14 4 14 0' }],
  [/aspnet|web|fastapi|laravel-basics/, { color: '#5b8cff', sign: 'M12 3.500a8.500 8.500 0 100 17 8.500 8.500 0 000-17zM3.500 12h17M12 3.500c4.500 5 4.500 12 0 17M12 3.500c-4.500 5-4.500 12 0 17' }],
  [/concurrency|distributed|architecture|arch-/, { color: '#63c46b', sign: 'M12 3.500l8.500 4.500L12 12.500 3.500 8zM3.500 12l8.500 4.500 8.500-4.500M3.500 16l8.500 4.500 8.500-4.500' }],
  [/tools|operations/, { color: '#d0b04c', sign: 'M12 8.500a3.500 3.500 0 100 7 3.500 3.500 0 000-7zM12 3v3M12 18v3M3 12h3M18 12h3M5.600 5.600l2.100 2.100M16.300 16.300l2.100 2.100M5.600 18.400l2.100-2.100M16.300 7.700l2.100-2.100' }],
  [/oop|types|joins/, { color: '#9f74f5', sign: 'M12 3l8 4.500v9L12 21l-8-4.500v-9zM4 7.500l8 4.500 8-4.500M12 12v9' }],
  [/advanced/, STAR],
]
export const kindOf = (branch: string): Kind => KINDS.find(([about]) => about.test(branch))?.[1] ?? CODE

// ---- The drawings ----

const GLOW = '<filter id="glow" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="2.400"/></filter>'
const shine = (color: string, light: number, dark: number) =>
  `<linearGradient id="fill" x1="0" y1="0" x2="0" y2="1"><stop stop-color="${color}" stop-opacity="${light}"/><stop offset="1" stop-color="${color}" stop-opacity="${dark}"/></linearGradient>`

/** Two letters that stand for a title. */
export const lettersOf = (title: string) => {
  // `String'ler` is String.
  const words = title.replace(/['’]\p{L}+/gu, '').split(/[^\p{L}\p{N}#+]+/u).filter(w => w !== '')
  const long = words.filter(w => (w.length > 2 || w === w.toUpperCase()) && !/^(ve|ile|and|for|the|with|from)$/.test(w))
  const [first = '?', second] = long.length > 0 ? long : words
  return second ? first.charAt(0) + second.charAt(0).toUpperCase() : first.slice(0, 2)
}

/**
 * A topic: a gem with a side for each right answer it takes, lit as they come. Red
 * until the third, yellow until the last, then green; `!` when it's to repeat.
 */
export const gem = (title: string, { color }: Kind, step: number, sides: number, isDue: boolean) => {
  const [outer, inner] = [corners(sides, 26, 21), corners(sides, 26, 16)]
  const isDone = step >= sides
  const lit = isDone ? INK.green : step >= 3 ? INK.yellow : INK.red
  const lines = outer
    .map(([x, y], ix) => {
      const [toX, toY] = outer[(ix + 1) % sides]!
      const [fromX, fromY, untilX, untilY] = [0.1, 0.1, 0.9, 0.9].map((part, at) => (at % 2 === 0 ? Number(x) + (Number(toX) - Number(x)) * part : Number(y) + (Number(toY) - Number(y)) * part).toFixed(1))
      return `<path d="M${fromX} ${fromY}L${untilX} ${untilY}" stroke="${ix < step ? lit : INK.grey}"${ix < step ? '' : ' stroke-opacity=".45"'}/>`
    })
    .join('')
  const halo = isDone || isDue ? `<polygon class="${isDue ? 'due' : ''}" points="${shape(outer)}" stroke="${isDue ? INK.yellow : INK.green}" stroke-width="4" stroke-opacity=".75" filter="url(#glow)"/>` : ''
  const mark = isDone
    ? `<circle cx="42" cy="42" r="7" fill="${INK.green}" stroke="${INK.night}" stroke-width="1.500"/><path d="M38.800 42.200l2.200 2.200 4.200-4.500" stroke="#fff" stroke-width="1.800" stroke-linecap="round" stroke-linejoin="round"/>`
    : isDue
      ? `<circle cx="42" cy="10" r="7" fill="${INK.yellow}" stroke="${INK.night}" stroke-width="1.500"/><path d="M42 6.300v4.400M42 13.300v.2" stroke="${INK.night}" stroke-width="2.200" stroke-linecap="round"/>`
      : ''
  return svg(
    52,
    `<defs>${GLOW}${step > 0 ? shine(color, 0.95, 0.4) : shine(color, 0.28, 0.08)}</defs>` +
      '<style>@media (prefers-reduced-motion:no-preference){.due{animation:p 1.800s ease-in-out infinite}}@keyframes p{50%{opacity:.25}}</style>' +
      halo +
      `<polygon points="${shape(inner)}" fill="${INK.night}"/><polygon points="${shape(inner)}" fill="url(#fill)" stroke="${color}" stroke-opacity="${step > 0 ? 1 : 0.45}"/>` +
      `<g stroke-width="3.200" stroke-linecap="round">${lines}</g>` +
      `<text x="26" y="31" text-anchor="middle" font-family="Segoe UI,system-ui,sans-serif" font-size="13" font-weight="700" fill="${step > 0 ? '#fff' : '#a3a6b1'}">${text(lettersOf(title))}</text>` +
      mark,
  )
}

/** A branch: a six-sided crest with its sign, gold once all of it is green. */
export const crest = ({ color, sign }: Kind, isBegun: boolean, isDone: boolean) => {
  const [outer, inner] = [corners(6, 26, 22), corners(6, 26, 18)]
  const frame = isDone ? INK.gold : isBegun ? color : INK.grey
  return svg(
    52,
    `<defs>${GLOW}${isBegun ? shine(color, 0.95, 0.45) : shine(color, 0.3, 0.12)}</defs>` +
      (isBegun ? `<polygon points="${shape(outer)}" stroke="${frame}" stroke-width="4" stroke-opacity=".6" filter="url(#glow)"/>` : '') +
      `<polygon points="${shape(outer)}" fill="${INK.night}" stroke="${frame}" stroke-width="2.200" stroke-linejoin="round"/><polygon points="${shape(inner)}" fill="url(#fill)"/>` +
      `<path transform="translate(14 14)" d="${sign}" stroke="${isBegun ? '#fff' : '#b4b7c2'}" stroke-width="1.900" stroke-linecap="round" stroke-linejoin="round"/>`,
  )
}

const METALS = ['#d08a4e', '#b3c0d1', '#f3c552', '#d96bff']
export const metalOf = (rank: number) => METALS[Math.min(rank, METALS.length - 1)]!

/** A rank: a shield with a stripe more for each. */
export const medal = (rank: number, isLit: boolean) => {
  const color = metalOf(rank)
  const stripes = Array.from({ length: rank + 1 }, (_, ix) => {
    const y = 26 + rank * 3 - ix * 6.5
    return `<path d="M18 ${y}l8 5 8-5" stroke="${isLit ? '#fff' : '#b4b7c2'}" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"/>`
  }).join('')
  const outline = 'M26 5l17 6v14c0 11-7 18-17 22C16 43 9 36 9 25V11z'
  return svg(
    52,
    `<defs>${GLOW}${isLit ? shine(color, 1, 0.45) : shine(color, 0.4, 0.15)}</defs>` +
      (isLit ? `<path d="${outline}" stroke="${color}" stroke-width="4" stroke-opacity=".6" filter="url(#glow)"/>` : '') +
      `<path d="${outline}" fill="${INK.night}"/><path d="${outline}" fill="url(#fill)" stroke="${color}" stroke-width="2.200" stroke-linejoin="round"/>${stripes}`,
  )
}

/**
 * The lines from a row of branches down to the next, as wide as its place:
 * where each begins and ends is a part of that width, from 0 to 1.
 */
export const roots = (lines: { from: number; to: number; color: string | null }[]) => {
  const paths = lines.map(({ from, to, color }) => {
    const path = `<path d="M${(from * 1000).toFixed(0)} 0C${(from * 1000).toFixed(0)} 24 ${(to * 1000).toFixed(0)} 16 ${(to * 1000).toFixed(0)} 40"`
    const lit = color ? `${path} stroke="${color}" stroke-width="8" stroke-opacity=".25" vector-effect="non-scaling-stroke"/>` : ''
    return `${lit}${path} stroke="${color ?? INK.grey}" stroke-width="2.500"${color ? '' : ' stroke-opacity=".55"'} vector-effect="non-scaling-stroke"/>`
  })
  return `<svg xmlns="http://www.w3.org/2000/svg" width="4000" height="40" viewBox="0 0 1000 40" preserveAspectRatio="none" fill="none">${paths.join('')}</svg>`
}

// ---- Softer ones: the roadmaps and the question card, which are read ----

/** A color of its own for each roadmap, and the sign of what it's about. */
const ROADS: Record<string, Kind> = {
  dotnet: { color: '#9d8cea', sign: CODE.sign },
  laravel: { color: '#e88f7f', sign: 'M12 3l8 4.500v9L12 21l-8-4.500v-9zM4 7.500l8 4.500 8-4.500M12 12v9' },
  python: { color: '#d9ba66', sign: 'M9 5H6v5l-2 2 2 2v5h3M15 5h3v5l2 2-2 2v5h-3' },
  go: { color: '#6bbfd1', sign: 'M13 3L5 13.500h6L10 21l8-10.500h-6z' },
  sql: { color: '#7aa9e0', sign: 'M5 6.500c0-4 14-4 14 0s-14 4-14 0v11c0 4 14 4 14 0v-11M5 12c0 4 14 4 14 0' },
  'software-architect': { color: '#82bd89', sign: 'M12 3.500l8.500 4.500L12 12.500 3.500 8zM3.500 12l8.500 4.500 8.500-4.500M3.500 16l8.500 4.500 8.500-4.500' },
  backend: { color: '#d795b8', sign: 'M9 3v5M15 3v5M6.500 8h11v3.500a5.500 5.500 0 01-11 0zM12 17v4' },
}
export const roadKind = (track: string): Kind => ROADS[track] ?? { color: '#9aa3b5', sign: CODE.sign }

/** The signs of the panel's own buttons. */
export const SIGN_IN: Kind = { color: '#a994da', sign: 'M12 4a4 4 0 100 8 4 4 0 000-8zM4.500 20.500c0-7.500 15-7.500 15 0' }
export const SIGN_OUT: Kind = { color: '#d98a96', sign: 'M10 4H5v16h5M14 8l4 4-4 4M18 12H9' }
export const LEAVE: Kind = { color: '#9aa3b5', sign: 'M5 7h14M10 7V4.500h4V7M7 7l1 12.500h8L17 7M10.500 11v5M13.500 11v5' }
export const PAUSE: Kind = { color: '#d6b36a', sign: 'M12 3.500a8.500 8.500 0 100 17 8.500 8.500 0 000-17zM12 7.500V12l3.500 2' }
export const RESUME: Kind = { color: '#7fbf8a', sign: 'M8 5l11 7-11 7z' }
export const LANGUAGE: Kind = { color: '#70b8b4', sign: 'M12 3.500a8.500 8.500 0 100 17 8.500 8.500 0 000-17zM3.500 12h17M12 3.500c4.500 5 4.500 12 0 17M12 3.500c-4.500 5-4.500 12 0 17' }

export const SOFT = { green: '#7fbf8a', red: '#d98a96', gold: '#d6b36a', letters: ['#86a8dc', '#a994da', '#70b8b4', '#d0a477', '#c08fb4', '#9aa3b5'] }
const tile = (color: string, inside: string, light: number) =>
  svg(28, `<rect x="1" y="1" width="26" height="26" rx="8" fill="${color}" fill-opacity="${light}" stroke="${color}" stroke-opacity=".7"/>${inside}`)

/** A roadmap's sign on a soft tile. */
export const badge = ({ color, sign }: Kind) =>
  tile(color, `<path transform="translate(5 5) scale(.75)" d="${sign}" stroke="${color}" stroke-width="2.200" stroke-linecap="round" stroke-linejoin="round"/>`, 0.16)

/** An option's letter. */
export const letter = (place: number) => {
  const color = SOFT.letters[place % SOFT.letters.length]!
  return tile(color, `<text x="14" y="18.500" text-anchor="middle" font-family="Segoe UI,system-ui,sans-serif" font-size="13" font-weight="700" fill="${color}">${String.fromCharCode(65 + place)}</text>`, 0.16)
}
/** In the letter's place once answered. */
export const verdict = (isRight: boolean) =>
  tile(isRight ? SOFT.green : SOFT.red, `<path d="${isRight ? 'M8.500 14.500l4 4 7.500-8.500' : 'M9.500 9.500l9 9M18.500 9.500l-9 9'}" stroke="${isRight ? SOFT.green : SOFT.red}" stroke-width="2.600" stroke-linecap="round" stroke-linejoin="round"/>`, 0.2)

/** Stands in for a picture that can't be had. */
export const initial = (name: string) =>
  svg(40, `<circle cx="20" cy="20" r="19" fill="${SIGN_IN.color}" fill-opacity=".25" stroke="${SIGN_IN.color}"/><text x="20" y="26" text-anchor="middle" font-family="Segoe UI,system-ui,sans-serif" font-size="17" font-weight="700" fill="${SIGN_IN.color}">${text(name.charAt(0).toUpperCase())}</text>`)
