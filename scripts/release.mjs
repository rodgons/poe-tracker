// `tauri build` for the GPUI app, as tauri-action calls it (tauriScript: pnpm release): cargo
// builds the binary, then Tauri's bundler packages it with app/tauri.conf.json. The bundles,
// their updater signatures and latest.json come out exactly as the Tauri app's did, so its last
// release updates straight into this one. Any other command goes to the Tauri CLI as it is.
//
//   pnpm release build [--target universal-apple-darwin] [--bundles …]
import { spawnSync } from 'node:child_process'
import { mkdirSync } from 'node:fs'

const args = process.argv.slice(2)
const run = (cmd, a) => {
  console.log(`$ ${cmd} ${a.join(' ')}`)
  const r = spawnSync(cmd, a, { stdio: 'inherit', shell: process.platform === 'win32' })
  if (r.status !== 0) process.exit(r.status ?? 1)
}

if (args[0] !== 'build') {
  run('tauri', args)
  process.exit(0)
}
const rest = args.slice(1)
const at = rest.indexOf('--target')
const target = at >= 0 ? rest[at + 1] : null
const cargo = t => run('cargo', ['build', '--release', '--locked', '-p', 'poe-tracker', ...(t ? ['--target', t] : [])])
if (target === 'universal-apple-darwin') {
  // both architectures, joined into one binary where the bundler looks for it
  cargo('aarch64-apple-darwin')
  cargo('x86_64-apple-darwin')
  mkdirSync('target/universal-apple-darwin/release', { recursive: true })
  run('lipo', ['-create', '-output', 'target/universal-apple-darwin/release/poe-tracker',
    'target/aarch64-apple-darwin/release/poe-tracker', 'target/x86_64-apple-darwin/release/poe-tracker'])
} else {
  cargo(target)
}
run('tauri', ['bundle', ...rest])
