# What a Portuguese or Spanish client writes to Client.txt

Research for issue #98 (map #97, multi-language interface). Covers PoE1 `Client.txt` only. Builds on
[client-log-areas.md](client-log-areas.md) §5, which covered German and Japanese but had no real
non-English log.

## Answer in brief

Of the four line types `clientlog.rs` matches, **only the level-up line changes** in Brazilian
Portuguese and Spanish, and real log lines show its exact text. The area line that the app actually
uses (`Generating level …`) holds no player-facing text, and every multi-language tool parses it with
one English pattern. The passive allocation lines are **unknown**: no non-English sample was found.

| Line the app matches (`clientlog.rs`) | Event | English | pt-BR | es | Status |
|---|---|---|---|---|---|
| `Generating level N area "<id>" with seed S` (`DEBUG`) | `Entered` | as shown | same (inferred) | same (inferred) | **unchanged**, strongly inferred (§2) |
| `: <Char> (<Class>) is now level N` | `LevelUp` | `: Some_Char (Inquisitor) is now level 80` | `: gagasw (Templário) chegou no nível 2` | `: asdsagqwgyx (Templario) es ahora nivel 2` | **translated** (real lines, §1) |
| `Successfully allocated passive skill id: <id>, name: <Name>` | `Allocated` | as shown | ? | ? | **unknown** (§3) |
| `Successfully unallocated passive skill id: <id>, name: <Name>` | `Unallocated` | as shown | ? | ? | **unknown** (§3) |

Lines the app reads only to ignore them, or no longer reads:

| Line | English | pt-BR | es | Status |
|---|---|---|---|---|
| Area entered (chat) | `: You have entered The Twilight Strand.` | `: <<set:F>><<set:S>><<set:FS>>Você entrou em: Vigília de Lioneye` | `: <<set:M>><<set:S>><<set:MS>>Has entrado a El Litoral Crepuscular` | **translated**, different shape: grammatical-gender tags, a colon in pt-BR, no full stop. The app no longer uses this line. |
| `[SCENE] Set Source [<Name>]` | area name | translated name (inferred) | translated name (inferred) | not used by the app |

**What the app would miss today on a pt-BR or es client:** every `LevelUp`. Then:

- it never learns which Character is playing (`app.playing`),
- it doesn't follow a switch to another Character that has its own Loadout,
- it never updates the Guide's character level (`guide.level`).

Area tracking (Guide steps, Zone layout seeds, gem import, settling Pending refunds) depends only on
the Generating line, so it should keep working. Passive ticking works too, provided the
`Successfully (un)allocated` lines stay in English, which is unverified.

## 1. Primary evidence: real pt-BR and es log lines

**poe-log-events** (moepmoep12, TypeScript, "Support all languages" in its README) has test
fixtures copied from real `Client.txt` files with 2022 timestamps. One fixture comes from a pt-BR
client (`[INFO Client 46888]`), another from an es client (`[INFO Client 82104]`). It also ships one
regex per language for each chat line.
Sources: [`tests/resources/Messages.json`](https://github.com/moepmoep12/poe-log-events/blob/master/tests/resources/Messages.json),
[`src/resources/Regex.json`](https://github.com/moepmoep12/poe-log-events/blob/master/src/resources/Regex.json).

Brazilian Portuguese (verbatim from the fixtures):

```
2022/10/12 13:46:10 2345342453 cff943d8 [INFO Client 46888] : gagasw (Templário) chegou no nível 2
2022/10/12 13:46:19 2345351921 cff943d8 [INFO Client 46888] : <<set:F>><<set:S>><<set:FS>>Você entrou em: Vigília de Lioneye
2022/10/12 13:51:01 2345634078 cff943d8 [INFO Client 46888] : gagasw entrou na área
2022/10/12 13:51:01 2345634078 cff943d8 [INFO Client 46888] : gagasw saiu da área
2022/10/12 13:46:53 2345386078 cff943d8 [INFO Client 46888] : gagasw foi morto.
2022/10/12 13:59:18 2346130265 cff943d8 [INFO Client 46888] : Você morreu 21 vezes.
```

Spanish (verbatim from the fixtures):

```
2022/10/12 14:16:38 2347170468 cff943d8 [INFO Client 82104] : asdsagqwgyx (Templario) es ahora nivel 2
2022/10/12 14:15:16 2347088500 cff943d8 [INFO Client 82104] : <<set:M>><<set:S>><<set:MS>>Has entrado a El Litoral Crepuscular
2022/10/12 14:15:16 2347088500 cff943d8 [INFO Client 82104] : xyz se unió al área
2022/10/12 14:15:16 2347088500 cff943d8 [INFO Client 82104] : xyz abandonó el área
2022/10/12 14:18:21 2347273593 cff943d8 [INFO Client 82104] : Has muerto 21 veces.
```

The library's level-up regexes agree with these lines:

| Lang | `level` regex in `Regex.json` |
|---|---|
| en | `(?<name>\S+) \((?<class>\S+)\) is now level (?<level>[0-9]+)` |
| pt-BR | `(?<name>\S+) \((?<class>\S+)\) chegou no nível (?<level>[0-9]+)` |
| es | `(?<name>\S+) \((?<class>\S+)\) es ahora nivel (?<level>[0-9]+)` |

What the samples show:

- The level-up line keeps its shape, `: <Char> (<Class>) <phrase> N`, with ASCII parentheses and no
  full stop. Only the phrase and the class name change (`Templário`, `Templario`). The character
  name is not translated.
- The area chat line changes shape. It starts with `<<set:…>>` gender/number tags, pt-BR puts a colon
  after `Você entrou em`, and neither language ends with a full stop. The zone name is translated.
  Exile-UI's German example shows a third shape (`Ihr habt '…' betreten.`).

A second, independent tool agrees on the area phrase. **Chaos Recipe Enhancer** watches
`Client.txt` for area changes with `"Você entrou em"` (Portuguese) and `"Has entrado a"` (Spanish).
It also lists the hideout words `Refúgio` / `Guarida` and the Rogue Harbour names
`O Porto dos Renegados` / `El Puerto de los renegados`
([`LogWatcherManager.cs`](https://github.com/ChaosRecipeEnhancer/ChaosRecipeEnhancer/blob/main/src/App/ChaosRecipeEnhancer.UI/Services/LogWatcherManager.cs)).

A conflicting source, rated low trust: `crisberrios/exile-ui-es` (no stars, described by its author
as "vibe-coded") maps "You have entered" to `Has entrado en`
([`translations/client.py`](https://github.com/crisberrios/exile-ui-es/blob/master/exile_ui_es/translations/client.py)).
That contradicts the real log line above (`Has entrado a`), so it is disregarded.

## 2. The Generating line: unchanged (strongly inferred)

No pt-BR or es fixture contains a `Generating level` line, and no forum post found one either. The
evidence is indirect but consistent:

- **poe-log-events** has a single `areaGenerated` regex,
  `Generating level (?<level>\d+) area "(?<area>.*)" with seed (?<seed>\d+)`, and uses it for every
  language. Every chat line in the same file, by contrast, has one regex per language (`Regex.json`).
- **Exile-UI** moved every player-facing string into a per-language file (`log_level`, `log_enter`,
  `system_parenthesis`, …), yet still matches `" Generating level "` as a hard-coded English string
  ([`modules/client log.ahk`](https://github.com/Lailloken/Exile-UI/blob/main/modules/client%20log.ahk)
  lines 25 and 369;
  [`data/english/client.txt`](https://github.com/Lailloken/Exile-UI/blob/main/data/english/client.txt)).
- **exile-leveling** follows the route only through `/Generating level \d+ area "(.*?)"/`, with no
  language setting (see [client-log-areas.md](client-log-areas.md) §4).
- The line is a `[DEBUG Client …]` engine line. Its only variable parts are an internal id
  (`1_1_2`, `HideoutBattleground`) and two numbers. None of it is display text.

No real pt-BR or es log was available, so this is inferred, not verified.

## 3. Passive allocation lines: unknown

No source was found that shows `Successfully allocated passive skill id:` in a non-English log.
None of the multi-language tools above parse it (poe-log-events, Exile-UI and Chaos Recipe Enhancer
don't, and Awakened PoE Trade only reads chat). A web search for the exact phrase found nothing.

What can be said:

- The line has no leading `: `, so it is not a chat/system message. The id part
  (`life_regeneration1087`) is internal and almost certainly the same in every language. The English
  framing ("Successfully allocated passive skill id") reads like engine diagnostics, like the
  Generating line, but that is a guess.
- The `name:` part is probably the node's display name, which would then be translated
  (for example `Regeneração de Vida`). That is inferred, not seen.
- **Impact on the app is small either way, if the prefix stays English.** `tree::node_for_log` looks
  the node up by its string id first and uses the name only as a fallback when the id is unknown
  (`src-tauri/src/tree.rs`). A translated name would break only that rare fallback, because it
  compares against the English names in `tree.json`.
- If the prefix is translated, `Allocated` and `Unallocated` would stop firing. Points would no
  longer tick and refunds would no longer go Pending.

## 4. What `clientlog.rs` matches today, and what breaks

`clientlog::parse` (branch `main`, v0.14.1) strips the header up to `"] "`, then tries, in order:

1. `Successfully allocated passive skill id: ` / `Successfully unallocated passive skill id: `,
   split on `, name: ` → `Allocated` / `Unallocated`. **Unknown** on pt-BR/es.
2. `Generating level ` … ` area "` … `"` … `with seed ` → `Entered { area, level, seed }`.
   **Works** (inferred unchanged).
3. `: ` + `rsplit_once(" is now level ")`, with the character name taken before ` (` and required
   to have no spaces → `LevelUp`. **Fails** on pt-BR (`chegou no nível`) and es (`es ahora nivel`).

`guide.rs` matches no log text. It works on the area id from `Entered`, through `guide::advance` and
`route.is_town` (ids `*_town`, `Hideout*`), so it doesn't depend on the client language.

The obvious fix is to accept the three phrases in step 3. The surrounding shape
(`: Name (Class) … N`) is the same, and the class isn't used. That is a design decision for the
map, not part of this note.

## Open points

- Exact pt-BR and es text (if any) of `Successfully allocated/unallocated passive skill id: …, name: …`.
  This needs a real log from a pt-BR or es client: allocate one point, refund it, then grep
  `Client.txt`.
- One real `Generating level` line from a pt-BR or es client, to turn §2 from inferred to confirmed.
- The fixtures are from October 2022. No sign was found that GGG has changed these strings since,
  but a 2026 log wasn't available to check.
