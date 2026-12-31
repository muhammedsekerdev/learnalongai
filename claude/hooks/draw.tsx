// The card above the prompt. The panel is in panel.tsx.
import type { ElementTable } from 'claude-code'

import type { Both, Card } from '../types'
import { badge, gem, type Kind, letter, medal, PAUSE, SOFT, verdict } from './art'

export type Say = (tr: string, en: string) => string
export const sayIn = (english: boolean): Say => (tr, en) => (english ? en : tr)
export const of = (say: Say, both: Both) => say(both.tr, both.en)

export type Elements = ElementTable<'desktop'>

const nameOf = (path: string) => path.split(/[\\/]/).pop() ?? path

/** The changed lines as the one hunk of a diff, without the indentation they share. */
const diffOf = ({ line, lines }: NonNullable<Card['code']>) => {
  const indents = lines.filter(l => l.slice(1).trim() !== '').map(l => l.slice(1).search(/\S/))
  const shared = Math.min(...indents, 80)
  const count = (not: string) => lines.filter(l => !l.startsWith(not)).length
  return [`@@ -${line},${count('+')} +${line},${count('-')} @@`, ...lines.map(l => l[0] + l.slice(1 + shared))].join('\n')
}

const MINUTE = 60_000
const HOUR = 60 * MINUTE
const DAY = 24 * HOUR
/** What questions can be paused for. */
const PAUSES = [5 * MINUTE, 30 * MINUTE, HOUR, 2 * HOUR, 8 * HOUR, DAY, 7 * DAY, 30 * DAY]

export type PauseActions = {
  /** Opens the times to choose from, or closes them. */
  choose: () => Promise<unknown>
  pause: (ms: number) => Promise<unknown>
}

/** A time as it's said, rounded up in its largest unit. */
export const lasting = (say: Say, ms: number) => {
  const units = [[30 * DAY, 'ay', 'month'], [7 * DAY, 'hafta', 'week'], [DAY, 'gün', 'day'], [HOUR, 'saat', 'hour'], [MINUTE, 'dk', 'minute']] as const
  // 24 hours is asked for as such; a week that has begun is said in days.
  const [unit, tr, en] = units.find(([size]) => (size > DAY ? ms % size === 0 : size === DAY ? ms > DAY : ms >= size)) ?? units[4]
  const count = Math.max(1, Math.ceil(ms / unit))
  return say(`${count} ${tr}`, `${count} ${en}${count === 1 ? '' : 's'}`)
}

/** A button with its sign, in its color. */
export const drawSigned = ({ Box, Button, Svg, Text }: Elements, key: string, kind: Kind, label: string, onPress: () => Promise<unknown>) => (
  <Button key={key} plain label={label} onPress={onPress}>
    <Box key={`${key}-box`} gap={1} alignItems="center" width={label.length + 8} padding="xs" borderStyle="round" borderColor={kind.color} hover={{ backgroundColor: 'promptBorder' }}>
      <Svg source={badge(kind)} alt="" width={24} height={24} />
      <Text size="footnote" weight="semibold" color={kind.color} wrap="truncate-end">{label}</Text>
    </Box>
  </Button>
)

/** The times questions can be paused for. */
export const drawPauses = ({ Box, Button, Text }: Elements, say: Say, columns: number, on: PauseActions) => (
  <Box key="pauses" gap="xs" flexWrap="wrap" width={columns}>
    {PAUSES.map((ms, ix) => {
      const [label, color] = [lasting(say, ms), SOFT.letters[ix % SOFT.letters.length]!]
      return (
        <Button key={`pause:${ms}`} plain label={label} onPress={() => on.pause(ms)}>
          <Box key={`pause-box:${ms}`} justifyContent="center" width={label.length + 4} padding="xs" borderStyle="round" borderColor={color} hover={{ backgroundColor: 'promptBorder' }}>
            <Text size="footnote" weight="semibold" color={color}>{label}</Text>
          </Box>
        </Button>
      )
    })}
  </Box>
)

export type CardActions = PauseActions & {
  pick: (choice: number) => Promise<unknown>
  more: () => Promise<unknown>
  close: () => Promise<unknown>
  openPanel: () => Promise<unknown>
}

/** What the card needs to know of its place: its topic's kind, the sides of a gem, and the characters across. */
export type CardView = { kind: Kind; sides: number; columns: number; hasCode: boolean; isChoosing: boolean }

/** Two side by side from here on, when they're short enough. */
const TWO = 76
/** The widest a line is still easy to read. */
const MOST = 110

/**
 * The question. It's read, so it's quieter than the panel: thin frames, soft
 * colors, nothing that glows or moves but the topic's gem.
 */
export const drawCard = (elements: Elements, say: Say, card: Card, { kind, sides, columns, hasCode, isChoosing }: CardView, on: CardActions) => {
  const { Box, Button, Code, Link, Svg, Text } = elements
  const why = {
    Code: say('yazılan koddan', 'from this code'),
    Due: say(`tekrar ${card.step}/${sides - 1}`, `repeat ${card.step}/${sides - 1}`),
    Basics: card.step === 0 ? say('yeni konu', 'new topic') : say('yeni soru', 'new question'),
    Badge: say('rozetin için tekrar', 'repeat for your badge'),
  }[card.why]
  const { outcome } = card
  const width = Math.max(30, Math.min(columns - 1, MOST))
  const inner = width - 3
  // An answer moves it at once.
  const step = outcome ? (outcome.green ? sides : outcome.to) : card.step
  const title = of(say, card.title)
  const color = outcome?.right ? SOFT.green : SOFT.red
  return (
    <Box key={`card:${card.id}`} flexDirection="column" gap="sm" width={width} padding="sm" borderStyle="round" borderColor="promptBorder">
      <Box gap={1} alignItems="center" width={inner}>
        <Svg source={gem(title, kind, step, sides, false)} alt={`${step}/${sides}`} width={36} height={36} />
        <Box flexDirection="column" flexGrow={1}>
          <Text weight="semibold">{title}</Text>
          <Text size="footnote" color={kind.color}>{why}</Text>
        </Box>
        {drawSigned(elements, `choose:${card.id}:${isChoosing}`, PAUSE, say('Ertele', 'Pause'), on.choose)}
        <Button key={`close:${card.id}`} role="dismiss" label={say('Sonra', 'Later')} onPress={on.close} />
      </Box>
      {isChoosing && drawPauses(elements, say, inner, on)}
      {card.code && (
        <Box flexDirection="column">
          <Text dimColor size="footnote">{`${nameOf(card.path ?? '')}:${card.code.line}`}</Text>
          <Code format="diff" source={diffOf(card.code)} path={card.path ?? undefined} wrap="truncate-end" />
        </Box>
      )}
      <Text weight="medium">{of(say, card.text) + (card.since ? ` (${card.since}+)` : '')}</Text>
      {card.sample && <Code source={card.sample} />}
      {drawOptions(elements, say, card, inner, on)}
      {outcome && (
        <Box flexDirection="column" gap="sm" width={inner}>
          <Box flexDirection="column" gap="xs" width={inner} padding="sm" borderStyle="round" borderColor={color}>
            <Text>
              <Text weight="semibold" color={color}>{outcome.right ? say('Doğru. ', 'Right. ') : say('Yanlış. ', 'Not quite. ')}</Text>
              {of(say, card.explain)}
            </Text>
            <Text size="footnote">
              {outcome.gained !== 0 && <Text color={outcome.gained > 0 ? SOFT.gold : SOFT.red} weight="semibold">{gained(say, outcome.gained)}</Text>}
              <Text dimColor>{nextRepeat(say, card)}</Text>
            </Text>
          </Box>
          <Box gap="sm" alignItems="center" flexWrap="wrap">
            <Button key={`more:${card.id}`} variant="primary" label={hasCode ? say('Yeni koddan soru', 'Ask about the new code') : say('Bir soru daha', 'Another question')} onPress={on.more} />
            <Button key={`panel:${card.id}`} label={say('Becerilerim', 'My skills')} onPress={on.openPanel} />
            {card.docs && <Link href={card.docs} label={say('Resmi doküman', 'Official documentation')} />}
          </Box>
        </Box>
      )}
    </Box>
  )
}

/** The options, each with its letter; once answered they stay where they were, and the letters say which was right. */
const drawOptions = ({ Box, Button, Svg, Text }: Elements, say: Say, { answer, id, options, order, picked }: Card, columns: number, on: CardActions) => {
  const words = order.map(ix => of(say, options[ix]!))
  const across = columns >= TWO && words.every(w => w.length <= columns * 0.7) ? 2 : 1
  const width = Math.floor((columns - (across - 1)) / across)
  const rows = Array.from({ length: Math.ceil(order.length / across) }, (_, ix) => order.slice(ix * across, (ix + 1) * across))
  return (
    <Box flexDirection="column" gap="xs" width={columns}>
      {rows.map((row, at) => (
        <Box key={`options:${id}:${at}`} gap={1} alignItems="stretch" width={columns}>
          {row.map((ix, place) => {
            const [text, isOpen, isRight] = [of(say, options[ix]!), picked === null, ix === answer]
            const isMarked = !isOpen && (isRight || ix === picked)
            const color = SOFT.letters[(at * across + place) % SOFT.letters.length]!
            const drawn = (
              <Box
                key={`option:${id}:${ix}`} gap={1} alignItems="center" width={width} padding="xs" borderStyle="round"
                borderColor={isMarked ? (isRight ? SOFT.green : SOFT.red) : 'promptBorder'} hover={isOpen ? { borderColor: color } : undefined}
              >
                <Svg source={isMarked ? verdict(isRight) : letter(at * across + place)} alt={isMarked ? (isRight ? '✓' : '✗') : ''} width={26} height={26} />
                <Box width={width - 6}><Text dimColor={!isOpen && !isMarked}>{text}</Text></Box>
              </Box>
            )
            return isOpen ? <Button key={`pick:${id}:${ix}`} plain label={text} onPress={() => on.pick(ix)}>{drawn}</Button> : drawn
          })}
        </Box>
      ))}
    </Box>
  )
}

export const inPoints = (say: Say, n: number) => say(`${n.toLocaleString('tr')} puan`, `${n.toLocaleString('en')} ${n === 1 ? 'point' : 'points'}`)
const gained = (say: Say, n: number) => (n === 0 ? '' : `${n > 0 ? '+' : '−'}${inPoints(say, Math.abs(n))} · `)
export const inDays = (n: number) => (n === 1 ? '1 day' : `${n} days`)

const nextRepeat = (say: Say, { outcome, why }: Card) => {
  if (why === 'Badge' && outcome?.right) return say('Rozetin için sayılır', 'It counts for your badge')
  if (!outcome || outcome.inDays === null) {
    return outcome?.green ? say('Konu yeşil: bir daha sorulmaz', "The topic is green: it won't be asked again") : say('Bu konu yeniden sorulacak', 'This topic will be asked again')
  }
  const at = `(${outcome.to}/${outcome.repeats})`
  return say(`Sonraki tekrar ${outcome.inDays} gün sonra ${at}`, `Next repeat in ${inDays(outcome.inDays)} ${at}`)
}

export const drawWelcome = ({ Box, Button, Svg, Text }: Elements, say: Say, columns: number, on: { openPanel: () => Promise<unknown>; speak: () => Promise<unknown>; close: () => Promise<unknown> }) => (
  <Box key="welcome" flexDirection="column" gap="sm" width={Math.max(30, Math.min(columns - 1, MOST))} padding="sm" borderStyle="round" borderColor="promptBorder">
    <Box gap={1} alignItems="center">
      <Svg source={medal(0, true)} alt="" width={36} height={36} />
      <Box flexGrow={1}><Text weight="semibold">{say('Yapay zekâ kodunu yazarken öğren', 'Learn while AI writes your code')}</Text></Box>
      <Button key="welcome:close" role="dismiss" label={say('Sonra', 'Later')} onPress={on.close} />
    </Box>
    <Text>
      {say(
        "Claude çalışırken yazdığı kodla ilgili sorular burada çıkar. Önce bir roadmap seç; yalnızca onun soruları indirilir.",
        "While Claude works, questions about its code show here. Choose a roadmap first; only its questions are downloaded.",
      )}
    </Text>
    <Box gap="sm">
      <Button key="welcome:open" variant="primary" label={say('Roadmap seç', 'Choose a roadmap')} onPress={on.openPanel} />
      <Button key="welcome:speak" label={say('English', 'Türkçe')} onPress={on.speak} />
    </Box>
  </Box>
)
