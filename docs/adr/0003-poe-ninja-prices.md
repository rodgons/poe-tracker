# Prices from poe.ninja, only when the player asks

Players asked how much a Build costs. The Items section already opened pathofexile.com trade searches in the browser, but the app itself called no price source: PRODUCT.md limited its requests to the player's own profile, the league list, GGG's images and the update check. We now fetch poe.ninja's public economy data (`poe.ninja/poe1/api/economy/…`) for the Character's league, but only when the player presses **Check prices** in the Items or Gems section, at most once every five minutes. The prices stay in memory, not on disk. They cover uniques (by name and base, with the fewest links poe.ninja lists) and gems (uncorrupted, at the highest level listed up to the one the Build wants, with 20 quality when it wants 20 or more). That's seven requests per check: six categories plus the currency rates for the divine price.

Rares and magic items aren't priced. Their worth is in their mods, and pricing them means calling the trade site's search API, which is rate-limited and noisy. The Trade ↗ buttons cover them. Awakened PoE Trade was considered as the price source for these, but it offers no way for another app to send it an item. Its price check only reads the item the game copies to the clipboard, so the app would have to send keys to the game, which it never does.

## Consequences

- poe.ninja joins the hosts the app contacts ([0006](0006-network-requests.md) has the whole list). If it changes its API, Check prices shows an error, and nothing else in the app breaks.
- Solo Self-Found leagues have no trade, so they get no Check prices button.
- The prices are poe.ninja's, a snapshot of listings, not sales. A price with fewer than 10 listings is marked as a guess, and a unique whose picked mods make it (Watcher's Eye) is shown "from" its base price.
