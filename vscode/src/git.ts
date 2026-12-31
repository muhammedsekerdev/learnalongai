// What VS Code's own Git extension knows about a file. Only the parts used
// here, from https://github.com/microsoft/vscode/blob/main/extensions/git/src/api/git.d.ts
import { readFile, stat } from 'node:fs/promises'
import { join, resolve } from 'node:path'
import * as vscode from 'vscode'

import type { Look } from './changes.ts'

type Repository = {
  readonly rootUri: vscode.Uri
  show(ref: string, path: string): Promise<string>
  /** Not in older versions. */
  checkIgnore?(paths: string[]): Promise<Set<string>>
}
type API = { getRepository(uri: vscode.Uri): Repository | null }
type GitExtension = { readonly enabled: boolean; getAPI(version: 1): API }

async function api(): Promise<API | undefined> {
  const git = vscode.extensions.getExtension<GitExtension>('vscode.git')
  if (!git) return undefined
  try {
    const { enabled, getAPI } = git.isActive ? git.exports : await git.activate()
    return enabled ? getAPI.call(git.exports, 1) : undefined
  } catch {
    return undefined
  }
}

/** The folder Git writes in: `.git`, or what that file names in a worktree. */
async function folderOf(root: string) {
  const at = join(root, '.git')
  if ((await stat(at)).isDirectory()) return at
  const named = /^gitdir:\s*(.+)$/m.exec(await readFile(at, 'utf8'))?.[1]
  return named ? resolve(root, named.trim()) : at
}

/** The files by the repository they're in. */
async function byRepository(files: string[]) {
  const git = await api()
  const found = new Map<Repository, string[]>()
  for (const file of files) {
    const repository = git?.getRepository(vscode.Uri.file(file))
    if (repository) found.set(repository, [...(found.get(repository) ?? []), file])
  }
  return found
}

export const gitLook: Pick<Look, 'committed' | 'ignored' | 'isGitBusy'> = {
  async committed(file) {
    const repository = (await api())?.getRepository(vscode.Uri.file(file))
    if (!repository) return undefined
    return repository.show('HEAD', file).catch(() => null)
  },
  async ignored(files) {
    const ignored = await Promise.all([...(await byRepository(files))].map(([repository, files]) => repository.checkIgnore?.(files).catch(() => new Set<string>()) ?? new Set<string>()))
    // Git may answer with other slashes or another case of the drive's letter.
    const all = new Set(ignored.flatMap(some => [...some]).map(path => vscode.Uri.file(path).toString()))
    return new Set(files.filter(file => all.has(vscode.Uri.file(file).toString())))
  },
  async isGitBusy(files) {
    const busy = await Promise.all([...(await byRepository(files)).keys()].map(async ({ rootUri }) => {
      try {
        const lock = await stat(join(await folderOf(rootUri.fsPath), 'index.lock'))
        // One left behind by a Git that crashed would hold it up for ever.
        return Date.now() - lock.mtimeMs < 5 * 60_000
      } catch {
        return false
      }
    }))
    return busy.includes(true)
  },
}
