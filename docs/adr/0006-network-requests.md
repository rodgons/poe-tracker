# Every network request has a named host and a reason

Players run this beside a game whose terms they worry about, so what the app sends and where must be short enough to list. It contacts only the hosts below, each for one purpose, and has no telemetry or server of its own. A new host, or a new occasion for an old one, is a change to this list and to the README's Ground rules.

| Host | What for | When |
| --- | --- | --- |
| `www.pathofexile.com` (`character-window`, `api/leagues`) | the player's own public profile (characters, passives, gear) and the league list | passives: at setup, on Re-sync, and on an area change that has a Pending refund or unconfirmed points to settle. Gear: at Save, Re-sync and a Loadout switch, and otherwise at most once a minute (area changes, opening the Gems section or Gem panel). Leagues: when the Items section opens without a known league, until it has one |
| `pobb.in`, `pastebin.com` | the Build behind a link | when the player loads or imports that link; once more at launch or a Loadout switch for a Build saved before its gems or items were kept |
| `web.poecdn.com` | GGG's pictures ([0010](0010-ggg-art-only-from-ggg.md)) | when first drawn, then from the disk |
| `poe.ninja` | prices | only on Check prices, at most once every five minutes a league ([0003](0003-poe-ninja-prices.md)) |
| `github.com` | the signed update feed and the update | at launch and every half hour ([0011](0011-updates-and-releases.md)) |

Trade links and Cyclon's notes open in the player's browser; the app itself never calls those pages, and `open_link` refuses any other address.

## Consequences

- An import that fails (a private profile, no connection) says so and leaves what the app knew. Everything but importing, pictures, prices and updates works offline.
- An answer that arrives after the player moved to another Loadout is dropped, not applied to the wrong one (`App::epoch`).
