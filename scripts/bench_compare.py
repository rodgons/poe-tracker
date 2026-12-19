"""Compares two saved Criterion baselines of the app's benchmarks (src-tauri/benches/hot_paths.rs).

Fails (exit 1) when a benchmark got slower than the threshold: its median time is more than
THRESHOLD over the base's, and the two runs' confidence intervals don't overlap (so one noisy
run alone doesn't fail it). Lists every benchmark with the change, and writes the same table
to the GitHub job summary when there is one.

    cargo bench --manifest-path src-tauri/Cargo.toml --features bench -- --save-baseline before
    (change the code)
    cargo bench --manifest-path src-tauri/Cargo.toml --features bench -- --save-baseline after
    python3 -I scripts/bench_compare.py before after [--threshold 0.15]
"""
import argparse
import json
import os
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CRITERION = ROOT / 'src-tauri' / 'target' / 'criterion'


def load(base_dir: Path, baseline: str) -> dict:
    """Each benchmark's median (point, lower, upper) in nanoseconds, by its name."""
    out = {}
    for estimates in base_dir.glob(f'**/{baseline}/estimates.json'):
        name = estimates.parent.parent.relative_to(base_dir).as_posix()
        median = json.loads(estimates.read_text())['median']
        ci = median['confidence_interval']
        out[name] = (median['point_estimate'], ci['lower_bound'], ci['upper_bound'])
    return out


def fmt(ns: float) -> str:
    for unit, size in (('s', 1e9), ('ms', 1e6), ('µs', 1e3)):
        if ns >= size:
            return f'{ns / size:.3g} {unit}'
    return f'{ns:.3g} ns'


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    ap.add_argument('base')
    ap.add_argument('new')
    ap.add_argument('--threshold', type=float, default=float(os.environ.get('BENCH_THRESHOLD', 0.15)),
                    help='how much slower fails, as a fraction (default 0.15, or $BENCH_THRESHOLD)')
    ap.add_argument('--dir', type=Path, default=CRITERION, help='Criterion\'s output folder')
    args = ap.parse_args()
    # Criterion keeps each benchmark's last runs in folders of these names
    for name in (args.base, args.new):
        if name in ('base', 'new', 'change', 'report'):
            print(f'"{name}" is a name Criterion uses itself: save the baseline under another', file=sys.stderr)
            return 2

    base, new = load(args.dir, args.base), load(args.dir, args.new)
    if not new:
        print(f'No benchmarks saved as "{args.new}" in {args.dir}', file=sys.stderr)
        return 1

    rows, slower = [], []
    for name in sorted(new):
        point, low, _ = new[name]
        if name not in base:
            rows.append((name, '—', fmt(point), 'new', ''))
            continue
        b_point, _, b_high = base[name]
        change = point / b_point - 1
        regressed = change > args.threshold and low > b_high
        verdict = 'SLOWER' if regressed else 'faster' if change < -args.threshold else 'same'
        rows.append((name, fmt(b_point), fmt(point), f'{change:+.1%}', verdict))
        if regressed:
            slower.append(name)
    gone = sorted(set(base) - set(new))

    lines = [
        f'Benchmarks: `{args.base}` → `{args.new}` (fails above +{args.threshold:.0%})',
        '',
        '| Benchmark | Before | After | Change | |',
        '|---|---:|---:|---:|---|',
        *[f'| {n} | {b} | {a} | {c} | {v} |' for n, b, a, c, v in rows],
    ]
    if gone:
        lines += ['', 'Gone since the base: ' + ', '.join(gone)]
    lines += ['', f'**{len(slower)} slower:** ' + ', '.join(slower) if slower else 'Nothing got slower.']
    report = '\n'.join(lines)
    print(report)
    summary = os.environ.get('GITHUB_STEP_SUMMARY')
    if summary:
        with open(summary, 'a', encoding='utf-8') as f:
            f.write(report + '\n')
    return 1 if slower else 0


if __name__ == '__main__':
    sys.exit(main())
