// The question. It's read, so it's quieter than the tree.
import { gem, kindOf, letter, medal, PAUSE, SOFT, verdict } from '../../../claude/hooks/art.ts'
import type { Card, Shown } from '../types.ts'
import { el, picture } from './dom.ts'
import { drawPauses, signed } from './pause.ts'
import { inDays, inPoints, of, type View } from './view.ts'

export const drawCard = (view: View, card: Card, shown: Shown) => {
  const { say, send, here, change } = view
  const { outcome } = card
  const isChoosing = here.choosing === card.id
  const repeats = shown.panel.skills?.repeats ?? 6
  const sides = repeats + 1
  const branch = shown.panel.skills?.roadmaps.flatMap(r => r.branches).find(b => b.topics.some(t => t.id === card.topic))
  const kind = kindOf(branch?.id ?? '')
  const title = of(say, card.title)
  const step = outcome ? (outcome.green ? sides : outcome.to) : card.step
  const why = {
    Code: say('yazılan koddan', 'from this code'),
    Due: say(`tekrar ${card.step}/${repeats}`, `repeat ${card.step}/${repeats}`),
    Basics: card.step === 0 ? say('yeni konu', 'new topic') : say('yeni soru', 'new question'),
    Badge: say('rozetin için tekrar', 'repeat for your badge'),
  }[card.why]
  return el('section', { class: 'card', label: say('Soru', 'Question') },
    el('header', {},
      picture(gem(title, kind, step, sides, false), 36, `${step}/${sides}`),
      el('div', { class: 'grow' }, el('strong', {}, title), el('small', { class: 'own', color: kind.color }, why)),
      el('div', { class: 'row' },
        signed(PAUSE, 'pause-card', say('Ertele', 'Pause'), () => change({ choosing: isChoosing ? null : card.id }), isChoosing),
        el('button', { class: 'quiet', key: 'close', onClick: () => send({ do: 'close' }) }, outcome ? say('Kapat', 'Close') : say('Sonra', 'Later')),
      ),
    ),
    isChoosing && drawPauses(view),
    card.code && drawCode(view, card, card.code),
    el('p', { class: 'question' }, of(say, card.text) + (card.since ? ` (${card.since}+)` : '')),
    card.sample && el('pre', { class: 'sample' }, card.sample),
    drawOptions(view, card),
    outcome && drawOutcome(view, card, outcome, shown.hasCode),
    drawReport(view, card, shown),
  )
}

/** The changed lines, without the indentation they share. */
const drawCode = ({ say, send }: View, { path }: Card, { line, lines }: NonNullable<Card['code']>) => {
  const indents = lines.filter(l => l.slice(1).trim() !== '').map(l => l.slice(1).search(/\S/))
  const shared = Math.min(...indents, 80)
  const rows = lines.map(l => el('span', { class: l[0] === '+' ? 'line added' : l[0] === '-' ? 'line removed' : 'line' }, el('i', {}, l[0]!), l.slice(1 + shared) || ' '))
  return el('div', { class: 'code' },
    el('button', { class: 'link', key: 'code', title: say('Dosyada göster', 'Show in the file'), onClick: () => send({ do: 'openCode' }) }, `${path ?? ''}:${line}`),
    el('pre', {}, ...rows),
  )
}

/** Once answered they stay where they were, and the letters say which was right. */
const drawOptions = ({ say, send }: View, { answer, id, options, order, picked }: Card) =>
  el('div', { class: 'options' },
    order.map((ix, place) => {
      const [text, isOpen, isRight] = [of(say, options[ix]!), picked === null, ix === answer]
      const isMarked = !isOpen && (isRight || ix === picked)
      const color = isMarked ? (isRight ? SOFT.green : SOFT.red) : SOFT.letters[place % SOFT.letters.length]!
      const inside = [picture(isMarked ? verdict(isRight) : letter(place), 26, isMarked ? (isRight ? say('Doğru', 'Right') : say('Yanlış', 'Wrong')) : ''), el('span', {}, text)]
      return isOpen
        ? el('button', { class: 'option', key: `option:${ix}`, color, onClick: () => send({ do: 'pick', card: id, choice: ix }) }, ...inside)
        : el('div', { class: isMarked ? 'option marked' : 'option past', color }, ...inside)
    }),
  )

const drawOutcome = ({ say, send }: View, card: Card, outcome: NonNullable<Card['outcome']>, hasCode: boolean) => {
  const { gained, green, inDays: days, right, repeats, to } = outcome
  const next =
    days !== null ? say(`Sonraki tekrar ${days} gün sonra (${to}/${repeats})`, `Next repeat in ${inDays(days)} (${to}/${repeats})`)
    : green ? say('Konu yeşil: bir daha sorulmaz', "The topic is green: it won't be asked again")
    : say('Bu konu yeniden sorulacak', 'This topic will be asked again')
  return el('div', { class: 'outcome' },
    el('div', { class: 'explain', color: right ? SOFT.green : SOFT.red },
      el('p', {}, el('strong', { class: 'own' }, right ? say('Doğru. ', 'Right. ') : say('Yanlış. ', 'Not quite. ')), of(say, card.explain)),
      el('small', {}, gained !== 0 && el('strong', { class: 'own', color: gained > 0 ? SOFT.gold : SOFT.red }, `${gained > 0 ? '+' : '−'}${inPoints(say, Math.abs(gained))} · `), next),
    ),
    el('div', { class: 'row' },
      el('button', { class: 'main', key: 'more', onClick: () => send({ do: 'more' }) }, hasCode ? say('Yeni koddan soru', 'Ask about the new code') : say('Bir soru daha', 'Another question')),
      card.docs && el('button', { class: 'link', key: 'docs', title: card.docs, onClick: () => send({ do: 'openDocs' }) }, say('Resmi doküman', 'Official documentation')),
    ),
  )
}

/** The words being written are the view's own, so drawing it anew doesn't lose them. */
const drawReport = (view: View, { id }: Card, { panel, report }: Shown) => {
  const { say, send, here, change } = view
  if (report === 'sent') return el('small', { class: 'dim' }, say('Şikayetin gönderildi, teşekkürler.', 'Your report was sent, thank you.'))
  const isOpen = here.reporting === id
  const toggle = el('button', { class: 'link dim', key: 'report', expanded: isOpen, onClick: () => change({ reporting: isOpen ? null : id, words: '' }) }, say('Şikayet et', 'Report'))
  if (!isOpen) return toggle
  const words = el('textarea', { key: 'words', label: say('Bu soruda yanlış olan ne?', "What's wrong with this question?") })
  words.maxLength = 1000
  words.rows = 3
  words.placeholder = say('Bu soruda yanlış olan ne?', "What's wrong with this question?")
  words.value = here.words
  const button = el('button', { class: 'main', key: 'send-report', disabled: report === 'sending' || here.words.trim().length < 3, onClick: () => send({ do: 'report', card: id, note: words.value }) }, report === 'sending' ? say('Gönderiliyor…', 'Sending…') : say('Gönder', 'Send'))
  words.addEventListener('input', () => {
    change({ words: words.value }, false)
    button.toggleAttribute('disabled', words.value.trim().length < 3)
  })
  return el('div', { class: 'report' },
    toggle,
    words,
    el('small', { class: 'dim' }, say('Soru, yazdığın metin ve dilin gider; kodun gitmez.', 'The question, your words and your language are sent; your code is not.') + (panel.name === null ? '' : say(` Giriş yaptığın için @${panel.name} adın da gider.`, ` You're signed in, so your name @${panel.name} is sent too.`))),
    report === 'failed' && el('small', { class: 'warning' }, say('Gönderilemedi, sonra yeniden dene.', "It couldn't be sent, try again later.")),
    report === 'tooMany' && el('small', { class: 'warning' }, say('Çok sık gönderdin, on dakika sonra yeniden dene.', 'Too many reports, try again in ten minutes.')),
    el('div', { class: 'row' }, button),
  )
}

/** No roadmap yet. */
export const drawWelcome = ({ say }: View) =>
  el('section', { class: 'card' },
    el('header', {}, picture(medal(0, true), 36), el('strong', { class: 'grow' }, say('Yapay zekâ kodunu yazarken öğren', 'Learn while AI writes your code'))),
    el('p', {}, say('Projende yazılan kodla ilgili hazır sorular burada çıkar. Önce bir roadmap seç; yalnızca onun soruları indirilir.', 'Ready-made questions about the code written in your project show here. Choose a roadmap first; only its questions are downloaded.')),
    el('small', { class: 'dim' }, say('Kodun bilgisayarından çıkmaz. Yapay zekâya soru sorulmaz.', 'Your code never leaves your computer. No AI is asked.')),
  )
