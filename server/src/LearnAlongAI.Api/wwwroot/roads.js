// What the pages' scripts share: the language, and the roadmaps with their
// colors, as in the editors' panel.
export const language = () => document.documentElement.lang;
export const say = (tr, en) => (language() === 'tr' ? tr : en);

export const make = (tag, props = {}, ...children) => {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children);
  return node;
};
export const picture = (name) => `/art/${name}.svg`;
export const get = (path) => fetch(path).then((r) => (r.ok ? r.json() : null)).catch(() => null);

/** '' is all of them. */
const roads = {
  '': { color: 'orange', art: 'all', name: () => say('Hepsi', 'All'), title: () => say("Bütün roadmap'ler", 'All roadmaps') },
  dotnet: { color: 'violet', name: () => '.NET', title: () => '.NET Developer' },
  laravel: { color: 'coral', name: () => 'PHP Laravel', title: () => 'PHP Laravel Developer' },
  python: { color: 'yellow', name: () => 'Python', title: () => 'Python Developer' },
  go: { color: 'cyan', name: () => 'Go', title: () => 'Go Developer' },
  sql: { color: 'blue', name: () => 'SQL', title: () => say('SQL Uzmanı', 'SQL Specialist') },
  'software-architect': { color: 'green', name: () => say('Yazılım Mimarı', 'Software Architect') },
  backend: { color: 'pink', name: () => 'Backend', title: () => 'Backend Developer' },
};
export const road = (id) => ({ color: 'silver', art: Object.hasOwn(roads, id) ? id : 'other', name: () => id, ...(Object.hasOwn(roads, id) ? roads[id] : {}) });

/** Those drawn above, until the server says which there are. */
export const usual = Object.keys(roads).slice(1);
export const known = get('/tracks').then((tracks) => (tracks?.length ? tracks : null));
