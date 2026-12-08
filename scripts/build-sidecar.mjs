// Builds the `shotix` command line tool that the app bundles as a sidecar
// (`bundle.externalBin` = `binaries/shotix`). Tauri expects it at
// `src-tauri/binaries/shotix-<target triple>[.exe]`.
//
// The target is TAURI_ENV_TARGET_TRIPLE (set by `tauri dev` / `tauri build`),
// else the host triple of rustc. `universal-apple-darwin` builds both macOS
// architectures and joins them with lipo.

import { execFileSync } from 'node:child_process'
import { copyFileSync, mkdirSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const root = join(dirname(fileURLToPath(import.meta.url)), '..')
const binaries = join(root, 'src-tauri', 'binaries')

function run(cmd, args) {
  execFileSync(cmd, args, { cwd: root, stdio: 'inherit' })
}

function hostTriple() {
  const info = execFileSync('rustc', ['-vV'], { encoding: 'utf8' })
  const host = info.match(/^host: (\S+)$/m)
  if (!host) throw new Error('cannot read the host triple from `rustc -vV`')
  return host[1]
}

/** Builds shotix-cli for `triple`; returns the path of the binary. */
function build(triple) {
  run('cargo', ['build', '-p', 'shotix-cli', '--release', '--target', triple])
  const exe = triple.includes('windows') ? 'shotix.exe' : 'shotix'
  return join(root, 'target', triple, 'release', exe)
}

function sidecar(triple) {
  return join(binaries, `shotix-${triple}${triple.includes('windows') ? '.exe' : ''}`)
}

const target = process.env.TAURI_ENV_TARGET_TRIPLE || hostTriple()
mkdirSync(binaries, { recursive: true })

if (target === 'universal-apple-darwin') {
  const arches = ['aarch64-apple-darwin', 'x86_64-apple-darwin']
  const built = arches.map((triple) => {
    const bin = build(triple)
    // The app itself is compiled once per architecture, and each compile
    // needs the sidecar of its own triple.
    copyFileSync(bin, sidecar(triple))
    return bin
  })
  run('lipo', ['-create', '-output', sidecar(target), ...built])
} else {
  copyFileSync(build(target), sidecar(target))
}

console.log(`sidecar ready: ${sidecar(target)}`)
