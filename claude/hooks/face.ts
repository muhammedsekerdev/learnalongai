// The user's GitHub picture, made a round PNG: GitHub sends a JPEG, and the
// app draws only PNGs. Windows does it, as it does the sealing in secret.ts.
import type { EngineInterface } from 'claude-code'

const SIZE = 96
const ROUND =
  `$ErrorActionPreference='Stop';Add-Type -AssemblyName System.Drawing;` +
  `$in=[IO.MemoryStream]::new();foreach($line in [Console]::In.ReadToEnd().Split()){$part=[Convert]::FromBase64String($line);$in.Write($part,0,$part.Length)}` +
  `$from=[Drawing.Image]::FromStream($in);` +
  `$to=[Drawing.Bitmap]::new(${SIZE},${SIZE});$g=[Drawing.Graphics]::FromImage($to);$g.SmoothingMode='AntiAlias';$g.InterpolationMode='HighQualityBicubic';` +
  `$fit=[Drawing.Bitmap]::new($from,${SIZE},${SIZE});$g.FillEllipse([Drawing.TextureBrush]::new($fit),1,1,${SIZE - 2},${SIZE - 2});$g.Dispose();` +
  `$out=[IO.MemoryStream]::new();$to.Save($out,[Drawing.Imaging.ImageFormat]::Png);[Convert]::ToBase64String($out.ToArray())`

/** Base64 of the PNG; null when it can't be had, and a letter stands in for it. */
export async function faceOf($: EngineInterface, gitHubId: number): Promise<string | null> {
  try {
    const parts: string[] = []
    const picture = $.http.stream(`https://avatars.githubusercontent.com/u/${Math.trunc(gitHubId)}?s=${SIZE}`, {}, { as: 'bytes' })
    for await (const piece of picture) if ('base64' in piece && piece.base64 !== undefined) parts.push(piece.base64)
    if (!(await picture.result).ok) return null
    const { exitCode, stdout } = await $.process.run(['powershell.exe', '-NoProfile', '-NonInteractive', '-Command', ROUND], { stdin: parts.join('\n') })
    return exitCode === 0 && stdout.startsWith('iVBOR') ? stdout.trim() : null
  } catch (error) {
    $.ui.log(`LearnAlongAI: no picture: ${error}`, { to: 'debug' })
    return null
  }
}
