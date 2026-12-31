// The sample question: what a click on an option does in the editor. Another
// roadmap or level brings another question, one at a time from the server.
import { known, make, picture, road, usual } from './roads.js?v=6';

const $ = (id) => document.getElementById(id);
const both = ({ tr, en }) => ['tr', 'en'].map((lang) => make('span', { className: 'say', lang, textContent: { tr, en }[lang] }));
const LETTERS = ['blue', 'violet', 'teal', 'orange', 'pink', 'silver'];
/** Up to here the options stand side by side. */
const SHORT = 12;

const chosen = { track: 'dotnet', rank: 'junior' };
// The one in the page: ef-core.quiz, n-plus-one.
let shown = '8794a78aa5';

function answer(button) {
  const all = [...$('choices').children];
  const right = 'right' in button.dataset;
  const mark = (one, color, sign) => {
    one.classList.add(color);
    // The marks say it too, not only the colors.
    one.firstElementChild.textContent = sign;
  };
  for (const other of all) other.disabled = true;
  if (!right) mark(button, 'red', '✗');
  mark(all.find((one) => 'right' in one.dataset), 'green', '✓');
  $('told').className = `told ${right ? 'green' : 'red'}`;
  $('verdict').replaceChildren(...both(right ? { tr: 'Doğru.', en: 'Right.' } : { tr: 'Yanlış.', en: 'Not quite.' }));
  $('told').hidden = false;
}
$('choices').addEventListener('click', (e) => {
  const button = e.target.closest('button');
  if (button && !button.disabled) answer(button);
});

function shuffle(list) {
  for (let ix = list.length - 1; ix > 0; ix--) {
    const other = Math.floor(Math.random() * (ix + 1));
    [list[ix], list[other]] = [list[other], list[ix]];
  }
  return list;
}

function draw(q) {
  const since = q.since ? ` (${q.since}+)` : '';
  shown = q.id;
  $('sample-art').src = picture(road(chosen.track).art);
  $('sample-topic').replaceChildren(...both(q.topic));
  $('sample-code').hidden = !q.code;
  $('sample-code').firstElementChild.textContent = q.code ?? '';
  $('sample-text').replaceChildren(...both({ tr: q.text.tr + since, en: q.text.en + since }));
  $('choices').className = q.options.every((o) => Math.max(o.tr.length, o.en.length) <= SHORT) ? 'choices short' : 'choices';
  $('choices').replaceChildren(...shuffle(q.options.map((text, ix) => ({ text, right: ix === q.answer }))).map(({ text, right }, place) => {
    const button = make('button', { type: 'button' }, make('i', { className: LETTERS[place % LETTERS.length], textContent: String.fromCharCode(65 + place) }), make('span', {}, ...both(text)));
    if (right) button.dataset.right = '';
    return button;
  }));
  $('told').hidden = true;
  $('why').replaceChildren(...both(q.why));
}

let latest = 0;
async function ask() {
  const mine = ++latest;
  $('sample').className = `sample waiting ${road(chosen.track).color}`;
  $('sample-trouble').hidden = true;
  try {
    const found = await fetch(`/sample?${new URLSearchParams({ ...chosen, not: shown })}`);
    if (!found.ok) throw new Error(found.status);
    const q = await found.json();
    if (mine === latest) draw(q);
  } catch {
    if (mine === latest) $('sample-trouble').hidden = false;
  }
  if (mine === latest) $('sample').classList.remove('waiting');
}

for (const group of ['track', 'rank']) {
  $(`pick-${group}`).addEventListener('click', (e) => {
    const button = e.target.closest('button');
    if (!button) return;
    chosen[group] = button.value;
    for (const other of $(`pick-${group}`).children) other.setAttribute('aria-pressed', other === button);
    ask();
  });
}
$('another').addEventListener('click', ask);

const tracks = (await known) ?? usual;
for (const button of $('pick-track').children) button.hidden = !tracks.includes(button.value);
