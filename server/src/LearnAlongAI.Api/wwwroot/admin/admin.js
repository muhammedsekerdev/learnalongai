// The panel: reports, questions, words and points. Texts are only ever put in
// as text, never as HTML: reports come from anyone.
const $ = (id) => document.getElementById(id);
const turkish = () => document.documentElement.lang === 'tr';
const say = (tr, en) => (turkish() ? tr : en);
const mine = (both) => both?.[document.documentElement.lang] ?? '';

/** h('p.dim', { onclick }, 'text', child…) */
function h(tag, ...rest) {
  const [name, ...classes] = tag.split('.');
  const node = document.createElement(name);
  if (classes.length) node.className = classes.join(' ');
  if (rest[0]?.constructor === Object) {
    for (const [key, value] of Object.entries(rest.shift())) {
      if (key.startsWith('on')) node.addEventListener(key.slice(2), value);
      else if (key in node && key !== 'list') node[key] = value;
      else if (value !== undefined && value !== null) node.setAttribute(key, value);
    }
  }
  node.append(...rest.flat().filter((child) => child !== null && child !== undefined && child !== false));
  return node;
}

let quiet;
function toast(text) {
  $('toast').textContent = text;
  clearTimeout(quiet);
  quiet = setTimeout(() => ($('toast').textContent = ''), 5000);
}

class Failed extends Error {
  constructor(status, body) {
    super(`HTTP ${status}`);
    Object.assign(this, { status, body });
  }
}

async function api(path, method = 'GET', body) {
  const answer = await fetch(`/admin/api/${path}`, {
    method,
    headers: body === undefined ? {} : { 'Content-Type': 'application/json' },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const text = await answer.text();
  let json;
  try { json = text ? JSON.parse(text) : undefined; } catch { /* a page of a proxy */ }
  if (!answer.ok) throw new Failed(answer.status, json);
  return json;
}

const problems = {
  level: () => say('Seviye 1 ile 4 arasında olmalı.', 'The level must be from 1 to 4.'),
  text: () => say('Soru iki dilde de yazılmalı.', 'The question needs both languages.'),
  code: () => say('Kod çok uzun.', 'The code is too long.'),
  options: () => say('3 ile 6 arasında seçenek olmalı, hepsi iki dilde.', 'It needs 3 to 6 options, all in both languages.'),
  'options-same': (body) => say('İki seçenek aynı okunuyor', 'Two options would read the same') + (body.clashes ? `: ${body.clashes.slice(0, 5).join(', ')}` : '.'),
  answer: () => say('Doğru seçeneği işaretle.', 'Mark the right option.'),
  why: () => say('Açıklama iki dilde de yazılmalı.', 'The explanation needs both languages.'),
  points: () => say('En az 2 beklenen nokta olmalı, hepsi iki dilde.', 'It needs 2 or more expected points, all in both languages.'),
  times: () => say('Katsayı 1 ile 20 arasında olmalı.', 'The multiplier must be from 1 to 20.'),
  term: () => say('Kelimeyi ve karşılığını yaz (en çok 100 harf).', 'Write the word and what it becomes (100 letters at most).'),
};

/** Runs what a button does: once at a time, and says what went wrong. */
async function run(button, work) {
  if (button) button.disabled = true;
  try {
    return await work();
  } catch (e) {
    if (e instanceof Failed && e.status === 401) return signIn();
    toast(problems[e.body?.problem]?.(e.body) ?? say(`Olmadı: ${e.message}`, `That didn't work: ${e.message}`));
  } finally {
    if (button) button.disabled = false;
  }
}

const button = (label, work, kind = 'button.small') => {
  const made = h(kind, { type: 'button', onclick: () => run(made, work) }, label);
  return made;
};

// ---- Frame ----

let overview;
const topicOf = (id) => overview.topics.find((t) => t.id === id);
const tabs = {
  reports: { label: () => `${say('Şikayetler', 'Reports')}${overview.openReports ? ` (${overview.openReports})` : ''}`, show: reports },
  questions: { label: () => say('Sorular', 'Questions'), show: questions },
  words: { label: () => say('Kelimeler', 'Words'), show: words },
  points: { label: () => say('Puanlar', 'Points'), show: points },
};

const refresh = async () => { overview = await api('overview'); frame(); };
const tab = () => (tabs[location.hash.slice(1)] ? location.hash.slice(1) : 'reports');

function frame() {
  $('tabs').replaceChildren(...Object.entries(tabs).map(([id, t]) =>
    h('button', { type: 'button', 'aria-current': id === tab() ? 'page' : null, onclick: () => (location.hash === `#${id}` ? show() : (location.hash = id)) }, t.label())));
  $('sign-out').textContent = say('Çıkış', 'Sign out');
  $('sign-out').hidden = false;
}

function show() {
  if (!overview) return signIn();
  frame();
  return run(null, tabs[tab()].show);
}

function signIn() {
  overview = undefined;
  $('tabs').replaceChildren();
  $('sign-out').hidden = true;
  $('page').replaceChildren(
    h('h1', say('Yönetim paneli', 'Admin panel')),
    h('p', say('Bu panel yalnızca LearnAlongAI\'ın sahibine açık.', "This panel is only for LearnAlongAI's owner.")),
    h('p', h('a.button.first', { href: '/admin/sign-in' }, say('GitHub ile gir', 'Sign in with GitHub'))));
}

const page = (...nodes) => $('page').replaceChildren(...nodes.flat());

// ---- Reports ----

let closed = false;
async function reports() {
  const list = await api(`reports?closed=${closed}`);
  page(
    h('h1', say('Şikayetler', 'Reports')),
    h('div.filters', h('label', h('input', { type: 'checkbox', checked: closed, onchange: (e) => { closed = e.target.checked; show(); } }), say('Kapatılanları göster', 'Show closed ones'))),
    list.length ? list.map(report) : h('p.dim', say('Bekleyen şikayet yok.', 'No reports are waiting.')));
}

function report(r) {
  const made = h('div.card',
    h('p.dim', [new Date(r.sentAt).toLocaleString(document.documentElement.lang), r.player ? `@${r.player}` : say('adsız', 'no name'), r.language === 'tr' ? 'Türkçe' : 'English'].join(' · ')),
    h('p.quote', r.note),
    r.question ? summary(r.question) : h('p.dim', say('Bu soru artık yok.', 'This question is gone.')),
    h('div.row',
      r.question && button(say('Soruyu düzelt', 'Fix the question'), () => { if (!made.nextElementSibling?.matches('.editor')) made.after(editor(r.question, show)); }, 'button.main'),
      !r.closedAt && button(say('Kapat, soru doğru', 'Close, the question is right'), async () => {
        await api(`reports/${r.id}/closed`, 'PUT');
        await refresh();
        await reports();
      })));
  return made;
}

// ---- Questions ----

const filter = { text: '', topic: '', state: '', page: 0 };
async function questions() {
  const results = h('div');
  const search = async () => {
    const asked = new URLSearchParams(Object.entries(filter).filter(([, v]) => v !== '')).toString();
    const found = await api(`questions?${asked}`);
    const pages = Math.ceil(found.total / found.pageSize);
    results.replaceChildren(
      h('p.dim', say(`${found.total.toLocaleString('tr')} soru`, `${found.total.toLocaleString('en')} questions`)),
      ...found.questions.map(question),
      pages > 1 ? h('div.row',
        h('button.small', { type: 'button', disabled: filter.page === 0, onclick: () => turn(-1) }, say('Önceki', 'Previous')),
        h('span.dim', `${filter.page + 1} / ${pages}`),
        h('button.small', { type: 'button', disabled: filter.page + 1 >= pages, onclick: () => turn(1) }, say('Sonraki', 'Next'))) : '');
  };
  const turn = (by) => { filter.page += by; run(null, search).then(() => scrollTo(0, 0)); };
  const change = (key) => (e) => { filter[key] = e.target.value; filter.page = 0; run(null, search); };
  const topics = [...overview.topics].sort((a, b) => mine(a.title).localeCompare(mine(b.title), document.documentElement.lang));
  const select = (key, options) => {
    const made = h('select', { onchange: change(key), 'aria-label': key }, options.map(([value, label]) => new Option(label, value)));
    made.value = filter[key];
    return made;
  };
  page(
    h('h1', say('Sorular', 'Questions')),
    h('p.dim', say('Kaydettiğin değişiklik, editörler soruları güncellediğinde herkese gider.', 'What you save reaches everyone when their editors update the questions.')),
    h('div.filters',
      h('input', { type: 'search', value: filter.text, placeholder: say('Soruda, seçenekte veya açıklamada ara', 'Search in questions, options and explanations'), onchange: change('text') }),
      select('topic', [['', say('Bütün konular', 'All topics')], ...topics.map((t) => [t.id, `${mine(t.title)} (${t.packId})`])]),
      select('state', [['', say('Hepsi', 'All')], ['Reported', say('Şikayet edilen', 'Reported')], ['Edited', say('Düzenlenen', 'Edited')], ['Hidden', say('Gizlenen', 'Hidden')], ['Gone', say('Paketten kalkan', 'Not in the packs')]])),
    results);
  await search();
}

function summary(q) {
  const c = q.current;
  const topic = topicOf(q.topicId);
  return h('div',
    h('p.dim', `${topic ? mine(topic.title) : q.topicId} · ${say('seviye', 'level')} ${c.level} · ${q.id}`),
    h('p', h('strong', mine(c.text))),
    c.code && h('pre', c.code),
    c.options && h('p', c.options.map((o, ix) => h('span.tag' + (ix === c.answer ? '.good' : ''), `${ix === c.answer ? '✓ ' : ''}${mine(o)}`)).flatMap((o) => [o, ' '])));
}

function question(q) {
  const made = h('div.card',
    summary(q),
    h('div.row',
      button(say('Düzenle', 'Edit'), () => { made.replaceWith(editor(q, show, () => question(q))); }),
      q.reports > 0 && h('span.tag.bad', say(`${q.reports} şikayet`, `${q.reports} reports`)),
      q.edited && h('span.tag', say('düzenlendi', 'edited')),
      q.hidden && h('span.tag.bad', say('gizli', 'hidden')),
      q.gone && h('span.tag', say('paketten kalktı', 'not in the packs'))));
  return made;
}

/** The form of a question. `back` makes what stands in its place when it's closed. */
function editor(q, saved, back) {
  const c = structuredClone(q.current);
  const area = (object, key, extra = {}) => h(`textarea${extra.mono ? '.mono' : ''}`, { value: object[key] ?? '', rows: extra.rows ?? 1, 'aria-label': extra.label ?? key, oninput: (e) => (object[key] = e.target.value) });
  const pair = (both, label) => h('div.field', h('span', `${label} · Türkçe / English`), h('div.pair', area(both, 'tr'), area(both, 'en')));

  const list = h('div');
  const rows = c.options ?? c.points;
  const draw = () => list.replaceChildren(
    ...rows.map((row, ix) => h('div.option',
      c.options
        ? h('input', { type: 'radio', name: `answer-${q.id}`, checked: ix === c.answer, title: say('Doğru cevap', 'The right answer'), onchange: () => (c.answer = ix) })
        : h('span.dim', `${ix + 1}`),
      area(row, 'tr'), area(row, 'en'),
      h('button.small', { type: 'button', title: say('Sil', 'Remove'), onclick: () => {
        rows.splice(ix, 1);
        if (c.options && ix === c.answer) c.answer = undefined;
        else if (c.options && ix < c.answer) c.answer--;
        draw();
      } }, '×'))),
    h('button.small', { type: 'button', onclick: () => { rows.push({ tr: '', en: '' }); draw(); } }, c.options ? say('Seçenek ekle', 'Add an option') : say('Nokta ekle', 'Add a point')));
  draw();

  const level = h('select', { onchange: (e) => (c.level = Number(e.target.value)) },
    [say('1 · ilk adımlar', '1 · first steps'), '2 · junior', '3 · middle', '4 · senior'].map((label, ix) => new Option(label, ix + 1)));
  level.value = c.level;
  const hidden = h('input', { type: 'checkbox', checked: q.hidden });
  const close = h('input', { type: 'checkbox', checked: true });
  const done = async (text) => { toast(text); await refresh(); await saved(); };

  const form = h('div.card.editor',
    h('p.dim', `${q.topicId} · ${q.id}`),
    pair(c.text, say('Soru', 'Question')),
    h('div.field', h('span', say('Kod (isteğe bağlı)', 'Code (optional)')), area(c, 'code', { mono: true, label: say('Kod', 'Code') })),
    h('div.field', h('span', c.options ? say('Seçenekler, doğru olanı işaretle', 'Options, mark the right one') : say('Cevapta beklenen noktalar', 'Points the answer should make')), list),
    c.options && pair((c.why ??= { tr: '', en: '' }), say('Açıklama', 'Explanation')),
    h('div.row', h('label', say('Seviye ', 'Level '), level), h('label', hidden, ' ', say('Kimseye sorma (gizle)', 'Ask nobody (hide)')),
      h('label', close, ' ', say('Şikayetlerini kapat', 'Close its reports'))),
    q.original && h('details', h('summary', say('Paketteki hali', 'As in the packs')), summary({ ...q, current: q.original })),
    h('div.row.field',
      button(say('Kaydet', 'Save'), async () => {
        await api(`questions/${q.id}`, 'PUT', { edit: { level: c.level, text: c.text, code: c.code || null, options: c.options, answer: c.answer, why: c.why, points: c.points, hidden: hidden.checked }, closeReports: close.checked });
        await done(say('Kaydedildi.', 'Saved.'));
      }, 'button.main'),
      button(say('Vazgeç', 'Cancel'), () => { back ? form.replaceWith(back()) : form.remove(); }),
      (q.edited || q.hidden) && button(say('Paketteki haline döndür', 'Go back to the packs'), async () => {
        await api(`questions/${q.id}/edit`, 'DELETE');
        await done(say('Eski haline döndü.', "It's as it was."));
      })));
  return form;
}

// ---- Words ----

const wordFilter = { language: undefined, search: '', singles: true, pairs: true };
async function words() {
  wordFilter.language ??= document.documentElement.lang;
  const { language } = wordFilter;
  const terms = await api('terms');
  const own = terms.filter((t) => t.language === language);
  const list = h('div.words');
  const side = h('div');

  const choose = (from, term) => {
    for (const row of list.children) row.setAttribute?.('aria-pressed', row.dataset?.word === from);
    side.replaceChildren(termForm(language, from, term));
    if (innerWidth < 720) side.scrollIntoView({ behavior: 'smooth' });
  };
  const load = async () => {
    const found = await api(`words?${new URLSearchParams({ language, search: wordFilter.search, singles: wordFilter.singles, pairs: wordFilter.pairs })}`);
    list.replaceChildren(...found.map(({ word, count }) => {
      const term = own.find((t) => t.from === word);
      return h('button', { type: 'button', 'data-word': word, onclick: () => choose(word, term) },
        h('span', word, term && h('strong', ` → ${term.to}`)), h('span.dim', count.toLocaleString(document.documentElement.lang)));
    }));
    if (!found.length) list.replaceChildren(h('p.dim', say('Böyle bir kelime yok.', 'No such word.')));
  };
  const languages = h('select', { onchange: (e) => { wordFilter.language = e.target.value; show(); } }, new Option(say('Türkçe sorular', 'Turkish questions'), 'tr'), new Option(say('İngilizce sorular', 'English questions'), 'en'));
  languages.value = language;
  const check = (key, label) => h('label', h('input', { type: 'checkbox', checked: wordFilter[key], onchange: (e) => { wordFilter[key] = e.target.checked; run(null, load); } }), label);

  side.replaceChildren(...[
    h('h2', say('Değiştirdiklerin', 'What you changed')),
    own.length ? own.map((t) => h('div.row.card', h('span.text', `${t.from} → `, h('strong', t.to)), button(say('Düzenle', 'Edit'), () => choose(t.from, t)))) : h('p.dim', say('Henüz yok. Soldan bir kelime seç.', 'Nothing yet. Choose a word on the left.')),
  ].flat());
  page(
    h('h1', say('Kelimeler', 'Words')),
    h('p.dim', say('Sorularda en çok geçen kelimeler ve yan yana kelime ikilileri. Birine karşılık yazarsan o dildeki bütün sorularda öyle görünür; kod değişmez.', 'The words and pairs of words used most. What you write for one shows in all questions of that language; code stays.')),
    h('div.filters', languages,
      h('input', { type: 'search', value: wordFilter.search, placeholder: say('Kelime ara', 'Search a word'), onchange: (e) => { wordFilter.search = e.target.value; run(null, load); } }),
      check('singles', say('Tek kelime', 'Single words')), check('pairs', say('İkili kelime', 'Pairs'))),
    h('div.two', list, side));
  await load();
}

function termForm(language, from, term) {
  const word = h('input', { type: 'text', value: from, disabled: !!term, maxLength: 100 });
  const to = h('input', { type: 'text', value: term?.to ?? '', maxLength: 100, placeholder: 'Value Type' });
  const endings = h('input', { type: 'checkbox', checked: term?.endings ?? true });
  const reading = h('input', { type: 'text', value: term?.reading ?? '', maxLength: 100, placeholder: 'tayp' });
  const preview = h('div');
  const body = () => ({ language, from: word.value, to: to.value, endings: endings.checked, reading: reading.value || null });
  const save = button(say('Kaydet', 'Save'), async () => {
    await api('terms', 'PUT', body());
    toast(say('Kaydedildi. Sorular bir sonraki güncellemede böyle görünecek.', 'Saved. Questions show it after the next update.'));
    await words();
  }, 'button.main');
  // Saved only as it was seen.
  save.disabled = true;
  for (const input of [word, to, reading, endings]) input.addEventListener('input', () => { save.disabled = true; preview.replaceChildren(); });

  const look = button(say('Önizle', 'Preview'), async () => {
    const p = await api('terms/preview', 'POST', body());
    preview.replaceChildren(
      h('p', say(`${p.questions} soruda ${p.places} yer değişecek.`, `${p.places} places in ${p.questions} questions will change.`)),
      p.clashes.length ? h('p.quote', say('Böyle kaydedilemez: şu sorularda iki seçenek aynı okunurdu: ', "It can't be saved: two options would read the same in: ") + p.clashes.slice(0, 10).join(', ')) : '',
      ...p.samples.flatMap((s) => [h('p.before', s.before), h('p.after', s.after)]));
    save.disabled = p.clashes.length > 0 || p.places === 0;
  });
  return h('div.card',
    h('div.field', h('span', say('Kelime', 'Word')), word),
    h('div.field', h('span', say('Şöyle görünsün', 'Show it as')), to),
    language === 'tr' && h('div.field', h('span', say('Türkçe okunuşu, ekler buna göre seçilir (isteğe bağlı)', 'How it is read in Turkish, for its endings (optional)')), reading),
    h('p', h('label', endings, ' ', language === 'tr' ? say('Ek almış halleri de ("değer tipinde" → "Value Type\'ta")', 'With Turkish endings too ("değer tipinde" → "Value Type\'ta")') : say('Çoğul halleri de ("value types")', 'Plurals too ("value types")'))),
    h('div.row', look, save, term && button(say('Karşılığı kaldır', 'Remove it'), async () => {
      await api(`terms/${term.id}`, 'DELETE');
      toast(say('Kaldırıldı.', 'Removed.'));
      await words();
    })),
    preview);
}

// ---- Points ----

let pointsSearch = '';
function points() {
  const rows = h('tbody');
  const draw = () => {
    const wanted = pointsSearch.toLocaleLowerCase('tr');
    rows.replaceChildren(...overview.topics
      .filter((t) => `${t.title.tr} ${t.title.en} ${t.id} ${t.packId}`.toLocaleLowerCase('tr').includes(wanted))
      .map((t) => {
        const times = h('input', { type: 'number', min: 1, max: 20, value: t.times, 'aria-label': say('Katsayı', 'Multiplier') });
        const set = async (value) => {
          await api(`topics/${encodeURIComponent(t.id)}/times`, 'PUT', { times: value });
          toast(say(`${mine(t.title)}: herkesin puanı yeniden hesaplandı.`, `${mine(t.title)}: everyone's points were counted again.`));
          await refresh();
          draw();
        };
        const save = button(say('Kaydet', 'Save'), () => set(Number(times.value)));
        save.disabled = true;
        times.addEventListener('input', () => (save.disabled = !times.value || Number(times.value) === t.times));
        return h('tr', h('td', mine(t.title), h('div.dim', t.packId)), h('td.number', `${t.questions}`), h('td.number', `${64 * t.times}`),
          h('td', h('div.row', times, save, t.times !== t.rankTimes && button(say(`Varsayılan (${t.rankTimes})`, `Default (${t.rankTimes})`), () => set(null)))));
      }));
  };
  page(
    h('h1', say('Puanlar', 'Points')),
    h('p.dim', say('Puan konudan gelir: ilk doğru cevap 1, sonraki tekrarlar 2, 4, 8 … 64. Bu sayı konunun katsayısıyla çarpılır (Junior 1, Middle 2, Senior 4). Katsayıyı değiştirirsen sıralamadaki puanlar hemen yeniden hesaplanır.',
      "Points come from topics: 1 for the first right answer, then 2, 4, 8 … 64 with the repeats, times the topic's multiplier (Junior 1, Middle 2, Senior 4). When you change it, the ranking is counted again at once.")),
    h('div.filters', h('input', { type: 'search', value: pointsSearch, placeholder: say('Konu ara', 'Search a topic'), oninput: (e) => { pointsSearch = e.target.value; draw(); } })),
    h('table', h('thead', h('tr', h('th', say('Konu', 'Topic')), h('th.number', say('Soru', 'Questions')), h('th.number', say('En çok puan', 'Most points')), h('th', say('Katsayı', 'Multiplier')))), rows));
  draw();
}

// ---- Start ----

$('sign-out').addEventListener('click', () => run($('sign-out'), async () => { await api('sign-out', 'PUT'); signIn(); }));
addEventListener('hashchange', show);
document.addEventListener('language', show);
await run(null, refresh);
if (overview) show();
