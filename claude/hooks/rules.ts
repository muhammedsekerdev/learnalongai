// LearnAlongAI's rules, the Rust ones every editor uses, as WebAssembly (see ../engine).
import type { EngineInterface } from 'claude-code'

import type { Card, Chosen, Outcome, Roads, Skills, Counts } from '../types'

export type Progress = {
  topics?: Record<
    string,
    { step: number; last: number; up: number | null; level: number; questions: Record<string, { known: boolean; day: number }> }
  >
}
export type Hunk = { line: number; lines: string[] }
export type Need = { id: string; sha256: string; here: boolean }
export type Pick = Omit<Card, 'id' | 'path' | 'order' | 'picked' | 'outcome'>

type Study = { tracks: Chosen[]; progress: Progress; today: number }
type Calls = {
  open: [{ index: string }, Roads]
  needs: [{ tracks: Chosen[] }, Need[]]
  add: [{ id: string; text: string }, null]
  pick: [Study & { path?: string; root?: string; hunks?: Hunk[]; topic?: string; counts?: Counts | null }, Pick | null]
  answer: [
    { progress: Progress; topic: string; question: string; choice: number; aboutCode: boolean; today: number },
    Outcome & { progress: Progress },
  ]
  view: [Study, Skills]
}

type Engine = {
  memory: { buffer: ArrayBuffer }
  room(length: number): number
  call(at: number, length: number): number
  done(at: number, length: number): void
}

let loading: Promise<Engine> | undefined

async function load($: EngineInterface) {
  const module = await $.wasm.compile('./learnalongai.wasm')
  return new WebAssembly.Instance(module, {}).exports as unknown as Engine
}

export async function rules<Name extends keyof Calls>($: EngineInterface, call: Name, input: Calls[Name][0]): Promise<Calls[Name][1]> {
  const engine = await (loading ??= load($))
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
