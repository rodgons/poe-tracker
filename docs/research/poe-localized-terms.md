# Path of Exile's official pt-BR and Spanish words, and where to get localized game names

*Path of Exile 1 · research for issue #99 (map #97) · checked 2026-11-29 against game patch 3.30.0.4.3*

**Question.** (1) Which words do GGG's official Brazilian Portuguese and Spanish clients use for the game terms our interface shows? (2) Can the app get localized game data (gem, passive node, area, quest, item base names) from a usable source, and under what terms?

## Sources

Everything below was read directly from GGG's own data. Nothing comes from a wiki or a fan translation.

- **Game client strings (main source).** The game's localized `.dat` tables, exported from GGG's patch CDN for patch `3.30.0.4.3` (the current one in [poe-tool-dev/latest-patch-version](https://raw.githubusercontent.com/poe-tool-dev/latest-patch-version/main/latest.txt)). I used [`pathofexile-dat`](https://www.npmjs.com/package/pathofexile-dat) 16.0.1 (MIT, by SnosMe, the poe-dat-viewer author) and the [dat-schema](https://github.com/poe-tool-dev/dat-schema) `schema.min.json`. The client ships `Data/Portuguese/*` and `Data/Spanish/*` next to English, with the **same row order and the same `Id`s**. Tables read: `ClientStrings` (8,650 UI strings), `WorldAreas`, `Quest`, `Characters`, `Ascendancy`, `ItemClasses`, `BaseItemTypes`, `PassiveSkills`. Below, a string id such as `ClientStrings:MapLegendTown` points to the row.
- **br. and es.pathofexile.com.**
  - The trade data endpoints `https://{www,br,es}.pathofexile.com/api/trade/data/{filters,items,static,stats}`, fetched 2026-11-29 (one request each).
  - The passive tree page `https://{br,es}.pathofexile.com/passive-skill-tree`. It embeds `var passiveSkillTreeData = {…}`, the same schema as `grindinggear/skilltree-export` `data.json`, with every name and stat line translated. It has 3,462 nodes, and all their keys match the English page.
- **Terms.**
  - GGG [developer docs](https://www.pathofexile.com/developer/docs) and [data exports](https://www.pathofexile.com/developer/docs/data).
  - The [Terms of Use](https://www.pathofexile.com/legal/terms-of-use-and-privacy-policy).
  - The [RePoE fork](https://github.com/repoe-fork/repoe) `LICENSE.md` and its published data at <https://repoe-fork.github.io/>.

## 1. Short answer

- **The words exist and are easy to get.** GGG ships full pt-BR and Spanish clients, and every term our UI uses has an official translation (table in §2). The best single source is GGG's own in-game glossary (`ClientStrings:TutorialPanelGlossarySubtitle1…120`). It defines Act, Ascendancy, Flask, Gem, Hideout, Jewel, Labyrinth, Level, Link, Passive Skill, Quest, Skill Gem, Socket, Support Gem, Town and Waypoint in all three languages.
- **Key differences from a naive translation.**
  - pt-BR: Waypoint = **Marcador**, Hideout = **Refúgio**, Quest = **Missão**, Ascendancy = **Ascensão** (in the client), Refund = **Restituir**, Cluster Jewel = **Joia Ramificadora**, Socket = **Encaixe**.
  - Spanish: Waypoint = **Transportador**, Hideout = **Guarida**, Town = **Pueblo**, Socket = **Engarce**, Support Gem = **Gema de asistencia**, Refund = **Reintegrar**, Respec point = **punto de reasignación**, Cluster Jewel = **Joya ramificadora**, Stash = **Alijo**.
  - Some class and ascendancy names are left in English: pt-BR keeps *Marauder* and *Berserker*, Spanish keeps *Berserker*.
- **GGG is not consistent with itself.** The client, the tree page and the trade site sometimes disagree (§3). Use the **client strings** as the reference, because players see those in game.
- **Localized game data: yes.** Every name is keyed by the same ids the app already uses, so we can join it without matching names:
  - **RePoE fork** (already our passive-id source, see [passive-tree-data.md](passive-tree-data.md)) publishes `https://repoe-fork.github.io/Portuguese/…` and `…/Spanish/…`. Each folder has the same files as English: `passive_skill_trees/Default.json`, `world_areas.json`, `gems.json`, `base_items.json`, `characters.json`, `item_classes.json`, `stat_translations.json`… They are rebuilt per patch (exported version `3.30.0.4.3`). Checked examples:
    - Hash 6799 (`aura_effect_reservation_cost_notable1558`) is *Carisma* in both languages.
    - `1_1_1` is *Costa do Crepúsculo* in pt-BR.
    - `characters.json` gives *Merodeador* in Spanish.
  - The **game files** themselves can be exported with `pathofexile-dat` (`"translations": ["English","Portuguese","Spanish"]`). This gives the same data plus all 8,650 UI strings.
  - The **br./es. tree page** embeds a fully translated tree, but only as a script variable in HTML. It is not an API.
  - The **trade data endpoints** are translated, but the `items` list has **no ids** and different lengths per language (gems: 876 EN / 874 BR / 876 ES), so it can't be joined safely. `stats` is keyed by stat id. The endpoints are also undocumented (see terms).
  - **Path of Building** ships no localization. I found no "Portuguese"/"Spanish" in a GitHub code search of the repo, so it is not a source.
- **Terms: all of this text is GGG's intellectual property, and there is no explicit licence for it.**
  - RePoE's code is MIT, but its `LICENSE.md` says: *"Contents of generated files (all files in the `data` directory) are owned by Grinding Gear Games and shall not be used or published without being in accordance with their terms of use."*
  - GGG's data-exports page says: *"We do not officially provide access to any in-game data outside of our supported APIs"*. The only exports it lists are the English passive and atlas tree repos.
  - The developer docs say: *"It is against our Terms of Use (section 7i) to reverse-engineer endpoints outside of this documentation"*, and *"As a general rule, we cannot allow our Intellectual Property to be used to generate commercial revenue."*
  - The ToS limits use to *"personal and non-commercial use"* (§6) and bans *"data gathering and extraction tools… to extract information from the Website"* (§7.6).
  - **So:** the app already bundles English names taken from RePoE and the game data. Bundling the pt-BR/es names from the same source carries the same (tolerated, unlicensed) status. This is a judgement, not a legal opinion. Keep the app free and non-commercial, show GGG's *"This product isn't affiliated with or endorsed by Grinding Gear Games in any way."* notice, and don't scrape the trade site or tree page at runtime.

## 2. Term table

**pt-BR** = `Data/Portuguese`, **es** = `Data/Spanish` (patch 3.30.0.4.3). The *Source* column gives the string id. Unless it says otherwise, the id is in `ClientStrings`, and "Glossary N" means `TutorialPanelGlossarySubtitleN`, GGG's in-game glossary.

| English (our UI) | pt-BR (official) | es (official) | Source |
|---|---|---|---|
| Passive Skill | Habilidade Passiva | Habilidad pasiva | Glossary 69 |
| Passive Skill Tree | Árvore de Habilidades Passivas (tutorial panel: *Árvore de Passivas*) | Árbol de habilidades pasivas | `ActionOpenPassivePanel`, `TutorialPanelPassiveTree` |
| Passive tree (short) | Árvore de Passivas | Árbol de pasivas | `PelagicPearlSlotTypePassiveTree` |
| Passive Skill Point(s) | Ponto(s) de Habilidade(s) Passiva(s) | punto(s) de habilidades pasivas | `PassiveInfoTotal`, `PassiveInfoLevel`, `PassiveInfoQuestTotal`; tree node stat *"Concede 1 Ponto de Habilidade Passiva"* / *"Otorga 1 punto de habilidades pasivas"* |
| "… from character level" / "… from quests" | *pelo nível do personagem* / *por missões* | *de nivel de personaje* / *por misiones* | `PassiveInfoLevel`, `PassiveInfoQuestTotal` |
| Allocated | alocado(s) | asignado(s) | `PassiveInfoTotal` |
| Allocates (anoint) | Atribui | Asigna | trade `stats` `enchant.stat_2954116742` |
| Ascendancy | **Ascensão** | Ascendencia | Glossary 7 |
| Ascendancy Classes | Classes Ascendentes | Clases de Ascendencia | `TutorialPanelAscendancies` |
| Ascendancy (Skill) Points | Pontos de (Habilidade de) Ascensão | puntos de (habilidades de) ascendencia | `PassiveInfoAscendancy`, `PassiveTreeAscendancyPointsLeft` |
| Ascend (button) | Ascender | Ascender | `AscendancyClassSelectorWindowSelectButton` |
| Trial of Ascendancy | Provação de Ascensão | Prueba de Ascendencia | `ObjectDisplayTextLabyrinthTrialDoor` |
| Labyrinth | Labirinto | Laberinto | Glossary 45, `LabyrinthWindowName` |
| The Lord's Labyrinth (quest) | O Labirinto do Lorde | El Laberinto del Señor | `Quest:labyrinth_a1` |
| Labyrinth Trial | Provação do Labirinto | prueba del Laberinto | `MissionTrackMapCompleteLabTrial` |
| Gem | Gema | Gema | Glossary 34 |
| Skill Gem | Gema de Habilidade | Gema de habilidad | Glossary 84; `ItemClasses:Active Skill Gem` (*Gemas de Habilidades* / *Gemas de habilidad*) |
| Support Gem | Gema de Suporte | Gema de asistencia | Glossary 91; `ItemClasses:Support Skill Gem` |
| "X Support" (gem name) | *Suporte: X* (prefix) | *Asistencia de X* | `BaseItemTypes:…/SupportGemAddedFireDamage`: *Suporte: Dano Adicional de Fogo* / *Asistencia de Daño de fuego agregado* |
| Gem Level | Nível da Gema | Nivel de la gema | `SortMethodCurrentLevel` |
| Socket(s) | Encaixe(s) | Engarce(s) | Glossary 85, `ItemDisplayStringSockets` |
| Link (noun) | Conexão | Vínculo | Glossary 50 |
| linked (socket) | (encaixe) conectado | (engarce) vinculado | `TutorialSupportGemOnCursor` |
| 6-linked | com 6 encaixes conectados | con seis vínculos | `MicrotransactionFusingEffectCongratulatePlayerButtonPopup` |
| Flask(s) | Frasco(s) | Frasco(s) | Glossary 33, `TutorialPanelFlasks` |
| Life / Mana / Utility Flask | Frasco de Vida / de Mana / de Utilidade | Frasco de vida / de maná / de utilidad | `ItemClasses` |
| Jewel(s) | Joia(s) | Joya(s) | Glossary 42, `ItemClasses:Jewel` |
| Abyss Jewel | Joia Abissal | Joya de abismo | `ItemClasses:AbyssJewel` |
| Cluster Jewel | **Joia Ramificadora** | Joya ramificadora | `BaseItemTypes:…/JewelPassiveTreeExpansionLarge` (*Joia Ramificadora Grande* / *Joya ramificadora grande*), `PassiveNodeExpansionJewelRadiusWarning` |
| Jewel Socket (tree) | Encaixe de Joia | Engarce de joya | tree node *Small Jewel Socket*: *Encaixe de Joia Pequena* / *Engarce de joya pequeño* |
| Keystone / Notable / Mastery | Passiva Angular / Notável / Maestria | Piedra angular / Notable / Maestría | Glossary 44, 64; tree node *Elemental Mastery* |
| Waypoint | **Marcador** | **Transportador** | Glossary 104, `ObjectDisplayTextWaypoint` |
| Town | **Vila** (map legend, Town Portal, revive); the glossary says *Cidade* | Pueblo | `MapLegendTown`, `ObjectDisplayTextTownPortal` (*Portal da Vila*), `HUDDeathMessageResurrectInTownButton` (*Reviver na Vila*); Glossary 95 (*Cidade* / *Pueblo*) |
| Hideout | Refúgio | Guarida | Glossary 37, `MapLegendHideout` |
| Act (N) | Ato {0} | Acto {0} | Glossary 1, `WorldPanelAct` |
| Epilogue | Epílogo | Epílogo | `EpilogueActName2` |
| Quest | Missão | Misión | Glossary 76, `ItemDisplayStringQuest` |
| Quest reward | Recompensa da Missão | recompensa de misión | `QuestRewardWindowPreviewTitle` |
| Bandit(s) | Bandido(s) | bandido(s) | `BanditVoting`; quests below |
| Deal with the Bandits (quest) | Lidando com os Bandidos | Encárgate de los bandidos | `Quest:a2q7` |
| Kraityn / Alira / Oak | O Lorde Bandido Kraityn / A Lorde Bandido Alira / O Lorde Bandido Oak | El Señor Bandido Kraityn / La Señora Bandida Alira / El Señor Bandido Oak | `Quest:a2q1…a2q3` (the names themselves are not translated) |
| Refund (passives) | Restituir (*Restituir Passivas*, *Restituir Tudo*) | Reintegrar (*Reintegrar pasivas*, *Reintegrar todo*) | `PassiveTreeRefundMode`, `AtlasPassiveTreeRespecAllForGoldButton` |
| Refund points left | Restituição(ões) Restante(s) | punto(s) de reintegro | `PassiveTreeRefundsLeft` |
| Passive Respec Point | Ponto de Restituição de Passiva(s) | punto de reasignación de pasivas | `GainLoseRespec`, `ItemFunction2RespecPoints` |
| Orb of Regret | Orbe do Remorso | Orbe de arrepentimiento | `BaseItemTypes:…/CurrencyPassiveRefund`; same in trade `static` |
| Book of Skill / Book of Reform | Livro de Habilidade / Livro da Reforma | Libro de habilidades / Libro de Reforma | `ItemDescriptionBook2RespecPoints`, `ItemDescriptionBanditRespecAlira` |
| Level | Nível | Nivel | Glossary 47, `Level` |
| Character Level | nível do personagem | nivel del personaje | `PassiveInfoLevel`; trade stat *+# ao nível do personagem* |
| Area Level / Monster Level / Item Level | Nível da Área / Nível dos Monstros / Nível do Item | Nivel del área / Nivel de los monstruos / Nivel de objeto | `ItemDisplayItemisedAreaLevel`, `RitualStoneLevel`, `ItemDisplayStringItemLevel` |
| "X is now level N" | {0} agora está no nível {1} | {0} es ahora nivel {1} | `HUDContactCharacterLevelChanged` |
| Experience | Experiência | Experiencia | `Experience` |
| experience penalty | penalidade de experiência | penalización de experiencia | `HUDDeathMessageReviveAtCheckpointButtonPopup` |
| League | Liga | Liga | `CharacterCreationScreenLeagueButtonText`; `{0} League` = *Liga {0}* / *Liga {0}* |
| Area | Área | Área | `HeistAreaText`; `MapLegendKnownAreaWaypoint` (*Área com Marcador Inativo* / *Área con un transportador inactivo*) |
| Character | Personagem | Personaje | Glossary 16, `CharacterPanelTitle` |
| Class (character class) | Classe do Personagem | Clase de Personaje | trade `filters` *Character Class* |
| Deaths | Mortes | Muertes | `LadderColumnDeaths` |
| Portal / Town Portal | Portal / Portal da Vila | Portal / Portal al Pueblo | `Portal`, `ObjectDisplayTextTownPortal` |
| Stash / Inventory | Baú / Inventário | Alijo / Inventario | Glossary 87, `InventoryPanelTitle` |
| Map Device | Dispositivo de Mapas | Artefacto de mapas | `ObjectDisplayTextMapDevice` |
| Pantheon | Panteão | Panteón | Glossary 67 |

**Classes and ascendancies** (`Characters`, `Ascendancy`; the tree page `classes[]` agrees):

| English | pt-BR | es |
|---|---|---|
| Marauder / Witch / Scion / Ranger / Duelist / Shadow / Templar | Marauder / Bruxa / Herdeira / Caçadora / Duelista / Sombra / Templário | Merodeador / Bruja / Heredera / Exploradora / Duelista / Sombra / Templario |
| Juggernaut / Berserker / Chieftain | Destruidor / Berserker / Chefe Guerreiro | Coloso / Berserker / Jefe de guerra |
| Warden / Deadeye / Pathfinder | Protetora / Atiradora / Desbravadora | Guardabosques / Tiradora / Rastreadora |
| Occultist / Elementalist / Necromancer | Ocultista / Elementalista / Necromante | Ocultista / Elementalista / Nigromante |
| Slayer / Gladiator / Champion | Executor / Gladiador / Campeão | Verdugo / Gladiador / Campeón |
| Inquisitor / Hierophant / Guardian | Inquisidor / Hierofante / Guardião | Inquisidor / Hierofante / Guardián |
| Assassin / Trickster / Saboteur | Assassino / Trapaceiro / Sabotador | Asesino / Embaucador / Saboteador |
| Ascendant / Reliquarian / Luminary | Ascendente / Caçadora de Relíquias / Notável | Ascendiente / Protectora de reliquias / Luminaria |

Female classes take feminine forms in pt-BR and Spanish (Caçadora, Bruxa, Herdeira, Protetora, Exploradora…).

**Sample game names** (same ids in all three languages):

| Kind | Id | English | pt-BR | es |
|---|---|---|---|---|
| Town | `1_1_town` | Lioneye's Watch | Vigília de Lioneye | La vigilancia de Lioneye |
| Town | `1_4_town` | Highgate | Highgate | Atalaya |
| Area | `1_1_1` | The Twilight Strand | Costa do Crepúsculo | El litoral crepuscular |
| Area | `PersonalHideout` | Your Hideout | Seu Refúgio | Tu guarida |
| Quest | `a1q1` | Enemy at the Gate | O Inimigo Bate à Porta | Un enemigo en la puerta |
| Gem | `…/SkillGemFireball` | Fireball | Bola de Fogo | Bola de fuego |
| Passive | hash 6799 | Charisma | Carisma | Carisma |
| Keystone | (tree) | Resolute Technique | Técnica Resoluta | Técnica resuelta |
| Flask | `…/FlaskLife1` | Small Life Flask | Frasco de Vida Pequeno | Frasco de vida pequeño |

## 3. Inconsistencies to know about

GGG's three surfaces don't always agree. Treat the **client** (`ClientStrings` and the named tables) as the reference.

| Term | Client | Elsewhere |
|---|---|---|
| pt-BR Ascendancy | *Ascensão* (glossary, points, trial door, chamber) | *Ascendência*: tree site and trade `stats` (*Provação de Ascendência*) |
| pt-BR Town | *Vila* (map legend, Town Portal, revive button) | *Cidade*: glossary entry 95 |
| pt-BR Cluster Jewel | *Joia Ramificadora* | *Joia de Grupo*: trade `filters` category label |
| pt-BR Orb of Regret | *Orbe do Remorso* (also trade `static`) | *Orbe do Arrependimento*: trade `filters` price list |
| pt-BR Skill Gem filter | *Gema de Habilidade* | *Qualquer Habilidade*: trade `filters` "Skill Gem" option (looks like a mistake) |
| pt-BR Support | *Gema de Suporte*, gem names *Suporte: X* | some stat lines say *gemas de reforço* / *reforço* (`explicit.stat_4154259475`, `imbued.pseudo_built_in_support`) |
| pt-BR Link | glossary *Conexão*; *encaixes conectados* | *Vínculo*/*Vincular* for Link *skills* and account linking (a different meaning) |
| es Waypoint | glossary 104 uses the plural *Transportadores:* | singular *Transportador* everywhere else |

The trade `filters` labels are site UI copy and are the least reliable. The trade `static` and `items` names match the client.

## 4. Localized data sources compared

| Source | What it gives | Keyed by | Practical? | Terms |
|---|---|---|---|---|
| **RePoE fork** `repoe-fork.github.io/{Portuguese,Spanish}/…` | passive trees (`passive_skill_trees/Default.json`, 3,059 passives with `id` + `hash`), `world_areas.json`, `gems.json`, `base_items.json`, `characters.json`, `item_classes.json`, `stat_translations.json`, `mods.json`… | same ids as English RePoE | **Best fit.** We already use English RePoE at build time. The files are large (pt `gems.json` 42 MB, `world_areas.json` 10 MB), so pick fields at build time. | Code MIT. Data "owned by Grinding Gear Games… in accordance with their terms of use" |
| **Game files** via `pathofexile-dat` / poe-dat-viewer / PyPoE | every table incl. `ClientStrings` (all UI strings), `Quest`, `WorldAreas`… | `Id`, same row order across languages | Good for a one-off export of UI words or quest names. It downloads about 90 MB of bundles from GGG's patch CDN. | Tool MIT. Data is GGG IP. Data-mining is covered by ToS §7 (see §1) |
| **br./es. passive-skill-tree page** | full translated tree JSON (same schema as `skilltree-export`), incl. node stats and class/ascendancy names | node hash | Only by scraping HTML. GGG's official `skilltree-export` repo is English only. | Website content, ToS §7.1/§7.6 |
| **br./es. trade API data** (`/api/trade/data/*`) | item category labels, base/gem/unique names, currency, stat texts; anoint stat options give translated notable names keyed by hash | `stats`/`static`: id. `items`: **none** | Not safely joinable for items. Undocumented. | Developer docs: reverse-engineering undocumented endpoints is against ToS |
| **GGG skilltree-export** (official data export) | English tree only | hash | n/a for localization | No licence file (`license: null`) |
| **Path of Building** | English only | — | No | — |

## 5. Implications for the app

- Base the pt-BR/es UI glossary on the §2 table. Note in `GLOSSARY.md` that GGG's client wording wins over our own.
- For game names (areas, quests, gems, passives, classes), add a build step that pulls the pt-BR/es RePoE files for the same patch as the English ones and keeps only `{id → name}`. Joins are by id or hash, so no name matching is needed.
- Labels that come from the Client log are already in the client's language (see [client-log-areas.md](client-log-areas.md)). Keep detection on language-independent lines (`Generating level … area "<id>"`, passive `id:`).

## Unverified / not checked

- Whether GGG has ever granted or refused permission for third-party tools to redistribute localized names. Nothing in the docs or ToS addresses translations specifically.
- Whether GGG's Spanish targets Spain or Latin America. The site is a single `es.` locale, and I found no statement either way.
- The PoB check was a GitHub code search only, not a full clone.
- Other tools that ship localized data (e.g. poe.ninja's 10-language support) were not checked: its announcement page returned 403.
