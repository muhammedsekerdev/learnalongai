// The ranking: a tab for each roadmap, and a search by GitHub name.
import { get, known, language, make, picture, road, say, usual } from './roads.js?v=6';

const $ = (id) => document.getElementById(id);
const number = (n) => n.toLocaleString(language());
const face = (id, size) => make('img', { src: `https://avatars.githubusercontent.com/u/${id}?s=${size}`, alt: '' });
const profile = (name) => make('a', { href: `https://github.com/${encodeURIComponent(name)}`, textContent: name });

/** The first three stand on their own. Two of them can share a place. */
function winner({ place, gitHubId, name, score }) {
  return make('li', { className: { 1: 'gold', 2: 'silver', 3: 'bronze' }[place] ?? '' },
    make('div', { className: 'face' }, face(gitHubId, 192), make('img', { className: 'medal', src: picture(`place-${place}`), alt: say(`${place}. sırada`, `Place ${place}`) })),
    profile(name),
    make('strong', { className: 'score', textContent: say(`${number(score)} puan`, `${number(score)} ${score === 1 ? 'point' : 'points'}`) }));
}

/** The others, with their score beside the best one's. */
function row({ place, gitHubId, name, score }, most) {
  const part = make('div');
  part.style.setProperty('--part', `${(100 * score) / Math.max(1, most)}%`);
  return make('tr', {},
    make('td', { className: 'place', textContent: place }),
    make('td', {}, make('div', { className: 'person' }, face(gitHubId, 72), profile(name))),
    make('td', { className: 'reach' }, make('div', {}, part)),
    make('td', { className: 'number score', textContent: number(score) }));
}

let shown = new URLSearchParams(location.search).get('track') ?? '';
let best = null;

/** The server sends no more than this at once. Beyond it, only the server can search. */
const MOST = 100;
// GitHub's names have no ı, though a Turkish keyboard writes one.
const wanted = () => $('find').value.trim().replace(/^@/, '').replace(/[ıİ]/g, 'i').toLowerCase();
/** What the server found for a name on a roadmap. */
let further = null;
let searching = false;

function matches(name) {
  const here = best.filter((one) => one.name.toLowerCase().includes(name));
  if (further?.name !== name || further.track !== shown) return here;
  const ids = new Set(here.map((one) => one.gitHubId));
  return [...here, ...(further.list ?? []).filter((one) => !ids.has(one.gitHubId))].sort((a, b) => a.place - b.place);
}

function empty(name) {
  if (searching) return say('Aranıyor…', 'Searching…');
  if (name && best.length) {
    if (further?.name === name && further.track === shown && !further.list) return say('Arama şu an yapılamıyor.', "The search can't be done right now.");
    return say(`Bu sıralamada adında “${name}” geçen kimse yok.`, `Nobody in this ranking has “${name}” in their name.`);
  }
  return shown ? say("Bu roadmap'te henüz kimse yok.", 'Nobody is on this roadmap yet.') : say('Sıralamada henüz kimse yok.', 'Nobody is in the ranking yet.');
}

function draw() {
  $('title').textContent = (road(shown).title ?? road(shown).name)();
  if (!best) return;
  const name = wanted();
  const people = name ? matches(name) : best;
  // Those found are a list, each at their own place.
  const winners = name ? [] : people.slice(0, 3);
  const others = people.slice(winners.length);
  $('best').classList.toggle('three', winners.length === 3);
  $('best').replaceChildren(...winners.map(winner));
  $('rows').replaceChildren(...others.map((one) => row(one, best[0]?.score ?? one.score)));
  $('rest').hidden = !others.length;
  $('note').textContent = people.length ? '' : empty(name);
}

let timer;
function search() {
  clearTimeout(timer);
  const name = wanted();
  const track = shown;
  searching = Boolean(name) && best?.length >= MOST && !(further?.name === name && further.track === track && further.list);
  draw();
  if (!searching) return;
  timer = setTimeout(async () => {
    const list = await get(`/ranking?${new URLSearchParams({ ...(track && { track }), name })}`);
    if (name !== wanted() || track !== shown) return;
    further = { name, track, list };
    searching = false;
    draw();
  }, 200);
}
$('find').addEventListener('input', search);

let latest = 0;
async function load() {
  const mine = ++latest;
  $('board').className = `board waiting ${road(shown).color}`;
  draw();
  try {
    const answer = await fetch(shown ? `/ranking?track=${encodeURIComponent(shown)}` : '/ranking');
    if (!answer.ok) throw new Error(answer.status);
    const found = await answer.json();
    if (mine !== latest) return;
    best = found;
    search();
  } catch {
    if (mine !== latest) return;
    best = null;
    $('best').replaceChildren();
    $('rest').hidden = true;
    $('note').textContent = say('Sıralama şu an açılamıyor.', "The ranking can't be shown right now.");
  }
  $('board').classList.remove('waiting');
}

function choose(id) {
  if (id === shown) return;
  shown = id;
  // The address keeps it, to send to someone.
  history.replaceState(null, '', id ? `?track=${encodeURIComponent(id)}` : location.pathname);
  mark();
  load();
}

function mark() {
  for (const tab of $('tabs').children) {
    const isShown = tab.dataset.track === shown;
    tab.setAttribute('aria-selected', isShown);
    tab.tabIndex = isShown ? 0 : -1;
    if (isShown) $('board').setAttribute('aria-labelledby', tab.id);
  }
}

let tracks = usual;
function list() {
  $('tabs').replaceChildren(...['', ...tracks].map((id) => {
    const { art, color, name } = road(id);
    const tab = make('button', { type: 'button', id: `tab-${id || 'all'}`, className: color, onclick: () => choose(id) },
      make('img', { src: picture(art), alt: '' }), name());
    tab.dataset.track = id;
    tab.setAttribute('role', 'tab');
    tab.setAttribute('aria-controls', 'board');
    return tab;
  }));
  mark();
}

$('tabs').addEventListener('keydown', (e) => {
  const all = [...$('tabs').children];
  const at = all.indexOf(document.activeElement);
  const to = { ArrowRight: at + 1, ArrowLeft: at - 1, Home: 0, End: all.length - 1 }[e.key];
  if (at < 0 || to === undefined) return;
  e.preventDefault();
  const next = all[(to + all.length) % all.length];
  next.focus();
  choose(next.dataset.track);
});

let counts;
function count() {
  if (!counts) return;
  for (const [id, n] of Object.entries(counts)) $(`count-${id}`).textContent = number(n);
  $('counts').hidden = false;
}

function ask() {
  $('find').placeholder = say('GitHub kullanıcı adı ara', 'Search a GitHub name');
  $('find').setAttribute('aria-label', $('find').placeholder);
}

document.addEventListener('language', () => { list(); ask(); draw(); count(); });
list();
ask();
load();

const [there, packs] = await Promise.all([known, get('/packs/index.json')]);
if (there) {
  tracks = there;
  // An address with a roadmap that's gone.
  if (shown && !tracks.includes(shown)) choose('');
  list();
}
if (there && packs) {
  const sum = (key) => packs.packs.reduce((all, pack) => all + pack[key], 0);
  counts = { questions: sum('questions'), topics: sum('topics'), tracks: there.length };
  count();
}
