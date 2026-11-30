# Slim the campaign route and exile-leveling's game data into the route file the app bundles.
# Usage: python3 scripts/extract_route.py <exile-leveling checkout> > src-tauri/data/route.json
#   The checkout: https://github.com/HeartofPhos/exile-leveling (MIT) at the commit to bundle;
#   its commit is recorded in the output. Regenerate each league, alongside the tree.
# Each act's route text is our own src-tauri/data/routes/act-N.txt (written by hand in Cyclon's
# order, see docs/adr/0002); exile-leveling's is only a fallback for an act without one. Both use exile-leveling's
# format, plus two fragments of ours: {optional} marks a line Optional and {level|N} is a Level
# target; and `#notes <Act N/Zone>` links the next line to that page of Cyclon's guide. Each
# rewritten act's first `#source <url>` line is kept as its credit.
# Keeps the route as lines, each with its fragments, #sub hints and the innermost #ifdef /
# #ifndef around it (the app applies league start / bandit choice and groups the lines into
# Guide steps at runtime, as exile-leveling does). Fragments are [kind, args...] lists, plain
# text is a string, # comments are dropped. Also keeps the slim tables the app needs: areas
# (name, act, level, town), quests' gem reward offers in order, each class's starting gems, gems (name, required level) and the
# id lookups that map Path of Building gem ids onto them.
import json, re, subprocess, sys
from pathlib import Path
from urllib.parse import quote

repo = Path(sys.argv[1])
data = repo / 'common' / 'data'
commit = subprocess.run(['git', '-C', str(repo), 'rev-parse', 'HEAD'], capture_output=True, text=True, check=True).stdout.strip()
areas = json.loads((data / 'json' / 'areas.json').read_text())
quests = json.loads((data / 'json' / 'quests.json').read_text())
gems = json.loads((data / 'json' / 'gems.json').read_text())
ours = Path(__file__).resolve().parent.parent / 'src-tauri' / 'data' / 'routes'
CYCLON = 'https://www.definitivguide.com/docs/PoE1/'
REGRETS = {'a1q8', 'a6q4', 'a9q4', 'a10q4'}

FRAGMENT = re.compile(r'( *#.*)|([^{#]+)|\{(.+?)\}')


def fragments(text):
    out, pos = [], 0
    while pos < len(text):
        m = FRAGMENT.match(text, pos)
        if not m:
            sys.exit(f'invalid syntax: {text!r}')
        pos = m.end()
        if m.group(1) is not None:
            break  # a comment runs to the end of the line
        if m.group(2) is not None:
            out.append(m.group(2))
        else:
            kind, *args = m.group(3).split('|')
            if kind in ('enter', 'area') or (kind == 'waypoint' and args):
                if args[0] not in areas:
                    sys.exit(f'unknown area {args[0]} in {text!r}')
            if kind == 'quest' and args[0] not in quests:
                sys.exit(f'unknown quest {args[0]} in {text!r}')
            if kind == 'optional' and args:
                sys.exit(f'{{optional}} takes nothing in {text!r}')
            if kind == 'level' and not (len(args) == 1 and re.fullmatch(r'\d+(\.\d+)?', args[0])):
                sys.exit(f'a level target needs one level in {text!r}')
            out.append([kind, *args])
    return out


lines = []
credits = {}  # act -> the Cyclon page it follows, for acts we wrote
for act in range(1, 11):
    stack = []  # (symbol, wanted) per open #ifdef / #ifndef
    notes = None  # a #notes page waiting for the next line
    own = ours / f'act-{act}.txt'
    for raw in (own if own.exists() else data / 'routes' / f'act-{act}.txt').read_text().splitlines():
        line = raw.strip()
        if not line or line.startswith('#section'):
            continue
        if own.exists() and line.startswith('#source '):
            credits.setdefault(str(act), line[8:].strip())
            continue
        if own.exists() and line.startswith('#notes '):
            notes = CYCLON + quote(line[7:].strip())
            continue
        if line.startswith('#endif'):
            stack.pop()
            continue
        m = re.match(r'#if(n?)def *(\S+)', line)
        if m:
            stack.append((m.group(2), m.group(1) == ''))
            continue
        # like exile-leveling, only the innermost condition decides whether a line counts
        when = list(stack[-1]) if stack else None
        if line.startswith('#sub'):
            parts = fragments(line[4:].strip())
            if parts:
                lines[-1]['subs'].append(parts)
            continue
        parts = fragments(line)
        if parts:
            lines.append({'act': act, 'when': when, 'parts': parts, 'subs': []})
            if notes:
                lines[-1]['notes'], notes = notes, None
    if stack:
        sys.exit(f'act {act}: expected #endif')
    if own.exists() and str(act) not in credits:
        sys.exit(f'{own.name}: expected a #source line')

characters = json.loads((data / 'json' / 'characters.json').read_text())
gem_ids = set()
slim_quests = {}
for qid, q in quests.items():
    offers = []
    for oid, o in q['reward_offers'].items():
        take = {g: r['classes'] for g, r in o.get('quest', {}).items()}
        buy = {g: {'classes': r['classes'], 'npc': r.get('npc', '')} for g, r in o.get('vendor', {}).items()}
        gem_ids.update(take, buy)
        offers.append([oid, {'npc': o.get('quest_npc', ''), 'take': take, 'buy': buy}])
    # a list: which gem a hand-in gives depends on the offers' order
    slim_quests[qid] = {'name': q['name'], 'offers': offers}
    # a Book-<quest> quest item is a Book of Skill (passive points) or a Book of Regrets
    # (respec points); the game names them, exile-leveling doesn't, so REGRETS is taken from
    # the game's base items (RePoE). 22 Books of Skill, one point each, plus 2 for the bandits = 24.
    if any('/Book-' in i for o in q['reward_offers'].values() for i in o.get('quest', {})):
        slim_quests[qid]['book'] = 'regrets' if qid in REGRETS else 'skill'
# killing all three bandits: Eramir gives 2 passive points, with no book to show for it
slim_quests['a2q7']['points'] = 2

process = (repo / 'web' / 'src' / 'state' / 'pob' / 'process.ts').read_text()
remap_block = process[process.index('GEM_ID_REMAP'):]
remap_block = remap_block[:remap_block.index('};')]
remap = dict(re.findall(r'"([^"]+)":\s*"([^"]+)"', remap_block))

out = {
    'source': f'https://github.com/HeartofPhos/exile-leveling/tree/{commit}',
    # the acts written by hand after Cyclon's guide, each with the page it follows
    'cyclon': credits,
    'lines': lines,
    'areas': {a['id']: {'name': a['name'], 'act': a['act'], 'level': a['level'], 'town': a['is_town_area']} for a in areas.values()},
    'quests': slim_quests,
    # each class's starting gem and the gem in Lioneye's first chest: never a quest reward to pick
    'characters': {c: [v['start_gem_id'], v['chest_gem_id']] for c, v in characters.items()},
    'gems': {g: {'name': gems[g]['name'], 'level': gems[g]['required_level']} for g in sorted(gem_ids) if g in gems},
    'remap': remap,
    'vaal': json.loads((data / 'json' / 'vaal-gem-lookup.json').read_text()),
    'awakened': json.loads((data / 'json' / 'awakened-gem-lookup.json').read_text()),
}
json.dump(out, sys.stdout, ensure_ascii=False, separators=(',', ':'))
