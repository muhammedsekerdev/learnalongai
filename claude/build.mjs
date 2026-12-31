// Builds the rules (engine/) into hooks/learnalongai.wasm, and writes the logo to
// assets/logo.svg. Needs Rust with the wasm32-unknown-unknown target.
import { execFileSync } from 'node:child_process'
import { copyFileSync, mkdirSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

import { LOGO } from './hooks/logo.ts'

const here = dirname(fileURLToPath(import.meta.url))
const target = process.env.CARGO_TARGET_DIR ?? join(here, 'engine', 'target')
execFileSync('cargo', ['build', '--release', '--target', 'wasm32-unknown-unknown'], {
  cwd: join(here, 'engine'),
  stdio: 'inherit',
  // No paths of this computer in the file.
  env: { ...process.env, RUSTFLAGS: `--remap-path-prefix=${process.env.USERPROFILE ?? process.env.HOME}=~ --remap-path-prefix=${dirname(here)}=learnalongai` },
})
copyFileSync(join(target, 'wasm32-unknown-unknown', 'release', 'learnalongai_claude.wasm'), join(here, 'hooks', 'learnalongai.wasm'))

mkdirSync(join(here, 'assets'), { recursive: true })
writeFileSync(join(here, 'assets', 'logo.svg'), LOGO + '\n')
