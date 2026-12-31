// Which files were just written, and what in them is new. VS Code doesn't tell
// who wrote: an agent, the user or a program. So this goes by how it looks:
// what Git brought back, what Git ignores and many files at once aren't
// someone's new code.
import type { Change } from './types.ts'

/** What the collector asks about files; extension.ts answers with VS Code and its Git. */
export type Look = {
  /** From the project's folder on. */
  pathOf(file: string): string
  /** The project's folder. */
  rootOf(file: string): string
  isPrivate(path: string, root: string): boolean
  /** Null: gone, too long, or not a text. */
  read(file: string): Promise<string | null>
  /** The file in the last commit. Null: not in it; undefined: no Git here. */
  committed(file: string): Promise<string | null | undefined>
  /** Those of them Git ignores. */
  ignored(files: string[]): Promise<Set<string>>
  /** Git is in the middle of writing. */
  isGitBusy(files: string[]): Promise<boolean>
}

/** A change is looked at once nothing was written for this long. */
const QUIET = 1_500
/** Something that never stops writing doesn't hold the others up for longer. */
const LONGEST = 10_000
/** More files than this at once is a program's work: a branch, an install, a rename everywhere. */
export const BULK = 20
/** A file that lost and got more lines than this was written over by a program; to compare the two would also hold VS Code up for seconds. */
export const REWRITTEN = 1_000
/** Files whose last text is remembered. */
const MOST = 300

const FOLDERS = /(^|[\\/])(\.git|\.hg|\.svn|\.vs|\.idea|node_modules|bower_components|vendor|obj|\.?venv|__pycache__)[\\/]/i
/** Built things, where no Git says what's ignored. */
const BUILT = /(^|[\\/])(bin|build|dist|out|target)[\\/]/i
const LOCKS = /(^|[\\/])(package-lock\.json|npm-shrinkwrap\.json|pnpm-lock\.yaml|go\.sum|[^\\/]+\.lock|packages\.lock\.json)$/i

/** Git on Windows writes other line ends than it keeps. */
export const plain = (text: string) => text.replace(/^\uFEFF/, '').replace(/\r\n?/g, '\n')

const isRewritten = (old: string, text: string) => {
  const [before, after] = [old.split('\n'), text.split('\n')]
  const more = (lines: string[], others: Set<string>) => lines.filter(line => !others.has(line)).length > REWRITTEN
  return more(before, new Set(after)) && more(after, new Set(before))
}

export class Changes {
  #look: Look
  #found: (changes: Change[]) => void
  #fail: (error: unknown) => void
  /** Counts only, no names: it goes to a file. */
  #log: (line: string) => void
  #quiet: number
  /** Each with whether it began to exist just now. */
  #touched = new Map<string, boolean>()
  #since = 0
  #timer: NodeJS.Timeout | undefined
  #isLooking = false
  /** What each file said when last looked at, the latest last. */
  #seen = new Map<string, string>()

  /** `found` gets the files with something new, the last written first. */
  constructor(look: Look, found: (changes: Change[]) => void, fail: (error: unknown) => void, log: (line: string) => void, quiet = QUIET) {
    this.#look = look
    this.#found = found
    this.#fail = fail
    this.#log = log
    this.#quiet = quiet
  }

  touched(file: string, isNew: boolean) {
    const path = this.#look.pathOf(file)
    if (FOLDERS.test(path) || LOCKS.test(path)) return
    const wasNew = this.#touched.get(file) ?? false
    this.#touched.delete(file)
    this.#touched.set(file, wasNew || isNew)
    this.#since ||= Date.now()
    this.#wait()
  }

  dispose() {
    clearTimeout(this.#timer)
    this.#touched.clear()
    this.#seen.clear()
  }

  #wait() {
    if (this.#isLooking) return
    clearTimeout(this.#timer)
    const left = Math.max(0, this.#since + LONGEST - Date.now())
    this.#timer = setTimeout(() => void this.#go(), Math.min(this.#quiet, left))
  }

  async #go() {
    this.#isLooking = true
    const touched = [...this.#touched]
    this.#touched.clear()
    this.#since = 0
    try {
      if (await this.#look.isGitBusy(touched.map(([file]) => file))) {
        // Looked at when it's done, with what comes meanwhile.
        this.#log('Git is writing')
        this.#touched = new Map([...touched, ...this.#touched])
      } else {
        const changes = await this.#newIn(touched)
        this.#log(`${touched.length} files written, ${changes.length} with something new`)
        if (changes.length > 0) this.#found(changes)
      }
    } catch (error) {
      this.#fail(error)
    } finally {
      this.#isLooking = false
      if (this.#touched.size > 0) {
        this.#since = Date.now()
        this.#wait()
      }
    }
  }

  async #newIn(touched: [string, boolean][]) {
    // A private file isn't even read.
    const open = touched.filter(([file]) => !this.#look.isPrivate(this.#look.pathOf(file), this.#look.rootOf(file)))
    const ignored = await this.#look.ignored(open.map(([file]) => file))
    const files = open.filter(([file]) => !ignored.has(file))
    if (files.length > BULK) {
      for (const [file] of files) this.#seen.delete(file)
      return []
    }
    const changes: Change[] = []
    for (const [file, isNew] of files.toReversed()) {
      const path = this.#look.pathOf(file)
      const committed = await this.#look.committed(file)
      if (committed === undefined && BUILT.test(path)) continue
      const raw = await this.#look.read(file)
      if (raw === null) continue
      const text = plain(raw)
      const last = committed == null ? undefined : plain(committed)
      const seen = this.#seen.get(file)
      this.#remember(file, text)
      // As it is in the last commit: a checkout, a pull or an undo brought it.
      if (text === last) continue
      // A file that was here before and nobody knows: what's new in it can't be told.
      const old = seen ?? last ?? (isNew ? '' : undefined)
      if (old !== undefined && old !== text && !isRewritten(old, text)) changes.push({ file, path, root: this.#look.rootOf(file), old, text })
    }
    return changes
  }

  #remember(file: string, text: string) {
    this.#seen.delete(file)
    this.#seen.set(file, text)
    if (this.#seen.size > MOST) this.#seen.delete(this.#seen.keys().next().value!)
  }
}
