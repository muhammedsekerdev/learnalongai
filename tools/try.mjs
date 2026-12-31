// Runs the Kuana built in ../kuana-editor with this extension, apart from the
// Kuana you use: its settings and your progress are in .try/ here. Packs
// come from the server, or with --local from packs/, served on this computer
// until Kuana closes.
import { spawn } from 'node:child_process';
import { copyFileSync, cpSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const PORT = 8124;
const root = dirname(dirname(fileURLToPath(import.meta.url)));
// KUANA_EXE: another build of it.
const local = process.argv.includes('--local');
const source = `http://127.0.0.1:${PORT}`;
const kuana = process.env.KUANA_EXE || join(root, '..', 'kuana-editor', 'target', 'debug', 'kuana.exe');
// Its id and its crate's name, wherever they stand now.
const own = (file, key) => new RegExp(`^${key} = "([^"]+)"`, 'm').exec(readFileSync(join(root, 'extension', file), 'utf8'))[1];
const id = own('extension.toml', 'id');
const wasm = join(root, 'extension', 'target', 'wasm32-wasip2', 'release', `${own('Cargo.toml', 'name').replaceAll('-', '_')}.wasm`);
for (const file of [kuana, wasm]) {
  if (!existsSync(file)) {
    console.error(`${file} isn't built yet (see README.md)`);
    process.exit(1);
  }
}

// Only once no other window of it is open.
function prepare() {
  const config = join(root, '.try', 'kuana');
  // What was learned under its old name comes along; the old files stay.
  const work = (name) => join(config, 'extensions', 'work', name);
  if (existsSync(work('kuana-dojo')) && !existsSync(work(id))) cpSync(work('kuana-dojo'), work(id), { recursive: true });
  if (id !== 'kuana-dojo') rmSync(join(config, 'extensions', 'kuana-dojo'), { recursive: true, force: true });
  const extension = join(config, 'extensions', id);
  mkdirSync(extension, { recursive: true });
  copyFileSync(join(root, 'extension', 'extension.toml'), join(extension, 'extension.toml'));
  copyFileSync(wasm, join(extension, 'kuana.wasm'));
  const settings = join(config, 'settings.json');
  const kept = existsSync(settings) ? JSON.parse(readFileSync(settings, 'utf8')) : { auto_update: false };
  const before = JSON.stringify(kept);
  const chosen = ((kept.extensions ??= {})[id] ??= {});
  if (local) chosen.source = source;
  else if (chosen.source === source) delete chosen.source;
  if (!existsSync(settings) || JSON.stringify(kept) !== before) writeFileSync(settings, JSON.stringify(kept, null, 2) + '\n');
}

const server = createServer((request, reply) => {
  const name = /^\/([a-z-]+\.json)$/.exec(request.url)?.[1];
  const file = name && join(root, 'packs', name);
  if (!file || !existsSync(file)) return reply.writeHead(404).end();
  reply.writeHead(200, { 'Content-Type': 'application/json' }).end(readFileSync(file));
});
server.on('error', (error) => {
  console.error(error.code === 'EADDRINUSE' ? 'Already open (port ' + PORT + ' is in use)' : error.message);
  process.exit(1);
});
server.listen(PORT, '127.0.0.1', () => {
  prepare();
  const app = spawn(kuana, process.argv.slice(2).filter((a) => a !== '--local'), { env: { ...process.env, APPDATA: join(root, '.try') }, stdio: 'inherit' });
  app.on('exit', (code) => process.exit(code ?? 0));
});
