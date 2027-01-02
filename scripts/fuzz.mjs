// pnpm fuzz: Bombadil plays the app's core at random and checks the rules in tests/fuzz/app.spec.ts.
//
//   pnpm fuzz                            five minutes, two players at once
//   pnpm fuzz --time-limit-fuzz 1h       any option of `bombadil external fuzz`
//   pnpm fuzz --reproduce <trace.bin>    plays one run again, action by action
//
// Each run's trace goes in target/fuzz/. Exits 2 when a rule was broken. Bombadil has no Windows
// build: use WSL there.
import { spawnSync } from 'node:child_process';
import { mkdirSync, rmSync } from 'node:fs';

const run = (cmd, args) => {
  const { status, error } = spawnSync(cmd, args, { stdio: 'inherit' });
  if (error) console.error(`${cmd}: ${error.message}`);
  return status ?? 1;
};

const args = process.argv.slice(2);
const has = (option) => args.some((a) => a === option || a.startsWith(`${option}=`));
const replay = has('--reproduce');

// a debug build, so arithmetic that overflows panics instead of wrapping
if (run('cargo', ['build', '-p', 'poe-tracker-core', '--example', 'fuzz_driver'])) process.exit(1);
mkdirSync('target/fuzz', { recursive: true });
const name = new Date().toISOString().replace(/[:.]/g, '-');
const defaults = [
  ...(has('--output-path') ? [] : ['--output-path', `target/fuzz/${name}.bin`]),
  ...(replay || has('--time-limit-run') ? [] : ['--time-limit-run', '30s']),
  ...(replay || has('--parallelism') ? [] : ['--parallelism', '2']),
];
// each player's settings.json, thrown away after
const state = 'target/fuzz/state';
const status = run('node_modules/.bin/bombadil', [
  'external', replay ? 'test' : 'fuzz', '--specification', 'tests/fuzz/app.spec.ts',
  ...defaults, ...args, '--', 'target/debug/examples/fuzz_driver', state,
]);
rmSync(state, { recursive: true, force: true });
process.exit(status);
