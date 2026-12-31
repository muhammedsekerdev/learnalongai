// The rules every editor uses: Rust as WebAssembly, JSON in and JSON out. See
// ../../claude/engine; none of them is written again here.
import type { Card, Chosen, Outcome, Roads, Skills } from './types.ts'

export type Progress = {
  topics?: Record<string, { step: number; last: number; up: number | null; level: number; questions: Record<string, { known: boolean; day: number }> }>
}
export type Hunk = { line: number; lines: string[] }
export type Need = { id: string; sha256: string; here: boolean }
export type Pick = Omit<Card, 'id' | 'path' | 'order' | 'picked' | 'outcome'>

type Study = { tracks: Chosen[]; progress: Progress; today: number }
type Calls = {
  open: [{ index: string }, Roads]
  needs: [{ tracks: Chosen[] }, Need[]]
  add: [{ id: string; text: string }, null]
  /** Whether each file is left out whole: by its name, as `.env` is, or because the project itself is a folder of keys, as `~/.ssh` is. */
  private: [{ paths: string[]; root: string }, boolean[]]
  pick: [Study & { path?: string; root?: string; hunks?: Hunk[]; topic?: string }, Pick | null]
  answer: [{ progress: Progress; topic: string; question: string; choice: number; aboutCode: boolean; today: number }, Outcome & { progress: Progress }]
  view: [Study, Skills]
}
export type Rules = <Name extends keyof Calls>(call: Name, input: Calls[Name][0]) => Calls[Name][1]

type Engine = {
  memory: { buffer: ArrayBuffer }
  room(length: number): number
  call(at: number, length: number): number
  done(at: number, length: number): void
}

export async function loadRules(wasm: Uint8Array<ArrayBuffer>): Promise<Rules> {
  const { instance } = await WebAssembly.instantiate(wasm, {})
  const engine = instance.exports as unknown as Engine
  return (call, input) => {
    const request = new TextEncoder().encode(JSON.stringify({ call, ...input }))
    const at = engine.room(request.length)
    new Uint8Array(engine.memory.buffer, at, request.length).set(request)
    const out = engine.call(at, request.length)
    const length = new DataView(engine.memory.buffer).getUint32(out, true)
    const reply = JSON.parse(new TextDecoder().decode(new Uint8Array(engine.memory.buffer, out + 4, length)))
    engine.done(out, length)
    if (reply.error !== undefined) throw new Error(reply.error)
    return reply.ok
  }
}

/** The whole file as one change: the rules find what differs, once they've hidden the passwords in both. */
export const hunksOf = ({ old, text }: { old: string; text: string }): Hunk[] => {
  const lines = (sign: string, whole: string) => (whole === '' ? [] : whole.split('\n').map(line => sign + line))
  return [{ line: 1, lines: [...lines('-', old), ...lines('+', text)] }]
}
