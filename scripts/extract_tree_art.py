# Pull what the Main window's Tree section needs to draw the passive tree with GGG's own art
# out of a grindinggear/skilltree-export checkout into app/assets/tree-art.json: where every main-tree
# node, connection and group background goes, and which sprite of which sheet draws it. The
# sheets themselves are never bundled (PRODUCT.md): the page loads them from GGG's image
# server (web.poecdn.com) at the URLs data.json gives, and draws the plain tree without them.
# Usage: python3 scripts/extract_tree_art.py <skilltree-export dir> [zoom index, default 3]
#   The checkout must be the same tag scripts/extract_tree.py read for core/data/tree.json,
#   so node positions match the tree the app paths on. Rerun both when a patch lands.
# tree-art.json, in world units (the tree's own coordinates; a sprite is its pixel size / zoom):
#   sheets  {key: url} on web.poecdn.com
#   rects   [[sheet, x, y, w, h], …] every sprite used, referenced by index below
#   named   {sprite name: rect} frames, group and class-start backgrounds, the background tile
#   nodes   {hash: [x, y, kind, on rect, off rect]}  kind: s small, n notable, k keystone,
#           m mastery, j jewel, c class start; a rect is -1 when there's no art
#   edges   [[a, b]] straight, or [[a, b, cx, cy, r, ta, tb]] an orbit arc around (cx, cy)
#           from canvas angle ta to tb (radians, the short way)
#   groups  [[x, y, rect, half]] a half image is drawn above the centre, then mirrored below
#   starts  {hash: class name} for each class's start art
#   portraits {zoom, sheets {key: url}, rects {Ascendancy or Bloodline name: [sheet, x, y, w, h]}}
#           at the smallest zoom, for the build banner (no Scion: it falls back to the class start)
import sys, json, math, os

src = sys.argv[1]
level = int(sys.argv[2]) if len(sys.argv) > 2 else 3
data = json.load(open(os.path.join(src, 'data.json')))
zoom = data['imageZoomLevels'][level]
Z = str(zoom)
S = data['sprites']
nodes = {k: v for k, v in data['nodes'].items() if k != 'root'}
groups, C = data['groups'], data['constants']
radii, per = C['orbitRadii'], C['skillsPerOrbit']
# same orbit spacing as scripts/extract_tree.py
A16 = [0, 30, 45, 60, 90, 120, 135, 150, 180, 210, 225, 240, 270, 300, 315, 330]
A40 = [0, 10, 20, 30, 40, 45, 50, 60, 70, 80, 90, 100, 110, 120, 130, 135, 140, 150, 160, 170,
       180, 190, 200, 210, 220, 225, 230, 240, 250, 260, 270, 280, 290, 300, 310, 315, 320, 330, 340, 350]


def angle(v):
    n, i = per[v.get('orbit', 0)], v.get('orbitIndex', 0)
    return math.radians(A16[i] if n == 16 else A40[i] if n == 40 else 360 * i / n)


def pos(v):
    g, r, a = groups[str(v['group'])], radii[v.get('orbit', 0)], angle(v)
    return round(g['x'] + r * math.sin(a)), round(g['y'] - r * math.cos(a))


# the main tree, as scripts/extract_tree.py keeps it
main = {k for k, v in nodes.items() if 'group' in v and not v.get('ascendancyName') and not v.get('isProxy')}

sheets, rects, index = {}, [], {}


def rect(sprite, name):
    """The rect index of sprite `name` in sprite set `sprite`, or -1 when it has none."""
    s = S[sprite][Z]
    c = s['coords'].get(name)
    if c is None:
        return -1
    url = s['filename']
    key = os.path.splitext(url.split('/')[-1].split('?')[0])[0]
    sheets[key] = url
    k = (key, c['x'], c['y'], c['w'], c['h'])
    if k not in index:
        index[k] = len(rects)
        rects.append(list(k))
    return index[k]


named = {}
for name in ['PSSkillFrame', 'PSSkillFrameHighlighted', 'PSSkillFrameActive',
             'NotableFrameUnallocated', 'NotableFrameCanAllocate', 'NotableFrameAllocated',
             'KeystoneFrameUnallocated', 'KeystoneFrameCanAllocate', 'KeystoneFrameAllocated',
             'JewelFrameUnallocated', 'JewelFrameCanAllocate', 'JewelFrameAllocated']:
    named[name] = rect('frame', name)
for name in ['PSGroupBackground1', 'PSGroupBackground2', 'PSGroupBackground3']:
    named[name] = rect('groupBackground', name)
for name in S['startNode'][Z]['coords']:
    named[name] = rect('startNode', name)
named['Background2'] = rect('background', 'Background2')

out_nodes, starts = {}, {}
class_names = [c['name'] for c in data['classes']]
for k in sorted(main, key=int):
    v = nodes[k]
    x, y = pos(v)
    if 'classStartIndex' in v:
        out_nodes[k] = [x, y, 'c', -1, -1]
        starts[k] = class_names[v['classStartIndex']]
    elif v.get('isMastery'):
        out_nodes[k] = [x, y, 'm', rect('masteryActiveSelected', v.get('activeIcon')), rect('masteryInactive', v.get('inactiveIcon'))]
    elif v.get('isJewelSocket'):
        out_nodes[k] = [x, y, 'j', -1, -1]
    else:
        t = 'keystone' if v.get('isKeystone') else 'notable' if v.get('isNotable') else 'normal'
        out_nodes[k] = [x, y, t[0] if t != 'normal' else 's', rect(t + 'Active', v['icon']), rect(t + 'Inactive', v['icon'])]

edges, seen = [], set()
for k in main:
    v = nodes[k]
    for o in map(str, v.get('out', []) + v.get('in', [])):
        if o not in main or nodes[o].get('isMastery') or v.get('isMastery'):
            continue
        a, b = sorted((k, o), key=int)
        if (a, b) in seen:
            continue
        seen.add((a, b))
        A, B = nodes[a], nodes[b]
        if A['group'] == B['group'] and A.get('orbit', 0) == B.get('orbit', 0) and A.get('orbit', 0) > 0:
            g = groups[str(A['group'])]
            # node at (gx + r sin a, gy - r cos a) is at canvas angle a - 90°
            edges.append([int(a), int(b), round(g['x'], 1), round(g['y'], 1), radii[A['orbit']],
                          round(angle(A) - math.pi / 2, 5), round(angle(B) - math.pi / 2, 5)])
        else:
            edges.append([int(a), int(b)])
edges.sort()

out_groups = []
for g in groups.values():
    bg = g.get('background')
    if not bg or g.get('isProxy') or not any(n in main for n in g['nodes']):
        continue
    r = named.get(bg['image'], -1)
    if r < 0:
        r = named[bg['image']] = rect('groupBackground', bg['image'])
    if r >= 0:
        out_groups.append([round(g['x'], 1), round(g['y'], 1), r, 1 if bg.get('isHalfImage') else 0])

# Portraits for the Main window's build banner, at the smallest zoom (an ~80 kB sheet, ~160 px
# circles): each Ascendancy's and Bloodline's illustrated round plate, keyed by the name PoB stores
# (Ranger's is id Raider, name Warden), so the page matches on name. Scion's three plates carry no
# character, so they're left out: the page falls back to the class's start art (`named`).
small = str(data['imageZoomLevels'][0])
p_sheets, p_rects = {}, {}


def portrait(sprite, name, label):
    s = S.get(sprite, {}).get(small)
    c = s and s['coords'].get('Classes' + name)
    if not c:
        return
    url = s['filename']
    key = os.path.splitext(url.split('/')[-1].split('?')[0])[0]
    p_sheets[key] = url
    p_rects[label] = [key, c['x'], c['y'], c['w'], c['h']]


for c in data['classes']:
    if c['name'] == 'Scion':
        continue
    for a in c['ascendancies']:
        portrait('ascendancy', a['id'], a['name'])
bloodline_sprites = [k for k in S if k.endswith('Bloodline')]
for a in data.get('alternate_ascendancies', []):
    for k in bloodline_sprites:
        if 'Classes' + a['id'] in S[k].get(small, {}).get('coords', {}):
            portrait(k, a['id'], a['name'])
            break

art = {'zoom': zoom, 'sheets': sheets,
       'rects': rects, 'named': named, 'nodes': out_nodes, 'edges': edges, 'groups': out_groups, 'starts': starts,
       'portraits': {'zoom': float(small), 'sheets': p_sheets, 'rects': p_rects}}
with open(os.path.join(os.path.dirname(__file__), '..', 'app', 'assets', 'tree-art.json'), 'w') as f:
    json.dump(art, f, separators=(',', ':'))
print(f"{len(out_nodes)} nodes, {len(edges)} edges, {len(out_groups)} groups, {len(rects)} sprites from {len(sheets)} sheets", file=sys.stderr)
