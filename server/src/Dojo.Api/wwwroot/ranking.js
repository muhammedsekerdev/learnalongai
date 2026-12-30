const $ = (id) => document.getElementById(id);
const turkish = navigator.language.startsWith('tr');
const say = (tr, en) => (turkish ? tr : en);

const names = {
  dotnet: '.NET', laravel: 'PHP / Laravel', python: 'Python', go: 'Go', sql: 'SQL', backend: 'Backend',
  'software-architect': say('Yazılım Mimarı', 'Software Architect'),
};

if (turkish) {
  document.documentElement.lang = 'tr';
  document.title = 'Code Dojo sıralaması';
  $('about').textContent = 'Yapay zekâ kod yazarken öğrenen geliştiriciler. Soruları sunucu sorar, cevapları o denetler.';
  $('track-label').textContent = 'Roadmap';
  $('name').textContent = 'Geliştirici';
  $('score').textContent = 'Puan';
}

function row({ place, gitHubId, name, score }) {
  const tr = document.createElement('tr');
  const cell = (text, number) => {
    const td = tr.insertCell();
    td.textContent = text;
    if (number) td.className = 'number';
    return td;
  };
  cell(place, true);
  const link = Object.assign(document.createElement('a'), { href: `https://github.com/${encodeURIComponent(name)}`, textContent: name });
  const face = Object.assign(document.createElement('img'), { src: `https://avatars.githubusercontent.com/u/${gitHubId}?s=56`, alt: '' });
  cell('').append(face, link);
  cell(score.toLocaleString(), true);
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

$('track').append(new Option(say('Hepsi', 'All'), ''));
$('track').addEventListener('change', show);
show();
const tracks = await fetch('tracks').then((r) => (r.ok ? r.json() : [])).catch(() => []);
for (const id of tracks) $('track').append(new Option(names[id] ?? id, id));
