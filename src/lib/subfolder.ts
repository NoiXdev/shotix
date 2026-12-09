// The example folder name of the "subfolder for each run" setting.

/** Two digits. */
const pad = (n: number) => String(n).padStart(2, '0')

/**
 * What the run folder is called: the collection's name (if one is loaded),
 * then the date and time as `YYYY-MM-DD HH-MM-SS`, in local time.
 */
export function subfolderExample(name: string | null, now: Date): string {
  const stamp =
    `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())} ` +
    `${pad(now.getHours())}-${pad(now.getMinutes())}-${pad(now.getSeconds())}`
  const trimmed = name?.trim()
  return trimmed ? `${trimmed} ${stamp}` : stamp
}
