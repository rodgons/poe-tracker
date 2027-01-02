# Random play against written rules, on the core without its windows

The app's hard bugs come from order: a point, a game restart, a click and another Character's level-up, each fine alone. Unit tests check the orders someone thought of. We added [Bombadil](https://github.com/antithesishq/bombadil), a property-based tester, which plays at random and checks rules that must always hold (`tests/fuzz/app.spec.ts`), each one taken from the glossary, the README or these ADRs. `pnpm fuzz` runs it, and the `build` workflow plays two minutes before every release: a broken rule stops it.

Bombadil tests web pages and terminals, and the app is neither. Its `external` mode drives anything that speaks a small JSON protocol, so `core/examples/fuzz_driver.rs` holds the real `core::app` state behind a `Host` with no windows, writes it Client log lines and calls the actions the windows call. Driving the GPUI windows by screen was rejected: it needs a display and is far slower, and the rules are in the core.

## Considered options

- **Rust property tests (`proptest`)**: no extra tool, but we'd write the sequence generation, the rules over time and the trace viewer ourselves.
- **The website's demo in a browser**: what Bombadil does best, but the demo isn't the app.

## Consequences

- A broken rule is a bug in the app or in the rule. Find out which; never loosen the rule just to pass. A bug fixed this way also gets a unit test in `core`, which is quicker and runs on every build.
- A new action in `core::app` gets an action in the driver, and a new rule in the glossary a property in the specification.
- The driver sets no account and loads only the bundled build, so it never uses the network. Imports, prices, updates, hot keys and everything drawn are outside it: unit tests, or the owner on macOS, cover those.
- `external` is experimental, so the version may need the driver changed when it's raised. It has no Windows build.
