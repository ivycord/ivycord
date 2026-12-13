# Contributing

Read [AGENTS.md](AGENTS.md) before changing code. It maps the crates, the build and debug loops, and the signing, privacy and style rules. For bug reports and questions, see [Help and contributing](README.md#help-and-contributing) in the README.

## Where changes land

Ivycord is a fork of [Sunbird](https://github.com/sunbird-tools/sunbird). Changes land on GitHub at [ivycord/ivycord](https://github.com/ivycord/ivycord): open a pull request against `main`. Every push to `main` that changes what ships builds a new release (`.github/workflows/release.yml`), which installed copies pick up through the updater.

Upstream Sunbird changes come in by merging `upstream/main` (`https://github.com/sunbird-tools/sunbird`). Keep the plugin ABI names (`sunbird:plugin`, `sunbird:manifest`, `sunbird_native_*`, `min_sunbird`) as they are so plugins built for Sunbird keep loading.

## Prerelease

Changes can be tested on the `prerelease` branch before they reach `main`. Maintainers push it straight to GitHub. Each push is built, its site archive is attached to the rolling `prerelease-build` GitHub release, and the site then serves it on the prerelease update channel. Changes reach `main` through pull requests as usual and ship in the next release.

To try prereleases, turn on Prerelease Channel in Ivycord's Updater tab on desktop and restart Discord, or Update channel in Ivycord's settings on Android and tap Update. If a prerelease won't start, switch back without the app: run the installer again with `--channel stable` (`curl -fsSL https://ivycord.github.io/ivycord/plugins/ivycord-linux.sh | sh -s -- --channel stable`, the same for `ivycord-macos.sh`), or on Windows run `%LOCALAPPDATA%\Ivycord\ivycord.exe --channel stable`.

## CI

GitHub Actions runs `check.yml` daily, `release.yml` on pushes to `main`, and `deploy-site.yml` to publish the update site to GitHub Pages.

## Plugin tests

Plugins in this repository are Rust compiled to WebAssembly (see the README's Rust plugins section); a JavaScript plugin is for your own use or for sharing as a file or link, not for a pull request here. A wasm plugin comes with tests in `crates/plugin-harness/tests/plugins/<name>.rs`, named after the plugin with `_` for `-`. They are plain Rust that never ends up in the plugin: circus starts the plugin you built, with no Discord running, and the tests do what a user would and check what the plugin did.

```rust
use plugin_harness::{Api, Message, scenario};

const DELETE: Api = Api::DeleteMessage {
   channel: 500,
   message: 900,
};

scenario!(says_when_discord_refuses, |app| {
   app.reply(DELETE, 403);
   app.action()
      .press(&Message::new(900).in_channel(500).by(app.me()));
   assert_eq!(app.toasts(), ["Delete failed: Discord returned HTTP 403"]);
});
```

Each `scenario!` runs once as every client the plugin supports (Android, Linux, macOS, Windows), on the Discord builds `web/discord.json` pins. Cover each thing the plugin offers once: a menu row gets pressed, a command gets run, an event it listens for arrives. Edge cases are up to you. Write fixtures by hand, never from a real account's messages.

For a new plugin, add its module to `main.rs` in that folder. Run the tests with `nu scripts/test-plugins.nu --linux <path to discord-phoenix>` (`--help` lists the other clients), plus a module name like `quick_delete` to run one plugin's. `quick_delete.rs` and `message_latency.rs` there are the examples to copy, and `crates/plugin-harness/src/app.rs` is what a test can do. When a test needs something `App` lacks, add it there in the same change.

## Before uploading

- Commit subjects read `area: lowercase imperative`, for example `runtime: add select settings`. A body is optional and explains why.
- Keep clippy clean on every target the change touches. AGENTS.md lists them.
- Test on a device or VM for anything that touches the bridge, hooks or UI. A clean build does not exercise them.
- Never include tokens, message content or private account details in commits, logs or screenshots.
