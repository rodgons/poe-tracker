# Signed updates from GitHub, never mid-game

The builds aren't signed by Apple or Microsoft, so installing by hand is a chore; the app updates itself, as [0004](0004-gpui-over-tauri.md) describes. It installs only what verifies against the public key built into it. At launch a newer version is installed and the app restarts into it, unless a panel is showing: then it waits for the player. After that it checks every half hour but only offers; nothing downloads until **Update now**. Any failure leaves the running version alone.

- **Every version has a CHANGELOG entry**, written for players: it's bundled and shown once as What's new. A test fails without one.
- **The version is in three files** that must agree: `Cargo.toml`, `app/tauri.conf.json` and `package.json`.
- **`task/**` branches publish prereleases, `main` publishes releases.** Installed apps follow releases only; a `test-builds` file in the config folder follows every build instead.
- **macOS builds are signed with the same self-signed certificate** each time, because macOS ties the Input Monitoring permission to the signature. CI fails if it isn't.
- **A broken rule stops a release.** The `build` workflow fuzzes the core first ([0013](0013-fuzzing-the-core-with-bombadil.md)) and publishes nothing if a rule breaks.
- **A release that got slower doesn't pass.** The `bench` workflow compares `core/benches` with the commit a branch started from and fails on anything over 15% slower.
