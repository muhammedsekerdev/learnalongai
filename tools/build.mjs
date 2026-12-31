// Builds the downloadable packs from content/<pack>/*.quiz and refuses a pack
// with a broken question. `node tools/build.mjs [--links]`; --links also asks
// every documentation link whether it still answers.
//
// Levels: 1 first steps, 2 junior, 3 mid, 4 senior.
// Lines: q choice question, i interview question (written answer), w other
// written question, x coding exercise ("> input => output" are its tests,
// "/" ends a line).
import { createHash } from 'node:crypto';
import { mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const root = join(import.meta.dirname, '..');
const problems = [];

/** `Türkçe || English` */
function both(text, where) {
  const parts = text.split('||').map((s) => s.trim());
  if (parts.length !== 2 || !parts[0] || !parts[1]) {
    problems.push(`${where}: needs "Türkçe || English": ${text.slice(0, 80)}`);
    return { tr: parts[0] ?? '', en: parts[1] ?? '' };
  }
  return { tr: parts[0], en: parts[1] };
}

/** One branch file. See README.md for the format. */
export function parse(source, file, docs) {
  const topics = [];
  let topic, question;
  source.split(/\r?\n/).forEach((line, ix) => {
    const where = `${file}:${ix + 1}`;
    if (question && line.startsWith('|')) {
      question.code = (question.code === undefined ? '' : question.code + '\n') + line.slice(1).replace(/^ /, '');
      return;
    }
    line = line.trim();
    if (!line || line.startsWith('#')) return;
    const [, key, rest] = line.match(/^(\S+)\s*(.*)$/);
    if (key === '@topic') {
      const [id, tr, en] = rest.split('|').map((s) => s.trim());
      topic = { id, title: { tr, en }, match: [], docs: [], questions: [], where };
      question = undefined;
      topics.push(topic);
    } else if (!topic) problems.push(`${where}: before the first @topic`);
    else if (key === 'doc:') topic.docs.push(rest.startsWith('https://') ? rest : docs + rest);
    else if (key === 'match:') topic.match = rest.split(',').map((s) => s.trim()).filter(Boolean);
    else if (key === 'q' || key === 'w' || key === 'i' || key === 'x') {
      const [, level, text] = rest.match(/^([1-4])\s+(.*)$/) ?? [];
      if (!level) return problems.push(`${where}: needs a level from 1 to 4`);
      question = { kind: { q: 'choice', x: 'coding' }[key] ?? 'written', level: Number(level), text: both(text, where), where };
      if (key === 'i') question.interview = true;
      if (key === 'x') question.tests = [];
      if (key === 'q') question.options = [];
      else question.points = [];
      topic.questions.push(question);
    } else if (!question) problems.push(`${where}: before the first question`);
    else if (key === '*' || key === '-') {
      if (!question.options) return problems.push(`${where}: a written question has no options`);
      if (key === '*') {
        if (question.answer !== undefined) problems.push(`${where}: a second right answer`);
        question.answer = question.options.length;
      }
      question.options.push(both(rest, where));
    } else if (key === '+') {
      if (!question.points) return problems.push(`${where}: only written questions have points`);
      question.points.push(both(rest, where));
    } else if (key === '>') {
      const [input, output] = rest.split('=>').map((t) => t.trim().split(/\s*\/\s*/).join('\n'));
      if (!question.tests || !input || !output) return problems.push(`${where}: needs "input => output" in a coding exercise`);
      question.tests.push({ input, output });
    } else if (key === 'why:') question.why = both(rest, where);
    else if (key === 'since:') question.since = rest;
    else problems.push(`${where}: unknown line: ${line.slice(0, 60)}`);
  });
  return topics;
}

function check(topics, branch, seen) {
  for (const t of topics) {
    const at = t.where;
    if (!/^[a-z0-9-]+$/.test(t.id)) problems.push(`${at}: bad topic id ${t.id}`);
    if (seen.has(t.id)) problems.push(`${at}: topic ${t.id} is there twice`);
    seen.add(t.id);
    if (!t.title.tr || !t.title.en) problems.push(`${at}: needs a title in both languages`);
    if (!t.docs.length) problems.push(`${at}: needs a doc: link`);
    if (!t.match.length) problems.push(`${at}: needs match: words`);
    const choices = t.questions.filter((q) => q.kind === 'choice');
    // One for the first time and one for each of the six repeats (1 to 32 days apart), and one to spare.
    if (choices.length < 8) problems.push(`${at}: ${t.id} has ${choices.length} choice questions, needs 8`);
    // An interview climbs from junior to senior.
    for (const [level, name] of [[2, 'junior'], [3, 'mid'], [4, 'senior']])
      if (!t.questions.some((q) => q.interview && q.level === level)) problems.push(`${at}: ${t.id} needs a ${name} interview question (i ${level})`);
    for (const list of [choices, t.questions.filter((q) => q.interview)])
      list.forEach((q, ix) => ix && q.level < list[ix - 1].level && problems.push(`${q.where}: easier than the one before it`));
    if (!t.questions.some((q) => q.level === 1)) problems.push(`${at}: ${t.id} has nothing for beginners (level 1)`);
    const texts = new Set();
    for (const q of t.questions) {
      const key = q.text.en + (q.code ?? '');
      if (texts.has(key)) problems.push(`${q.where}: the same question twice`);
      texts.add(key);
      if (q.kind === 'coding' && q.tests.length < 3) problems.push(`${q.where}: needs 3 or more tests (>)`);
      if (q.kind !== 'choice') {
        if (q.points.length < 2) problems.push(`${q.where}: needs 2 or more points (+)`);
        continue;
      }
      if (q.answer === undefined) problems.push(`${q.where}: no right answer (*)`);
      if (q.options.length < 3) problems.push(`${q.where}: needs 3 or more options`);
      if (!q.why) problems.push(`${q.where}: needs why:`);
      for (const lang of ['tr', 'en'])
        if (new Set(q.options.map((o) => o[lang])).size !== q.options.length) problems.push(`${q.where}: two options are the same (${lang})`);
    }
  }
}

/** Ids come from the English text, so reordering keeps a user's progress. */
const questionId = (topic, q) => createHash('sha256').update(topic + '\n' + q.text.en + '\n' + (q.code ?? '')).digest('hex').slice(0, 10);

const links = new Set();
// Across packs: a user's progress is kept by topic id, whichever roadmap asked.
const seen = new Set();
const packOf = new Map();
const index = { format: 1, packs: [] };
mkdirSync(join(root, 'packs'), { recursive: true });
const packIds = readdirSync(join(root, 'content')).sort();
for (const dir of packIds) {
  const pack = JSON.parse(readFileSync(join(root, 'content', dir, 'pack.json'), 'utf8'));
  let topicCount = 0, questionCount = 0, longest = 0, choiceCount = 0;
  for (const id of pack.uses ?? []) if (!packIds.includes(id)) problems.push(`content/${dir}/pack.json: uses ${id}, which isn't there`);
  for (const branch of pack.branches) {
    const file = `content/${dir}/${branch.id}.quiz`;
    let source;
    try {
      source = readFileSync(join(root, file), 'utf8');
    } catch {
      problems.push(`${file}: missing`);
      continue;
    }
    const topics = parse(source, file, pack.docs);
    check(topics, branch, seen);
    const before = [longest, choiceCount];
    branch.topics = topics.map(({ where, questions, ...t }) => ({
      ...t,
      questions: questions.map(({ where, ...q }) => ({ id: questionId(t.id, q), ...q })),
    }));
    topicCount += topics.length;
    topics.forEach((t) => packOf.set(t.id, dir));
    for (const t of topics) {
      t.docs.forEach((d) => links.add(d));
      questionCount += t.questions.length;
      for (const q of t.questions) {
        if (!q.options || q.answer === undefined) continue;
        choiceCount++;
        const right = q.options[q.answer].tr.length;
        const next = Math.max(...q.options.filter((_, i) => i !== q.answer).map((o) => o.tr.length));
        if (right > next * 1.25 && right > next + 8) {
          longest++;
          if (process.argv.includes('--longest')) console.log(`${q.where} ${right} > ${next}`);
        }
      }
    }
    // Guessers go by the longest option.
    if (longest - before[0] > (choiceCount - before[1]) * 0.15) problems.push(`${file}: the right answer stands out by its length in ${longest - before[0]} of ${choiceCount - before[1]} (see --longest)`);
    console.log(`${branch.id}: ${topics.length} topics, ${topics.reduce((n, t) => n + t.questions.length, 0)} questions`);
  }
  const json = JSON.stringify(pack);
  writeFileSync(join(root, 'packs', `${pack.id}.json`), json);
  index.packs.push({ id: pack.id, version: pack.version, title: pack.title, target: pack.target, uses: pack.uses ?? [], checked: pack.checked, topics: topicCount, questions: questionCount, bytes: Buffer.byteLength(json), sha256: createHash('sha256').update(json).digest('hex') });
  // The right answer being the longest one is what guessers go by.
  console.log(`${pack.id}: ${topicCount} topics, ${questionCount} questions, ${Math.round(Buffer.byteLength(json) / 1024)} KB; the right answer stands out by its length in ${longest} of ${choiceCount}`);
}
// Roadmaps: which topics each rank asks for. A rank includes the ones before it.
const { ranks, tracks } = JSON.parse(readFileSync(join(root, 'tracks.json'), 'utf8'));
for (const track of tracks) {
  const mine = new Set();
  for (const rank of ranks.slice(0, 3))
    for (const id of track[rank.id]) {
      if (!seen.has(id)) problems.push(`tracks.json: ${track.id} ${rank.id}: there's no topic ${id}`);
      if (mine.has(id)) problems.push(`tracks.json: ${track.id} has ${id} twice`);
      mine.add(id);
    }
  for (const id of track.languages ?? []) if (!tracks.find((t) => t.id === id)?.language) problems.push(`tracks.json: ${track.id}: there's no roadmap ${id} with a language`);
  track.topics = mine.size;
  // Only these are downloaded: the packs its topics are in, and those of the language chosen. The first one asked about is first.
  track.packs = [...new Set(ranks.slice(0, 3).flatMap((r) => track[r.id].map((id) => packOf.get(id))))].filter(Boolean);
}
const used = new Set(tracks.flatMap((t) => ranks.slice(0, 3).flatMap((r) => t[r.id])));
for (const id of seen) if (!used.has(id)) problems.push(`tracks.json: no roadmap has the topic ${id}`);
index.ranks = ranks;
index.tracks = tracks;
writeFileSync(join(root, 'packs', 'index.json'), JSON.stringify(index, null, 2) + '\n');

if (process.argv.includes('--links')) {
  const queue = [...links];
  await Promise.all(Array.from({ length: 10 }, async () => {
    for (let url; (url = queue.pop()); ) {
      const ok = await fetch(url, { signal: AbortSignal.timeout(20000) }).then((r) => r.ok, () => false);
      if (!ok) problems.push(`link doesn't answer: ${url}`);
    }
  }));
  console.log(`${links.size} links asked`);
}
problems.forEach((p) => console.error(p));
if (problems.length) {
  console.error(`${problems.length} problems`);
  process.exit(1);
}
