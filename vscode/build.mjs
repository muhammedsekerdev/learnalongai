// Builds the extension into dist/. The rules are the Claude plugin's
// WebAssembly as it is: ../claude/build.mjs makes it from ../claude/engine.
import { copyFileSync, mkdirSync, rmSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

import { build } from 'esbuild'

const here = dirname(fileURLToPath(import.meta.url))
const at = name => join(here, name)
rmSync(at('dist'), { recursive: true, force: true })
mkdirSync(at('dist'), { recursive: true })
copyFileSync(at('../claude/hooks/learnalongai.wasm'), at('dist/learnalongai.wasm'))

const common = { bundle: true, minify: true, legalComments: 'none', logLevel: 'warning', absWorkingDir: here }
await Promise.all([
  build({ ...common, entryPoints: ['src/extension.ts'], outfile: 'dist/extension.cjs', platform: 'node', format: 'cjs', target: 'node22', external: ['vscode'] }),
  build({ ...common, entryPoints: ['src/view/main.ts'], outfile: 'dist/view.js', platform: 'browser', format: 'iife', target: 'chrome130' }),
  build({ ...common, entryPoints: ['src/view/view.css'], outfile: 'dist/view.css', target: 'chrome130' }),
])
