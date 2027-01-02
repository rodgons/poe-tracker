# Build the item name → picture table the Items section uses for the Build's items (from a PoB
# code, so they bring no picture of their own; the Character's items from the profile do).
# Usage: python3 scripts/extract_item_icons.py <RePoE base_items.json> <RePoE uniques.json> > app/assets/item-icons.json
#   both from https://repoe-fork.github.io/ for the current patch (the same base_items.json
#   scripts/extract_gem_icons.py reads)
# Output: window.ItemIcons = {bases: {name: path}, uniques: {name: path}}, keys lowercase.
# Values are art paths; the page loads https://web.poecdn.com/image/<path>.png (never bundled).
# Lookup order on the page: the unique's art (a leading "Foulborn " stripped), then the base's,
# then the base with a trailing " (…)" stripped, then a drawn glyph.
# Flask art is a strip of three frames side by side; the page shows the first.
import sys, json

# item classes a PoB Item set can hold: gear, flasks, tinctures and jewels
GEAR = {
    'Amulet', 'Ring', 'Belt', 'Body Armour', 'Helmet', 'Gloves', 'Boots', 'Shield', 'Quiver',
    'Bow', 'Claw', 'Dagger', 'Rune Dagger', 'One Hand Axe', 'One Hand Mace', 'One Hand Sword',
    'Thrusting One Hand Sword', 'Sceptre', 'Wand', 'Staff', 'Warstaff', 'Two Hand Axe',
    'Two Hand Mace', 'Two Hand Sword', 'FishingRod', 'Trinket',
    'LifeFlask', 'ManaFlask', 'HybridFlask', 'UtilityFlask', 'Tincture', 'Jewel', 'AbyssJewel',
}
# PoB names the variants of a base that has several pictures with a suffix; RePoE keeps them as
# separate metadata ids with one shared name (PoB's Data/Bases/*.lua gives each its baseId)
SUFFIXED = {
    'Two-Toned Boots (Armour/Evasion)': 'Metadata/Items/Armours/Boots/BootsAtlas2',
    'Two-Toned Boots (Armour/Energy Shield)': 'Metadata/Items/Armours/Boots/BootsAtlas3',
    'Two-Toned Boots (Evasion/Energy Shield)': 'Metadata/Items/Armours/Boots/BootsAtlas1',
    'Two-Stone Ring (Fire/Lightning)': 'Metadata/Items/Rings/Ring12',
    'Two-Stone Ring (Cold/Lightning)': 'Metadata/Items/Rings/Ring13',
    'Two-Stone Ring (Fire/Cold)': 'Metadata/Items/Rings/Ring14',
}


def art(entry):
    path = (entry.get('visual_identity') or {}).get('dds_file', '')
    return path[: -len('.dds')] if path.endswith('.dds') else ''


bases_in = json.load(open(sys.argv[1]))
uniques_in = json.load(open(sys.argv[2]))

bases = {}
for item_id, b in bases_in.items():
    name, cls = b.get('name'), b.get('item_class', '')
    # grafts sit in class RemovedItem in the export; let them through by id
    graft = cls == 'RemovedItem' and 'Graft' in item_id
    if not name or b.get('release_state') == 'unreleased' or not (cls in GEAR or graft):
        continue
    a = art(b)
    if a:
        # the first entry with a name wins (later copies are variants of the same base)
        bases.setdefault(name.lower(), a)
for name, item_id in SUFFIXED.items():
    a = art(bases_in.get(item_id, {}))
    if not a:
        sys.exit(f'{item_id} ({name}) is missing from base_items.json: update SUFFIXED')
    bases[name.lower()] = a

uniques = {}
for u in (uniques_in.values() if isinstance(uniques_in, dict) else uniques_in):
    if u.get('is_alternate_art') or not u.get('name'):
        continue
    a = art(u)
    if a:
        # a unique with one picture per variant (Grand Spectrum, …) keeps its first
        uniques.setdefault(u['name'].lower(), a)

# ItemIcons: item base or unique name (lowercase) → art path on https://web.poecdn.com/image/<path>.png
print(json.dumps({'ItemIcons': {'bases': dict(sorted(bases.items())), 'uniques': dict(sorted(uniques.items()))}},
                                         separators=(',', ':'), ensure_ascii=False))
print(f'{len(bases)} bases, {len(uniques)} uniques', file=sys.stderr)
