const $ = (id) => document.getElementById(id);
const say = (tr, en) => (document.documentElement.lang === 'tr' ? tr : en);

const names = () => ({
  '': say('Hepsi', 'All'), dotnet: '.NET', laravel: 'PHP / Laravel', python: 'Python', go: 'Go', sql: 'SQL', backend: 'Backend',
  'software-architect': say('Yazılım Mimarı', 'Software Architect'),
});

function row({ place, gitHubId, name, score }) {
  const tr = document.createElement('tr');
  const cell = (text, number) => {
    const td = tr.insertCell();
    td.textContent = text;
    if (number) td.className = 'number';
    return td;
  };
  const badge = document.createElement('span');
  badge.textContent = place;
  // The first three have a color, also when two share a place.
  const color = { 1: 'gold', 2: 'silver', 3: 'bronze' }[place];
  if (color) badge.className = color;
  const first = cell('');
  first.className = 'place';
  first.append(badge);
  const link = Object.assign(document.createElement('a'), { href: `https://github.com/${encodeURIComponent(name)}`, textContent: name });
  const face = Object.assign(document.createElement('img'), { src: `https://avatars.githubusercontent.com/u/${gitHubId}?s=56`, alt: '' });
  cell('').append(face, link);
  cell(score.toLocaleString(document.documentElement.lang), true);
  return tr;
}

let latest = 0;
async function show() {
  const mine = ++latest;
  const track = $('track').value;
  try {
    const answer = await fetch(track ? `ranking?track=${encodeURIComponent(track)}` : 'ranking');
    if (!answer.ok) throw new Error(answer.status);
    const best = await answer.json();
    if (mine !== latest) return;
    $('rows').replaceChildren(...best.map(row));
    $('note').textContent = best.length ? '' : say('Burada henüz kimse yok.', 'Nobody is here yet.');
  } catch {
    if (mine === latest) $('note').textContent = say('Sıralama şu an açılamıyor.', "The ranking can't be shown right now.");
  }
}

let tracks = [];
function list() {
  const chosen = $('track').value;
  const named = names();
  $('track').replaceChildren(...['', ...tracks].map((id) => new Option(named[id] ?? id, id)));
  $('track').value = chosen;
}

$('track').addEventListener('change', show);
document.addEventListener('language', () => { list(); show(); });
list();
show();
tracks = await fetch('tracks').then((r) => (r.ok ? r.json() : [])).catch(() => []);
list();
