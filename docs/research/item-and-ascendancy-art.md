# Where the Main window can get pictures for items and the ascendancy

*Research for issue #131 (map #130) · December 2026*

**Question:** The Items section's equipment layout wants a picture for each item in the Build's Item set (from the PoB code, so there is no API `icon` URL), and the build header wants a class/ascendancy portrait. Where can the app get these from GGG's image server (web.poecdn.com), the way `ui/gem-icons.js` maps gem names to art paths from RePoE? Covers base types, uniques, class/ascendancy portraits, the shape of the profile's `icon` URLs, and the fallback for items with no picture.

**Sources:**
- RePoE (repoe-fork): hosted exports at <https://repoe-fork.github.io/> (`base_items.json`, `uniques.json`, `characters.json`), export commit `df587d9` "Export 3.30.0.6" (2026-12-04) of `repoe-fork/repoe-fork.github.io`. Licence: `repoe-fork/repoe-fork` `LICENSE.md`.
- GGG's `grindinggear/skilltree-export` tag `3.30.0`: `data.json` (`sprites`, `classes`, `alternate_ascendancies`, `extraImages`) and `assets/`.
- PathOfBuildingCommunity/PathOfBuilding `dev` at `55021d3` (2026-12-06): `src/Data/Uniques/*.lua`, `src/Data/Bases/boots.lua`, `src/Data/Bases/ring.lua`, `LICENSE.md`.
- One live `character-window/get-items` request on 2026-12-09 for the same public Character as `poe-items-gems.md` (`PeakingDuck#4718` / `TheRealSlimDucky`), with the app's User-Agent.
- About 150 HEAD/GET requests to web.poecdn.com on 2026-12-09 to check that art paths resolve (details per section).
- poewiki.net [Copyrights page](https://www.poewiki.net/wiki/Path_of_Exile_Wiki:Copyrights).
- In this repo: `scripts/extract_gem_icons.py`, `ui/gem-icons.js`, `scripts/extract_tree_art.py`, `ui/tree-art.json`, `ui/main.html` (`gemIcon`, `gemFrames`), `PRODUCT.md` (Brand Commitments), `docs/research/pob-items.md`, `docs/research/poe-items-gems.md`, `docs/research/pob-build-codes.md`.

---

## 1. Short answer

- **One source covers both base types and uniques: RePoE.** `base_items.json` and `uniques.json` each give `visual_identity.dds_file`, an art path like `Art/2DItems/Rings/MirrorRing.dds`. Drop `.dds` and load `https://web.poecdn.com/image/<path>.png`. This is exactly the gem-icons recipe, from the same RePoE export.
- **Coverage is complete for what a PoB build can hold.** Every released base in every gear class (weapons, shields, quivers, armour, jewellery, belts, all four flask classes, tinctures, jewels, cluster jewels, abyss jewels) has an art path, and so do grafts. **All 1,318 uniques in PoB's `src/Data/Uniques/` match a name in RePoE's `uniques.json`** (1,393 distinct names). 120 randomly sampled paths (60 bases, 60 uniques) all returned `200 image/png`.
- **Licence:** RePoE's code is MIT. Its `LICENSE.md` says the generated data "are owned by Grinding Gear Games and shall not be used or published without being in accordance with their terms of use". This is the same footing `gem-icons.js` already stands on. The map holds only names and art paths, and the pictures are loaded from GGG's server, never bundled, as PRODUCT.md requires.
- **A generated offline map is practical.** A gear-only base map is about 1,100 entries / 69 kB of JSON, the unique map about 1,400 entries / 88 kB (gem-icons.js is 50 kB). One script like `extract_gem_icons.py` can write both, rerun when a patch lands.
- **Class and ascendancy portraits come from the passive tree's own sprite sheets**, which the app already loads for the Tree section. The `ascendancy` sprite group (`web.poecdn.com/image/passive-skill/ascendancy-<n>.webp`) has a round illustrated portrait for each ascendancy, named `Classes<AscendancyId>`. The `startNode` group (already in `ui/tree-art.json` as `centermarauder` etc.) has a small portrait of each base class. Bloodlines (alternate ascendancies) are in `bloodline-<n>.webp`. There are no standalone portrait files at stable paths.
- **Profile `icon` URLs** are `https://web.poecdn.com/gen/image/<base64url JSON>/<10-hex signature>/<file>.png`. The JSON is `[version, 14, {"f": "2DItems/…", "w", "h", "scale", "level"?}]`, and `"Art/" + f` is the same art path RePoE has (15 of 16 equipped items matched exactly, the 16th is a base whose name has three pictures). The signature is checked, so the app cannot build `gen/image` URLs itself. For PoB items it uses the plain `/image/` path.
- **Fallback:** missing art gives a clean `404`, so `<img onerror>` works as for gems. Order: unique art by name → base art by base name → a neutral slot silhouette or empty frame (app-drawn, not GGG art). PoB drops items with unknown bases at load (`pob-items.md`), so in practice the unknown case is a unique or base newer than the bundled map.

## 2. Base types → art path

### Source

RePoE `base_items.json` is keyed by the base's metadata id (`Metadata/Items/Rings/RingE1`). Each entry has `name`, `item_class`, `release_state` (`released`, `unique_only`, `legacy`, `unreleased`) and `visual_identity: {id, dds_file}`.

```json
"Metadata/Items/Rings/RingE1": { "name": "Cogwork Ring", "item_class": "Ring", "release_state": "released",
  "visual_identity": { "dds_file": "Art/2DItems/Rings/HeistRing1.dds", … }, … }
```

### Coverage (3.30.0.6 export, released bases, item classes PoB slots can hold)

Every entry below has a `.dds` art path. None is missing.

| Item class | Bases | | Item class | Bases |
|---|---|---|---|---|
| Body Armour | 122 | | Wand | 29 |
| Amulet | 97 | | Claw, Sceptre, One Hand Axe, One Hand Mace | 28 each |
| Shield | 97 | | Two Hand Axe, Two Hand Mace | 25 each |
| Helmet | 94 | | Two Hand Sword | 26 |
| Boots | 81 | | Thrusting One Hand Sword | 25 |
| Gloves | 79 | | Quiver | 22 |
| Ring | 47 | | Rune Dagger, Tincture, UtilityFlask | 18 each |
| One Hand Sword | 31 | | Belt, Staff | 16 each |
| Bow | 30 | | LifeFlask | 15 |
| Dagger | 14 | | ManaFlask 12, Warstaff 12, Jewel 7, HybridFlask 6, AbyssJewel 5, FishingRod 1, Trinket 1 | |

- **Flasks:** all four classes are covered (Life, Mana, Hybrid, Utility), plus Tinctures.
- **Jewels:** `Crimson/Viridian/Cobalt Jewel`, `Large/Medium/Small Cluster Jewel`, `Mycelium Core`, and as `unique_only` bases `Prismatic Jewel` and `Timeless Jewel`. Abyss: `Murderous/Searching/Hypnotic/Ghastly/Assembled Eye Jewel`.
- **Grafts:** the graft bases (`Battering Uulgraft`, `Molten Xophgraft`, …) are in the export with item class **`RemovedItem`**, not a graft class. A class filter has to let them through by name or metadata id (`Metadata/Items/Chayula/*Graft*`).
- **Include `unique_only` and `legacy`** bases. Skip `unreleased`. Skip gems and microtransactions (gems are already in gem-icons).
- **Checked against the test build's bases:** `Void Sceptre` → `Art/2DItems/Weapons/OneHandWeapons/Scepters/scepter8`, `Archdemon Crown` → `…/Helmets/MaskCrown`, `Vaal Gauntlets` → `…/Gloves/GlovesStr3`, `Crimson Jewel` → `Art/2DItems/Jewels/basicstr`, `Hypnotic Eye Jewel` → `Art/2DItems/Jewels/RivetedEye`, `Cogwork Ring` → `Art/2DItems/Rings/HeistRing1`. All resolve on web.poecdn.com.

### Names that have more than one picture

Three released base names have several metadata ids with different art: `Two-Stone Ring` (3), `Two-Toned Boots` (3), and `Energy Blade` (one- and two-handed). PoB tells them apart in its base names, and its `Data/Bases/*.lua` gives the RePoE metadata id as `baseId`:

| PoB base name | `baseId` (RePoE key) | Art |
|---|---|---|
| `Two-Toned Boots (Armour/Evasion)` | `…/Boots/BootsAtlas2` | `TwoTonedBoots2B` |
| `Two-Toned Boots (Armour/Energy Shield)` | `…/Boots/BootsAtlas3` | `TwoTonedBoots3B` |
| `Two-Toned Boots (Evasion/Energy Shield)` | `…/Boots/BootsAtlas1` | `TwoTonedBoots` |
| `Two-Stone Ring (Fire/Lightning)` | `…/Rings/Ring12` | `TopazRuby` |
| `Two-Stone Ring (Cold/Lightning)` | `…/Rings/Ring13` | `TopazSapphire` |
| `Two-Stone Ring (Fire/Cold)` | `…/Rings/Ring14` | `SapphireRuby` |

PoB item text uses these suffixed names (e.g. Ghoul Track's variants are `Two-Toned Boots (Armour/Evasion)` …). Either add these six keys by hand in the generator, or read PoB's `Data/Bases/*.lua` (`itemBases["<name>"] = { baseId = "…"`) and key the map by PoB base name through `baseId`. PoB is MIT, and its data files carry the same "Item data (c) Grinding Gear Games" header as RePoE's. A lookup that misses can also strip a trailing ` (…)` and retry, which lands on the first variant's picture.

## 3. Uniques → art path

### Sources considered

| Source | Has art? | Licence | Verdict |
|---|---|---|---|
| **RePoE `uniques.json`** | Yes: `name`, `item_class`, `is_alternate_art`, `visual_identity.dds_file` | MIT code; data owned by GGG, use per GGG's terms (`LICENSE.md`) | **Use this.** Same source and terms as gem-icons. |
| PoB `src/Data/Uniques/*.lua` | **No.** Item text only (name, base, mods). | MIT; data "(c) Grinding Gear Games" | Useful only to check coverage. |
| poewiki cargo | Yes (wiki-hosted images and art paths) | CC BY-NC-SA 3.0 ("NonCommercial", "ShareAlike") | Not compatible with redistribution inside a GPLv3 app, and not a primary source. Skip. |
| poe.ninja | Icon URLs in its own API | No published data licence; a third-party service | Not needed; would add a runtime dependency. Skip. |

### RePoE `uniques.json`

```json
"0": { "id": "Kaom's Primacy", "name": "Kaom's Primacy", "item_class": "Axe", "is_alternate_art": false,
       "inventory_width": 2, "inventory_height": 4,
       "visual_identity": { "dds_file": "Art/2DItems/Weapons/TwoHandWeapons/TwoHandAxes/TwoHandAxe11Unique.dds", "id": "UniqueTwoHandAxe1" } }
```

- 1,569 entries. 127 are alternate art (`is_alternate_art: true`, e.g. race-reward versions): skip them. 1,393 distinct names remain.
- **Coverage against PoB:** all 1,318 uniques in PoB's 22 `Uniques/*.lua` files (amulet … wand, flask, tincture, graft, jewel) have a matching `name`. The only miss in the scan was a parsing artefact (`Item Class: Jewels`), not a unique.
- Test-build uniques: `Kalandra's Touch` → `Art/2DItems/Rings/MirrorRing`, `Rational Doctrine` → `Art/2DItems/Jewels/UberCortexJewel`, `Watcher's Eye` → `Art/2DItems/Jewels/ElderJewel`, `The Red Dream` → `Art/2DItems/Jewels/TheRedDream`, `Cloak of Flame` → `…/BodyArmours/BodyInt1Aunique`, `Immortal Flesh` → `Art/2DItems/Belts/ImmortalFlesh`, `Nebulis` → `…/Scepters/SceptreOfMemories`. All resolve.
- **Foulborn uniques** are not separate entries (no `Foulborn` name in `uniques.json`). PoB names them `Foulborn The Red Dream` (`pob-items.md`), so strip a leading `Foulborn ` before the lookup. `Replica …` uniques are their own entries.
- **Uniques with several pictures (11 names):** `Grand Spectrum` (9), `Precursor's Emblem` (7), `Impresence` (5), `Doryani's Delusion` (3), `Combat Focus` (3), `The Beachhead` (3) and a few more. The picture depends on the variant (element, base). Taking the first is acceptable. Matching by variant is possible but needs per-unique rules, so it is not worth it now.

### Is a generated offline map practical?

Yes. Same shape as `gem-icons.js`: lowercase name → art path without `.dds`.

| Map | Entries | Compact JSON |
|---|---|---|
| Bases, gear classes + grafts, not `unreleased` | ~1,093 | ~69 kB |
| Bases, every class (incl. currency, maps…) | ~3,750 | ~248 kB |
| Uniques, no alternate art | 1,393 | ~88 kB |

Gear-only bases plus uniques is about 157 kB, roughly three times gem-icons.js. It can be one file (`item-icons.js` with `{bases, uniques}`) or two. The generator reads the same two RePoE files the gem script already downloads (`base_items.json`) plus `uniques.json`, and needs a rerun each patch, like gem-icons. A runtime fetch of RePoE instead would add a network dependency on a third-party host, for no gain.

## 4. Class and ascendancy portraits

### No standalone files

The tree data's `extraImages` names `Art/2DArt/BaseClassIllustrations/Str.png` … `DexInt.png`, but `https://web.poecdn.com/image/Art/2DArt/BaseClassIllustrations/Str.png` returns **404**, as did several guessed paths (`…/AscendancyClassIllustrations/Juggernaut.png`, `ladder/classes/…`, `character-window/ascendancy/…`). There is no stable per-ascendancy picture URL on web.poecdn.com.

### Ascendancy portraits: the `ascendancy` sprite sheet

GGG's `data.json` `sprites.ascendancy` has one sheet per zoom level:

| Zoom | Sheet (3.30.0) | Sheet size | Portrait size |
|---|---|---|---|
| 0.1246 | `https://web.poecdn.com/image/passive-skill/ascendancy-0.webp?7ebf9d8b` | 863 × 863, 81 kB | ~161 px |
| 0.2109 | `…/ascendancy-1.webp?00a75b83` | 1466 × 1466 | 274 px |
| 0.2972 | `…/ascendancy-2.webp?2643236f` | 2068 × 2068 | |
| 0.3835 | `…/ascendancy-3.webp?b2dbca88` | 2668 × 2668, 456 kB | 498 px |
| 0.5 | `…/ascendancy-4.webp?22bd887d` | 3480 × 3480 | |

All five sheets return `200 image/webp`. `coords` names a square for each ascendancy, `Classes<id>`: `ClassesJuggernaut {x:918, y:274, w:274, h:274}` at zoom 0.2109, and the same for every ascendancy plus `ClassesAlternate`. Each square is a round illustration (the ascendancy's character in a circular frame), checked by viewing `ascendancy-1.webp`. It is the art drawn behind each ascendancy cluster on the tree.

- **Scion is the exception.** `ClassesAscendant`, `ClassesReliquarian` and `ClassesLuminary` are larger (322 px at 0.2109) plain ornamental plates with no character on them. For Scion, use the class portrait below.
- **Ids are not always names.** `classes[].ascendancies[]` has `id` and `name`, and they differ for Ranger's `id: "Raider"`, `name: "Warden"`. The sprite key uses `id` (`ClassesRaider`). PoB's `<Build ascendClassName>` (`pob-build-codes.md`) holds the displayed name, so match it against `name` and then use `Classes<id>`.
- **Bloodlines** (`alternate_ascendancies`: `Warden` of the Maji, `Warlock`, `Primalist`, the league bloodlines) have their own sprite groups (`azmeriBloodline`, `oshabiBloodline`, …) on `https://web.poecdn.com/image/passive-skill/bloodline-<n>.webp` (`200 image/webp`), keyed `ClassesWarden`, `ClassesOshabi`, ….
- The `?hash` and sometimes the layout change with each tree release, so read sheet URL and rect from `data.json` at generation time, as `scripts/extract_tree_art.py` already does for the Tree section. For a header portrait, zoom 0 (81 kB sheet, ~161 px portraits) is enough; zoom 3 means a 456 kB download for one 498 px circle.

### Class portraits: the `startNode` sprites

`sprites.startNode` (`https://web.poecdn.com/image/passive-skill/group-background-<n>.png`) holds `centermarauder`, `centerranger`, `centerwitch`, `centerduelist`, `centertemplar`, `centershadow`, `centerscion`: the class start medallion with a small face of the class in the middle and the three attribute rings. `ui/tree-art.json` already carries these under `named` (zoom 0.3835, 241 × 222 px). Use it for a build with no ascendancy, and for Scion.

### Recommendation

Extend `scripts/extract_tree_art.py` (or a sibling) to also write the `ascendancy` (and bloodline) sheet URL and the `Classes*` rects for a low zoom level into `tree-art.json`. The header draws the rect as a CSS background (`background-image`, `background-position`, `background-size`) and falls back to the `center<class>` sprite, then to no picture. This stays inside the 2026-12-02 Brand Commitment exception ("the Main window's Tree section draws the passive tree with GGG's tree sprite sheets"), but a portrait in the **build header** is a new place for GGG art, so the owner should confirm it, as they did for gem pictures and tree sprites.

## 5. The profile's `icon` URLs

Live `get-items` capture, 2026-12-09, 16 equipped items:

```
https://web.poecdn.com/gen/image/WzI1LDE0LHsiZiI6IjJESXRlbXMvQXJtb3Vycy9Cb2R5QXJtb3Vycy9Cb2R5U3RyMUMiLCJ3IjoyLCJoIjozLCJzY2FsZSI6MX1d/94a3d5d98e/BodyStr1C.png
```

- Path: `/gen/image/<segment>/<signature>/<file name>.png`.
- `<segment>` is unpadded base64url JSON: `[25,14,{"f":"2DItems/Armours/BodyArmours/BodyStr1C","w":2,"h":3,"scale":1}]`. Flasks use `[9,14,{…,"level":1}]` and gems `[30,14,{…}]`. `w`/`h` are inventory cells. `f` with an `Art/` prefix is the RePoE art path.
- `<signature>` is 10 hex characters. With a wrong signature (`0000000000`) the server returns **404**, so the app cannot make its own `gen/image` URLs for PoB items.
- The file name is URL-encoded (`Ahn%20Artifact.png` for Aul's Uprising).
- **Comparison with RePoE:** for 15 of 16 items, `"Art/" + f + ".dds"` equals the RePoE art for the unique's name (`frameType` 3) or the base type: Forbidden Taste → `Flasks/PhantomBlood`, Aul's Uprising → `Amulets/Ahn Artifact`, Viper Etcher (rare Karui Chopper) → `TwoHandAxes/TwoHandAxe2`, Quicksilver Flask → `Flasks/sprint`, and so on. The one difference was Ghoul Track on `Two-Toned Boots`: the profile says `TwoTonedBoots2B` (Armour/Evasion), a name-only lookup gives `TwoTonedBoots`. That is the duplicate-name case in section 2.
- The rendered sizes differ: `gen/image` serves a composed picture at 47 px per cell (flask 47 × 94, body armour 94 × 141). The plain `/image/Art/….png` is 78 px per cell (body armour 156 × 234, ring 82 × 82, belt 156 × 78).
- The profile icon also shows the Character's actual picture (variant, skin). For the Character's own items prefer it, as the Gems section already does (`own || art`).

## 6. Things the renderer needs to know

- **Flask pictures are three-frame strips.** `/image/Art/2DItems/Flasks/*.png` is 234 × 156: the adornment/rim, the empty glass, and the liquid, side by side, 78 × 156 each. The game draws them on top of each other, like the gem strips `gemFrames` handles in `main.html`. But `gemFrames` counts frames as `round(width / height)`, which gives 2 for a flask (234/156 = 1.5). For flasks, the frame width is `height × w / h` cells (78 for a 1 × 2 flask), so frames = `width / (height / 2)` = 3. Body armour, rings, belts, weapons and jewels sampled are single pictures at 78 px per cell.
- **Spaces in art paths.** Some paths have spaces (`Art/2DItems/Amulets/Ahn Artifact`). `esc()` in an attribute keeps it valid, but encode the space (`%20`) to be safe.
- **Missing art is a clean 404.** `https://web.poecdn.com/image/Art/2DItems/Rings/DoesNotExist123.png` returns `404 text/plain`, so `onerror` fires reliably. No placeholder image comes back.

## 7. Fallback when there is no picture

| Case | What happens | Handling |
|---|---|---|
| Unique newer than the map | Name lookup misses | Fall back to the base's art (the unique's base line is always known). |
| Rare/magic/normal with a known base | Base lookup | Base art. Rares named "New Item" (templates) get their base's picture, which is what the player will buy. |
| Base with a PoB `(…)` suffix not in the map | Exact lookup misses | Retry with the suffix stripped. |
| Base newer than the map | Both lookups miss | App-drawn slot silhouette or empty frame in the slot's cell size (`w × h`). No GGG art, so nothing to load. |
| Unknown base in the PoB code | PoB drops the item at load (`pob-items.md`, `ItemsTab.lua:1351`) | Same as an empty slot. |
| Image server down / offline | `onerror` | Same silhouette as above. |
| Character's own item (profile) | Has `icon` | Use it first. |

The size fields in RePoE (`inventory_width`, `inventory_height`) let the layout reserve the right cell shape before the picture loads.

## 8. Recommended approach

1. Add `scripts/extract_item_icons.py` modelled on `extract_gem_icons.py`. Input: RePoE `base_items.json` and `uniques.json` (optionally PoB `Data/Bases/*.lua` for the suffixed names). Output: `ui/item-icons.js` with `window.ItemIcons = {bases: {…}, uniques: {…}}`, lowercase name → art path without `.dds`. Bases: gear item classes plus `RemovedItem` grafts, skip `unreleased`, first entry per name wins, add the six PoB `(…)` names. Uniques: skip `is_alternate_art`, first entry per name wins.
2. In the Items section: Character `icon` if present → `uniques[name minus "Foulborn "]` → `bases[base]` → `bases[base minus " (…)"]` → app-drawn silhouette. Load `https://web.poecdn.com/image/<path>.png`. Handle flask strips (3 frames).
3. Extend `extract_tree_art.py` to carry the `ascendancy`/bloodline sheet URL and `Classes*` rects (low zoom) into `tree-art.json`. The header shows the ascendancy rect, else the `center<class>` start sprite.
4. Ask the owner to extend the Brand Commitment exceptions to item pictures in the Items section and the portrait in the build header (both loaded from GGG's image server, never bundled).
