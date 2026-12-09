// The example folder name of the "subfolder for each run" setting.

/** As many characters of the name as the folder keeps. */
const MAX_NAME_CHARS = 80
/** Characters file systems reject; each becomes `-`. */
const UNSAFE = /[\p{Cc}/\\:*?"<>|]/u
const WHITE_SPACE = /\p{White_Space}/u
/** Names Windows reserves for devices, whatever follows their first dot. */
const RESERVED = /^(con|prn|aux|nul|com[1-9]|lpt[1-9])$/i

const isDotOrSpace = (c: string) => c === '.' || WHITE_SPACE.test(c)

/** The first 80 characters, without trailing dots and spaces. */
function limit(chars: string[]): string[] {
  const limited = chars.slice(0, MAX_NAME_CHARS)
  while (limited.length > 0 && isDotOrSpace(limited[limited.length - 1])) limited.pop()
  return limited
}

/**
 * A collection name as the core's `jobdir::safe_name` makes it a folder name,
 * or `null` if nothing is left.
 */
export function safeName(name: string): string | null {
  // By code point, as the core counts characters.
  const chars = Array.from(name)
  if (chars.every((c) => UNSAFE.test(c) || WHITE_SPACE.test(c))) return null
  const replaced = chars.map((c) => (UNSAFE.test(c) ? '-' : c))
  const start = replaced.findIndex((c) => !isDotOrSpace(c))
  let safe = limit(start < 0 ? [] : replaced.slice(start))
  const stem = safe
    .join('')
    .split('.')[0]
    .replace(/^\p{White_Space}+|\p{White_Space}+$/gu, '')
  if (RESERVED.test(stem)) safe = limit(['_', ...safe])
  return safe.length > 0 ? safe.join('') : null
}

/** Two digits. */
const pad = (n: number) => String(n).padStart(2, '0')

/**
 * What the run folder is called: the collection's name (if one is loaded and
 * usable), then the date and time as `YYYY-MM-DD HH-MM-SS`, in local time.
 */
export function subfolderExample(name: string | null, now: Date): string {
  const stamp =
    `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())} ` +
    `${pad(now.getHours())}-${pad(now.getMinutes())}-${pad(now.getSeconds())}`
  const safe = name === null ? null : safeName(name)
  return safe ? `${safe} ${stamp}` : stamp
}
