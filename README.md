# Translate for Ferrocord

Translate messages in [Ferrocord](https://github.com/FerroApps/Ferrocord) through a
[LibreTranslate](https://libretranslate.com)-compatible server. Inspired by Vencord's Translate plugin.
Unofficial community plugin.

## What it does

- **Message menu → Translate**: sends the message text to the server and shows the translation as a
  muted line under the message, plus an `EN → ES` badge (detected source language → target).
  If the translation is over 100 characters the line is cut, and the badge tooltip shows up to 200
  characters (the host shows tooltips on badges only, so the badge then appears even if you turned it
  off, labelled "Full translation").
- **Message menu → Copy translation**: copies the full translation (from the cache) to the clipboard.
- **`/tr <lang> <text>`**: translates `<text>` into `<lang>` (for example `/tr fr good morning`) and
  inserts the result in the composer. It never sends anything by itself; you press Enter.
- Translations are cached per message in the plugin's private storage (64 entries, oldest evicted;
  a message edited since is translated again). Decorations are not persisted by Ferrocord, so after a
  restart press Translate again (served from the cache, no network).
- Errors (HTTP status, rate limit, bad reply, unreachable server) show as a toast.

## Settings

| Setting | Default | Notes |
|---|---|---|
| Target language | `es` | en es fr de it pt ru zh ja ko ar hi tr nl pl uk |
| Server URL | `https://libretranslate.com` | HTTPS base URL, no port; its host must be declared (see below) |
| API key | empty | Sent in the JSON body as LibreTranslate expects. Stored unencrypted in Ferrocord's `plugins/state.json` |
| Show original language badge | on | |

`libretranslate.com` itself requires an API key (get one from the service) or a self-hosted server;
public community instances come and go, and the ones listed below are not guaranteed to be online.

## Permissions and network hosts

| Permission | Why |
|---|---|
| `network` | `POST <server>/translate` |
| `decorations` | the translation line and badge |
| `clipboard` | "Copy translation" |
| `composer` | `/tr` inserts the result |
| `storage` | translation cache |

Hosts it can reach (exact, declared in `plugin.toml`): `libretranslate.com`,
`translate.argosopentech.com`, `translate.terraprint.co`. The message text (and your API key, if set)
is sent to the configured server and nowhere else; no message is read unless you pick Translate.

### Using another server

Ferrocord only lets a plugin reach the hosts in its manifest, and there is no user-added host list.
For a self-hosted server, install the plugin as a folder (unzip the `.ferroplug` into the plugins
folder, `plugins/translate/plugin.toml` + `plugin.wasm`), add the server's host to `network_hosts` in
`plugin.toml`, set **Server URL**, and reload plugins. Ferrocord asks you to enable the plugin again
because the host list changed. Until the host is declared, translating shows a toast saying so.

## Install

Download `translate-<version>.ferroplug` (and check the `.sha256`) from
[Releases](https://github.com/Dasemu/ferrocord-plugin-translate/releases), then in Ferrocord:
Settings → Plugins → Install from file (or use the in-app Browse catalog if your version has it), and
enable it. Manual install: copy the file or its unzipped folder into the plugins folder
(Linux `~/.config/ferrocord/plugins/`).

## Build

```sh
rustup target add wasm32-unknown-unknown
./build.sh                       # dist/translate-0.1.0.ferroplug + .sha256
cargo test                       # unit tests; FERROCORD_EXPECT_WASM=1 makes the wasm smoke test mandatory
```

MIT licensed, see [LICENSE](LICENSE).
