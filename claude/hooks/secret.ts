// The session's key, sealed by Windows for this user (DPAPI) before it goes
// into the store, which is a plain file. It goes to PowerShell on its input,
// never as an argument, so no list of processes shows it.
import type { EngineInterface } from 'claude-code'

const script = (work: string) =>
  `$ErrorActionPreference='Stop';Add-Type -AssemblyName System.Security;$in=[Console]::In.ReadToEnd().Trim();${work}`
const SEAL = script(
  "[Convert]::ToBase64String([Security.Cryptography.ProtectedData]::Protect([Text.Encoding]::UTF8.GetBytes($in),$null,'CurrentUser'))",
)
const OPEN = script(
  "[Text.Encoding]::UTF8.GetString([Security.Cryptography.ProtectedData]::Unprotect([Convert]::FromBase64String($in),$null,'CurrentUser'))",
)

async function run($: EngineInterface, work: string, stdin: string) {
  const { exitCode, stdout } = await $.process.run(['powershell.exe', '-NoProfile', '-NonInteractive', '-Command', work], { stdin })
  if (exitCode !== 0 || stdout.trim() === '') throw new Error('Windows could not seal or open the key')
  return stdout.trim()
}

export function seal($: EngineInterface, key: string) {
  return run($, SEAL, key)
}
export function open($: EngineInterface, sealed: string) {
  return run($, OPEN, sealed)
}
