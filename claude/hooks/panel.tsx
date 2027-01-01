// The panel, as a game's skill tree: the hero on top, the ranks as medals, and
// under them the branches, each with its crest and its topics as gems that
// light up a side for each right answer. In a narrow panel the tree is one
// path down; wide enough, the branches of a level stand side by side.
import type { Badge, Both, Branch, Panel, Profile, Road, Skills, Topic } from '../types'
import { badge, crest, gem, initial, INK, type Kind, kindOf, LANGUAGE, LEAVE, medal, metalOf, PAUSE, RESUME, roadKind, roots, SIGN_IN, SIGN_OUT, SOFT } from './art'
import { LOGO } from './logo'
import { drawPauses, drawSigned, type Elements, inDays, inPoints, lasting, of, type PauseActions, type Say } from './draw'

export type PanelActions = PauseActions & {
  /** Says what a badge shows to everyone, before it does; null: never mind. */
  share: (badge: Badge | null) => Promise<unknown>
  showBadge: (badge: Badge) => Promise<unknown>
  copyBadge: (badge: Badge) => Promise<unknown>
  hideBadge: (badge: Badge) => Promise<unknown>
  /** Turns repeats for badges on, or off. */
  repeat: () => Promise<unknown>
  resume: () => Promise<unknown>
  speak: () => Promise<unknown>
  ask: (topic?: string) => Promise<unknown>
  add: (track: string) => void
  drop: (track: string) => Promise<unknown>
  show: (track: string) => Promise<unknown>
  setRank: (track: string, rank: string) => void
  setLanguage: (track: string, language: string | null) => void
  /** Opens this branch, or none with ''. */
  toggle: (branch: string) => Promise<unknown>
  enlarge: () => Promise<unknown>
  signIn: () => Promise<unknown>
  cancelSignIn: () => Promise<unknown>
  signOut: () => Promise<unknown>
  askToLeave: (isLeaving: boolean) => Promise<unknown>
  leave: () => Promise<unknown>
  retry: () => Promise<unknown>
}

export type PanelView = {
  badges: Badge[] | null
  isRepeating: boolean
  /** The key of the badge the user is asked about. */
  sharing: string | null
  isLeaving: boolean
  profile: Profile | null
  signIn: { code: string; url: string } | null
  /** Milliseconds until questions come by themselves again; 0 when they do. */
  pausedFor: number
  /** Whether the times to pause for are open. */
  isChoosing: boolean
  /** The branch opened by hand; null for the one the user has come to. */
  open: string | null
  /** The roadmap shown; the first when it isn't one of them. */
  shown: string | null
  /** Characters across. */
  columns: number
  isFull: boolean
}

const NONE = 'none'
/** From here on the branches stand side by side. */
const WIDE = 90

// ---- The panel ----

export const drawPanel = (elements: Elements, say: Say, panel: Panel, view: PanelView, on: PanelActions) => {
  const { Box, Button, Text } = elements
  const { name, roads, skills, tracks, trouble } = panel
  const titleOf = (id: string) => of(say, roads?.tracks.find(t => t.id === id)?.title ?? { tr: id, en: id })
  const road = skills?.roadmaps.find(r => r.track === view.shown) ?? skills?.roadmaps[0]
  // A little less than there is, so rounding never breaks a row.
  const columns = Math.max(26, view.columns - 1)

  return (
    <Box flexDirection="column" gap="md">
      {drawTop(elements, say, panel, view, columns, on)}
      {view.signIn && drawSignIn(elements, say, view.signIn, on)}
      {road && skills && drawHero(elements, say, skills, road, titleOf(road.track), columns, view, on)}

      {trouble && (
        <Box gap="sm" alignItems="center">
          <Text color="warning">{of(say, trouble)}</Text>
          <Button key="retry" label={say('Yeniden dene', 'Try again')} onPress={on.retry} />
        </Box>
      )}

      {tracks.length === 0 && (
        <Box flexDirection="column" gap="sm">
          <Text>{say('Bir roadmap seç. Yalnızca onun soruları indirilir.', 'Choose a roadmap. Only its questions are downloaded.')}</Text>
          {drawRoadmaps(elements, say, panel, road, columns, on)}
        </Box>
      )}

      {skills && skills.roadmaps.length > 1 && drawTabs(elements, skills.roadmaps, road, titleOf, columns, on)}

      {road && skills && (
        <Box key={`road:${road.track}`} flexDirection="column" gap="md">
          {drawRanks(elements, say, road, columns, on)}
          {drawLanguages(elements, say, road, panel, on)}
          {drawBadges(elements, say, road, view, columns, on)}
          {drawTree(elements, say, road, skills.repeats, view, columns, on)}
        </Box>
      )}

      {tracks.length > 0 && (
        <Box flexDirection="column" gap="sm">
          <Text size="footnote" weight="semibold" dimColor>{say("Roadmap'ler", 'Roadmaps')}</Text>
          {drawRoadmaps(elements, say, panel, road, columns, on)}
        </Box>
      )}

      <Box gap="sm" flexWrap="wrap" alignItems="center">
        {drawSigned(elements, 'speak', LANGUAGE, say('English', 'Türkçe'), on.speak)}
        {name !== null && drawSigned(elements, 'sign-out', SIGN_OUT, say('Çıkış yap', 'Sign out'), on.signOut)}
        {name !== null && !view.isLeaving && drawSigned(elements, 'leave', LEAVE, say('Sıralamadan ayrıl', 'Leave the ranking'), () => on.askToLeave(true))}
      </Box>
      {name !== null && view.isLeaving && drawLeaving(elements, say, name, on)}
    </Box>
  )
}

/** LearnAlongAI on the left; on the right who's signed in, or the button to sign in. */
const drawTop = (elements: Elements, say: Say, { name, waiting }: Panel, { isChoosing, pausedFor, profile, signIn }: PanelView, columns: number, on: PanelActions) => {
  const { Box, Image, Svg, Text } = elements
  const pausing = pausedFor > 0
    ? drawSigned(elements, 'resume', RESUME, say('Devam et', 'Resume'), on.resume)
    : drawSigned(elements, 'pause', PAUSE, say('Ertele', 'Pause'), on.choose)
  // On a narrow panel the mark alone leaves room for the user's name.
  const isNarrow = columns < 44
  const [brand, face] = [isNarrow ? 5 : 19, 5]
  const width = columns - brand - face - 2
  return (
    <Box flexDirection="column" gap="xs" width={columns}>
      <Box alignItems="center" justifyContent="space-between" width={columns}>
        <Box gap={1} alignItems="center" width={brand}>
          <Svg source={LOGO} alt="" width={32} height={32} />
          {!isNarrow && <Text size="heading" weight="bold">LearnAlongAI</Text>}
        </Box>
        {name === null
          ? !signIn && drawSigned(elements, 'sign-in', SIGN_IN, say('GitHub ile gir', 'Sign in with GitHub'), on.signIn)
          : (
            <Box gap={1} alignItems="center">
              <Box flexDirection="column" alignItems="flex-end" width={width}>
                <Text weight="semibold" wrap="truncate-end">{`@${name}`}</Text>
                {profile && <Text size="footnote" color={INK.yellow} wrap="truncate-end">{`Developer Score ${profile.score.toLocaleString(say('tr', 'en'))}`}</Text>}
              </Box>
              {profile?.face
                ? <Image source={{ png: profile.face }} columns={face} rows={2} alt={name} />
                : <Svg source={initial(name)} alt="" width={40} height={40} />}
            </Box>
          )}
      </Box>
      <Box gap={1} alignItems="center" justifyContent="space-between" width={columns}>
        <Text size="footnote" color={pausedFor > 0 ? SOFT.gold : undefined} dimColor={pausedFor === 0}>
          {pausedFor > 0 ? say(`Sorular ertelendi: ${lasting(say, pausedFor)} kaldı`, `Questions are paused: ${lasting(say, pausedFor)} left`) : ''}
        </Text>
        {pausing}
      </Box>
      {isChoosing && pausedFor === 0 && drawPauses(elements, say, columns, on)}
      {name === null && (
        <Text dimColor size="footnote">
          {say("GitHub ile girersen ilerlemen, LearnAlongAI kullandığın diğer kod editörleri ve IDE'lerle ortak olur. Yalnızca GitHub adın, GitHub Id'n ve profil fotoğrafın alınır.", 'Sign in with GitHub to share your progress with the other code editors and IDEs where you use LearnAlongAI. Only your GitHub name, GitHub ID and picture are taken.')}
        </Text>
      )}
      {name !== null && waiting > 0 && <Text dimColor size="footnote">{say(`${waiting} cevap gönderilmeyi bekliyor`, `${waiting} answers wait to be sent`)}</Text>}
    </Box>
  )
}

const drawSignIn = ({ Box, Button, Link, Text }: Elements, say: Say, { code, url }: { code: string; url: string }, on: PanelActions) => (
  <Box flexDirection="column" gap="xs" borderStyle="round" borderColor="claude" padding="sm">
    <Text>{say('Tarayıcıda onayla. Orada da bu kod yazmalı:', 'Confirm in the browser. It must show this code too:')}</Text>
    <Text size="title" weight="bold" mono>{code}</Text>
    <Box gap="sm" alignItems="center" flexWrap="wrap">
      <Link href={url} label={say('Tarayıcı açılmadıysa buraya tıkla', "Click here if the browser didn't open")} />
      <Button key="cancel-sign-in" label={say('Vazgeç', 'Cancel')} onPress={on.cancelSignIn} />
    </Box>
  </Box>
)

const drawLeaving = ({ Box, Button, Text }: Elements, say: Say, name: string, on: PanelActions) => (
  <Box flexDirection="column" gap="xs" borderStyle="round" borderColor={SOFT.red} padding="sm">
    <Text weight="semibold">{say(`@${name} sunucudan silinsin mi?`, `Delete @${name} from the server?`)}</Text>
    <Text size="footnote">
      {say('Puanın, ilerlemen, cevapların ve rozetlerin sunucudan silinir, bütün editörlerde çıkış yapılır. Geri alınamaz. Bu bilgisayardaki ilerlemen kalır.', 'Your score, progress, answers and badges are deleted from the server, and you are signed out in every editor. This cannot be undone. The progress on this computer stays.')}
    </Text>
    <Box gap="sm" flexWrap="wrap">
      <Button key="leave-no" variant="primary" label={say('Vazgeç', 'Cancel')} onPress={() => on.askToLeave(false)} />
      <Button key="leave-yes" label={say('Evet, sil ve ayrıl', 'Yes, delete and leave')} onPress={on.leave} />
    </Box>
  </Box>
)

/** The chosen roadmaps side by side, to go from one to another. */
const drawTabs = ({ Box, Button, Svg, Text }: Elements, roadmaps: Road[], shown: Road | undefined, titleOf: (id: string) => string, columns: number, on: PanelActions) => {
  const across = Math.min(roadmaps.length, columns >= WIDE ? 4 : 2)
  const width = Math.floor((columns - (across - 1)) / across)
  return (
    <Box gap={1} flexWrap="wrap">
      {roadmaps.map(r => {
        const [kind, isShown, title] = [roadKind(r.track), r === shown, titleOf(r.track)]
        return (
          <Button key={`show:${r.track}`} plain label={`${title} ${r.green}/${r.topics}`} onPress={() => on.show(r.track)}>
            <Box
              key={`show-box:${r.track}`} gap={1} alignItems="center" width={width} padding="xs" borderStyle="round"
              borderColor={isShown ? kind.color : 'promptBorder'} hover={{ borderColor: kind.color }}
            >
              <Svg source={badge(kind)} alt="" width={24} height={24} />
              <Text size="footnote" weight={isShown ? 'semibold' : 'regular'} dimColor={!isShown} wrap="truncate-end">{title}</Text>
            </Box>
          </Button>
        )
      })}
    </Box>
  )
}

/** Every roadmap there is, each with its own button: the chosen ones to stop, the others to add. */
const drawRoadmaps = (elements: Elements, say: Say, { roads, skills, tracks }: Panel, shown: Road | undefined, columns: number, on: PanelActions) => {
  const { Box, Button, Svg, Text } = elements
  const isChosen = (id: string) => tracks.some(c => c.track === id)
  // The one on show first, then the other chosen ones, in the order they were chosen.
  const chosen = tracks.map(c => c.track).sort((a, b) => Number(b === shown?.track) - Number(a === shown?.track))
  const all = [...chosen, ...(roads?.tracks.map(t => t.id).filter(id => !isChosen(id)) ?? [])]
  const across = columns >= WIDE ? 3 : 1
  const width = Math.floor((columns - (across - 1)) / across)
  const [action, sign] = [11, 5]
  return (
    <Box gap={1} flexWrap="wrap">
      {all.map(id => {
        const kind = roadKind(id)
        const title = of(say, roads?.tracks.find(t => t.id === id)?.title ?? { tr: id, en: id })
        const road = skills?.roadmaps.find(r => r.track === id)
        const isMine = isChosen(id)
        const [word, color] = isMine ? [say('Bırak', 'Stop'), SOFT.red] : [say('+ Ekle', '+ Add'), SOFT.green]
        return (
          <Box key={`roadmap:${id}`} gap={1} alignItems="center" width={width} padding="xs" borderStyle="round" borderColor={isMine ? kind.color : 'promptBorder'}>
            <Svg source={badge(kind)} alt="" width={32} height={32} />
            <Box flexDirection="column" gap="xs" width={width - action - sign - 4}>
              <Text weight={isMine ? 'semibold' : 'regular'} dimColor={!isMine} wrap="truncate-end">{title}</Text>
              {road && drawBar({ Box }, road.green / Math.max(1, road.topics), kind.color, 0.2)}
              {road && <Text size="caption" dimColor>{say(`${road.green}/${road.topics} konu tamam`, `${road.green}/${road.topics} topics done`)}</Text>}
            </Box>
            <Button key={`${isMine ? 'drop' : 'add'}:${id}`} plain label={`${title}: ${word}`} onPress={async () => void (await (isMine ? on.drop(id) : on.add(id)))}>
              <Box key={`action-box:${id}`} width={action} justifyContent="center" padding="xs" borderStyle="round" borderColor={color} hover={{ backgroundColor: 'promptBorder' }}>
                <Text size="footnote" weight="semibold" color={color}>{word}</Text>
              </Box>
            </Button>
          </Box>
        )
      })}
    </Box>
  )
}

export const badgeKey = ({ track, language, rank }: Badge) => `${track}:${language ?? ''}:${rank}`

/** The badge of the rank aimed at, and the ones earned or shown already. */
const drawBadges = (elements: Elements, say: Say, { track, language, rank, ranks }: Road, { badges, isRepeating, sharing }: PanelView, columns: number, on: PanelActions) => {
  const { Box, Button, Svg, Text } = elements
  const here = (badges ?? []).filter(b => b.track === track && b.language === language && (b.rank === rank || b.earnedOn !== null || b.public))
  if (here.length === 0) return null
  return (
    <Box key="badges" flexDirection="column" gap="xs">
      <Text size="footnote" weight="semibold" dimColor>{say('Rozetler', 'Badges')}</Text>
      {here.map(badge => {
        const [key, place, isEarned] = [badgeKey(badge), Math.max(0, ranks.findIndex(r => r.id === badge.rank)), badge.earnedOn !== null]
        const title = ranks[place] ? of(say, ranks[place].title) : badge.rank
        return (
          <Box key={`badge:${key}`} flexDirection="column" gap="xs" width={columns} padding="xs" borderStyle="round" borderColor={isEarned ? metalOf(place) : 'promptBorder'}>
            <Box gap={1} alignItems="center">
              <Svg source={medal(place, isEarned)} alt="" width={32} height={32} />
              <Box flexDirection="column" flexGrow={1}>
                <Text size="footnote" weight="semibold">{title}</Text>
                <Text size="caption" dimColor>{(isEarned ? say('kazanıldı', 'earned') : say(`yolunda · %${badge.percent}`, `on the way · ${badge.percent}%`)) + (badge.public ? say(' · herkese açık', ' · public') : '')}</Text>
              </Box>
              {!badge.public && sharing !== key && <Button key={`share:${key}`} label={say("GitHub'a ekle", 'Add to GitHub')} onPress={() => on.share(badge)} />}
            </Box>
            {badge.public && (
              <Box gap="sm" flexWrap="wrap">
                <Button key={`copy:${key}`} label={say("README satırını kopyala", 'Copy the README line')} onPress={() => on.copyBadge(badge)} />
                <Button key={`hide:${key}`} label={say('Herkese kapat', 'Make it private')} onPress={() => on.hideBadge(badge)} />
              </Box>
            )}
            {!badge.public && sharing === key && (
              <Box flexDirection="column" gap="xs">
                <Text size="footnote">
                  {say(
                    "Rozeti herkes görebilir: GitHub adın, resmin, roadmap'in, kademen ve ilerlemen ya da kazandığın tarih. İstediğin zaman kapatabilirsin. GitHub resmin eski kopyasını bir süre daha gösterebilir.",
                    'Everyone can see the badge: your GitHub name and picture, your roadmap and rank, and how far you are or the date you earned it. You can turn it off at any time. GitHub may show an old copy of the picture for a while.',
                  )}
                </Text>
                {!isRepeating && !isEarned && <Text size="footnote" color={SOFT.gold}>{say('Rozeti tamamlamak için aşağıdaki "Rozet için tekrar sor"u da aç.', 'To complete the badge, turn on "Repeat for badges" below too.')}</Text>}
                <Box gap="sm" flexWrap="wrap">
                  <Button key={`show-badge:${key}`} variant="primary" label={say('Herkese aç ve kopyala', 'Make it public and copy')} onPress={() => on.showBadge(badge)} />
                  <Button key={`keep:${key}`} label={say('Vazgeç', 'Cancel')} onPress={() => on.share(null)} />
                </Box>
              </Box>
            )}
          </Box>
        )
      })}
      <Box gap={1} alignItems="center">
        <Button key="repeat" label={isRepeating ? say('✓ Rozet için tekrar sor', '✓ Repeat for badges') : say('Rozet için tekrar sor', 'Repeat for badges')} onPress={on.repeat} />
        <Text size="caption" dimColor>{isRepeating ? say('açık', 'on') : say('kapalı', 'off')}</Text>
      </Box>
      <Text size="caption" dimColor>
        {say('Rozette yalnızca günü gelince verilen cevaplar sayılır. Açıkken yeşil konular da yeniden sorulur.', 'For a badge, only answers given when their day has come count. When on, green topics are asked again too.')}
      </Text>
    </Box>
  )
}

const drawLanguages = ({ Select }: Elements, say: Say, { track, language }: Road, { roads }: Panel, on: PanelActions) => {
  const languages = roads?.tracks.find(t => t.id === track)?.languages ?? []
  if (languages.length === 0) return null
  const nameOf = (id: string) => of(say, roads?.tracks.find(t => t.id === id)?.language ?? { tr: id, en: id })
  return (
    <Select
      key={`language:${track}`}
      label={say('Dil', 'Language')}
      value={language ?? NONE}
      options={[{ value: NONE, label: say('yalnızca ortak konular', 'shared topics only') }, ...languages.map(id => ({ value: id, label: nameOf(id) }))]}
      onSelect={value => on.setLanguage(track, value === NONE ? null : value)}
    />
  )
}

/** Who the user is on this roadmap: the medal, the points, and how far the rank is. */
const drawHero = ({ Box, Button, Svg, Text }: Elements, say: Say, { due, score }: Skills, { ranks }: Road, title: string, columns: number, view: PanelView, on: PanelActions) => {
  const at = Math.max(0, ranks.findIndex(r => r.isHere))
  // All of them done: the last one stands.
  const place = ranks.some(r => r.isHere) ? at : ranks.length - 1
  const rank = ranks[place]
  if (!rank) return null
  const width = columns - 12
  return (
    <Box flexDirection="column" gap="sm" padding="sm" borderStyle="round" borderColor={metalOf(place)} width={columns}>
      <Box gap={1} alignItems="center">
        <Svg source={medal(place, true)} alt={of(say, rank.title)} width={56} height={56} />
        <Box flexDirection="column" gap="xs" width={width}>
          <Text size="heading" weight="bold" wrap="truncate-end">{title}</Text>
          <Text size="footnote" wrap="truncate-end"><Text color={metalOf(place)} weight="semibold">{of(say, rank.title)}</Text>{` · ${inPoints(say, score)}`}</Text>
          {drawBar({ Box }, rank.most === 0 ? 0 : rank.points / rank.most, metalOf(place), 0.45)}
          <Text size="caption" dimColor>{say(`${rank.points.toLocaleString('tr')} / ${rank.most.toLocaleString('tr')} kademe puanı`, `${rank.points.toLocaleString('en')} / ${rank.most.toLocaleString('en')} rank points`)}</Text>
        </Box>
      </Box>
      <Box gap="sm" alignItems="center" flexWrap="wrap">
        <Button key="ask" variant="primary" label={say('Soru sor', 'Ask me now')} onPress={() => on.ask()} />
        {!view.isFull && <Button key="enlarge" label={say('Ağacı büyüt', 'Enlarge the tree')} onPress={on.enlarge} />}
        <Text size="footnote" color={due > 0 ? INK.yellow : undefined} dimColor={due === 0}>
          {due > 0 ? say(`! ${due} tekrar bekliyor`, `! ${due} to repeat`) : say('bekleyen tekrar yok', 'nothing to repeat')}
        </Text>
      </Box>
    </Box>
  )
}

const drawBar = ({ Box }: Pick<Elements, 'Box'>, share: number, color: string, height = 0.3) => (
  <Box width="100%" height={height} backgroundColor="promptBorder">
    <Box width={`${Math.round(100 * Math.min(1, share))}%`} height={height} backgroundColor={color} />
  </Box>
)

/** The ranks as medals: how far each is, and the one aimed at in a frame. */
const drawRanks = ({ Box, Button, Svg, Text }: Elements, say: Say, { track, ranks }: Road, columns: number, on: PanelActions) => {
  const width = Math.floor((columns - (ranks.length - 1)) / Math.max(1, ranks.length))
  return (
    <Box gap={1}>
      {ranks.map((rank, ix) => {
        const isDone = rank.topics > 0 && rank.green === rank.topics
        const title = of(say, rank.title)
        const place = rank.isHere ? say('buradasın', 'you are here') : rank.isGoal ? say('hedefin', 'your goal') : isDone ? say('tamam', 'done') : '\u00a0'
        return (
          <Button key={`rank:${track}:${rank.id}`} plain label={`${title} ${rank.green}/${rank.topics}`} onPress={() => on.setRank(track, rank.id)}>
            <Box
              key={`rank-box:${rank.id}`} flexDirection="column" alignItems="center" gap="xs" width={width} padding="sm" borderStyle="round"
              borderColor={rank.isGoal ? metalOf(ix) : 'promptBorder'} hover={{ borderColor: metalOf(ix) }}
            >
              <Svg source={medal(ix, isDone || rank.isHere || rank.done > 0)} alt="" width={40} height={40} />
              <Text weight="semibold" wrap="truncate-end">{title}</Text>
              {drawBar({ Box }, rank.total === 0 ? 0 : rank.done / rank.total, metalOf(ix))}
              <Text size="caption" dimColor>{`${rank.green}/${rank.topics}`}</Text>
              <Text size="caption" color={metalOf(ix)} wrap="truncate-end">{place}</Text>
            </Box>
          </Button>
        )
      })}
    </Box>
  )
}

/** The branches, pack by pack. */
const drawTree = (elements: Elements, say: Say, road: Road, repeats: number, view: PanelView, columns: number, on: PanelActions) => {
  const { Box, Text } = elements
  const packs = [...new Set(road.branches.map(b => b.pack))].map(id => road.branches.filter(b => b.pack === id))
  // The first that isn't all green: where the user has come to.
  const here = road.branches.find(b => b.green < b.topics.length)?.id
  const open = view.open !== null && (view.open === '' || road.branches.some(b => b.id === view.open)) ? view.open : here
  return (
    <Box flexDirection="column" gap="lg">
      {packs.map(branches => (
        <Box key={`pack:${branches[0]!.pack}`} flexDirection="column" gap="sm">
          {packs.length > 1 && <Text size="footnote" weight="semibold" dimColor>{of(say, branches[0]!.packTitle)}</Text>}
          <Box flexDirection="column">
            {columns >= WIDE
              ? drawLevels(elements, say, branches, here, repeats, columns, on)
              : branches.map((branch, ix) => drawStop(elements, say, branch, { isHere: branch.id === here, isOpen: branch.id === open, isLast: ix === branches.length - 1 }, repeats, columns, on))}
          </Box>
        </Box>
      ))}
    </Box>
  )
}

const isDone = (branch: Branch) => branch.green === branch.topics.length

/** One branch on the path down: its crest on the line, its gems beside it when open. */
const drawStop = (elements: Elements, say: Say, branch: Branch, is: { isHere: boolean; isOpen: boolean; isLast: boolean }, repeats: number, columns: number, on: PanelActions) => {
  const { Box, Button, Svg, Text } = elements
  const width = columns - 7
  const kind = kindOf(branch.id)
  const title = of(say, branch.title)
  const count = `${branch.green}/${branch.topics.length}`
  return (
    <Box key={`branch:${branch.id}`} alignItems="stretch" gap={1}>
      <Box flexDirection="column" alignItems="center" width={5}>
        <Svg source={crest(kind, branch.isBegun, isDone(branch))} alt="" width={40} height={40} />
        {!is.isLast && <Box flexGrow={1} width={0.35} minHeight={0.6} backgroundColor={isDone(branch) ? INK.gold : branch.isBegun ? kind.color : 'promptBorder'} />}
      </Box>
      <Box flexDirection="column" gap="xs" paddingTop="xs" paddingBottom="md" width={width}>
        <Button key={`open:${branch.id}`} plain label={`${title} ${count}`} onPress={() => on.toggle(is.isOpen ? '' : branch.id)}>
          <Box key={`open-box:${branch.id}`} flexDirection="column" gap="xs" width={width}>
            <Box gap={1} alignItems="center" justifyContent="space-between">
              <Text weight="semibold" wrap="truncate-end" hover={{ color: kind.color }}>{title}</Text>
              <Text size="footnote" color={is.isHere ? kind.color : undefined} dimColor={!is.isHere}>{`${is.isHere ? say('buradasın · ', 'you are here · ') : ''}${count} ${is.isOpen ? '▾' : '▸'}`}</Text>
            </Box>
            {drawBar({ Box }, shareOf(branch, repeats), isDone(branch) ? INK.gold : kind.color, 0.2)}
          </Box>
        </Button>
        {is.isOpen && drawGems(elements, say, branch, repeats, width, on)}
      </Box>
    </Box>
  )
}

/** How much of a branch is known, of all its gems' sides. */
const shareOf = ({ topics }: Branch, repeats: number) => topics.reduce((sum, t) => sum + t.step, 0) / Math.max(1, topics.length * (repeats + 1))

/** Room for it: each level's branches in a row, with the lines down from the ones they build on. */
const drawLevels = (elements: Elements, say: Say, branches: Branch[], here: string | undefined, repeats: number, columns: number, on: PanelActions) => {
  const { Box, Svg, Text } = elements
  const levels = [...new Set(branches.map(b => b.level))].sort((a, b) => a - b).map(level => branches.filter(b => b.level === level))
  const across = Math.min(columns >= 140 ? 4 : 3, Math.max(...levels.map(l => l.length)))
  const width = Math.min(44, Math.floor((columns - 2 * (across - 1)) / across))
  const rows = levels.flatMap(level => Array.from({ length: Math.ceil(level.length / across) }, (_, ix) => level.slice(ix * across, (ix + 1) * across)))
  /** The middle of a branch, as a part of the whole width. */
  const middle = (row: Branch[], ix: number) => 0.5 + ((ix - (row.length - 1) / 2) * (width + 2)) / columns
  return rows.map((row, at) => {
    const above = rows[at - 1] ?? []
    const lines = row.flatMap((branch, ix) =>
      above.flatMap((up, upIx) => (branch.needs.includes(up.id) ? [{ from: middle(above, upIx), to: middle(row, ix), color: isDone(up) ? INK.gold : up.isBegun ? kindOf(up.id).color : null }] : [])),
    )
    return (
      <Box key={`level:${row[0]!.id}`} flexDirection="column" width={columns}>
        {at > 0 && <Box width={columns} height={2}>{lines.length > 0 && <Svg source={roots(lines)} alt="" height={40} />}</Box>}
        <Box gap={2} justifyContent="center" alignItems="stretch" width={columns}>
          {row.map(branch => {
            const kind = kindOf(branch.id)
            return (
              <Box
                key={`branch:${branch.id}`} flexDirection="column" gap="sm" width={width} padding="sm" borderStyle="round"
                borderColor={isDone(branch) ? INK.gold : branch.isBegun || branch.id === here ? kind.color : 'promptBorder'}
              >
                <Box gap={1} alignItems="center">
                  <Svg source={crest(kind, branch.isBegun, isDone(branch))} alt="" width={40} height={40} />
                  <Box flexDirection="column" gap="xs" width={width - 9}>
                    <Box gap={1} justifyContent="space-between" alignItems="center">
                      <Text weight="semibold" wrap="truncate-end">{of(say, branch.title)}</Text>
                      <Text size="footnote" color={branch.id === here ? kind.color : undefined} dimColor={branch.id !== here}>{`${branch.id === here ? say('buradasın · ', 'you are here · ') : ''}${branch.green}/${branch.topics.length}`}</Text>
                    </Box>
                    {drawBar({ Box }, shareOf(branch, repeats), isDone(branch) ? INK.gold : kind.color, 0.2)}
                  </Box>
                </Box>
                {drawGems(elements, say, branch, repeats, width - 3, on)}
              </Box>
            )
          })}
        </Box>
      </Box>
    )
  })
}

/** The branch's topics as a chain of gems, row by row. */
const drawGems = (elements: Elements, say: Say, branch: Branch, repeats: number, width: number, on: PanelActions) => {
  const { Box } = elements
  const across = Math.max(2, Math.floor(width / 10))
  const cell = Math.floor(width / across)
  const rows = Array.from({ length: Math.ceil(branch.topics.length / across) }, (_, ix) => branch.topics.slice(ix * across, (ix + 1) * across))
  return (
    <Box flexDirection="column" gap="xs" paddingTop="xs">
      {rows.map(row => (
        <Box key={`gems:${row[0]!.id}`} alignItems="flex-start">
          {row.map((topic, ix) => drawGem(elements, say, branch, topic, { before: row[ix - 1], hasNext: ix < row.length - 1 }, repeats, cell, on))}
        </Box>
      ))}
    </Box>
  )
}

/** Cut into two lines of about the same length, when one is too short for it. */
const inTwo = (title: string, most: number) => {
  const words = title.split(' ')
  if (title.length <= most || words.length === 1) return [title]
  const cuts = words.slice(1).map((_, ix) => [words.slice(0, ix + 1).join(' '), words.slice(ix + 1).join(' ')])
  return cuts.reduce((best, cut) => (Math.max(...cut.map(l => l.length)) < Math.max(...best.map(l => l.length)) ? cut : best))
}

/** A topic: its gem, its name, and when it comes back. One click asks its question.
 * No note on hover: the app lifts one over the panel, where it eats the wheel for as long as the gem has the focus. */
const drawGem = (
  { Box, Button, Svg, Text }: Elements, say: Say, branch: Branch, topic: Topic, chain: { before: Topic | undefined; hasNext: boolean }, repeats: number, width: number, on: PanelActions,
) => {
  const kind = kindOf(branch.id)
  const title = of(say, topic.title)
  const sides = repeats + 1
  const isGreen = topic.step >= sides
  const isDue = topic.inDays === 0 && !isGreen
  const isNew = topic.inDays === null
  const back = isGreen ? say('tamam', 'done') : isNew ? '\u00a0' : isDue ? say('tekrar!', 'due!') : say(`${topic.inDays} gün`, inDays(topic.inDays!))
  const when = isGreen || isNew ? back : `${topic.step}/${sides} · ${back}`
  const line = (from: Topic | undefined) => <Box flexGrow={1} height={0.12} backgroundColor={from === undefined ? undefined : from.step > 0 ? kind.color : 'promptBorder'} />
  const drawn = (
    <Box flexDirection="column" alignItems="center" width={width}>
      <Box alignItems="center" width={width}>
        {line(chain.before)}
        <Svg source={gem(title, kind, topic.step, sides, isDue)} alt={`${topic.step}/${sides}`} width={48} height={48} />
        {line(chain.hasNext ? topic : undefined)}
      </Box>
      {inTwo(title, Math.floor(width * 1.2)).map(part => <Text size="caption" wrap="truncate-end" dimColor={topic.step === 0} hover={{ color: kind.color, dimColor: false }}>{part}</Text>)}
      <Text size="caption" color={isDue ? INK.yellow : isGreen ? INK.green : undefined} dimColor={!isDue && !isGreen} wrap="truncate-end">{when}</Text>
    </Box>
  )
  return (
    <Box key={`gem:${topic.id}`} width={width}>
      {/* Green: it isn't asked again. */}
      {isGreen ? drawn : <Button key={`ask:${topic.id}`} plain label={`${title} ${topic.step}/${sides}`} onPress={() => on.ask(topic.id)}>{drawn}</Button>}
    </Box>
  )
}
