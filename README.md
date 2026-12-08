# Translate for Ferrocord

Translate messages in [Ferrocord](https://github.com/FerroApps/Ferrocord) through a
[LibreTranslate](https://libretranslate.com)-compatible server. Inspired by Vencord's Translate plugin.
Unofficial community plugin. **Requires Ferrocord 0.23.0 or newer.**

## What it does

- **Message menu → Translate** (messages with text): sends the message text to the server and shows
  the translation as a muted line under the message, plus an `EN → ES` badge (detected source language
  → target). Hover the line for "Translated EN → ES"; if the translation is over 100 characters the line
  is cut and the tooltip also holds the full text (up to 200 characters). The note is kept by Ferrocord
  across restarts.
- **Message menu → Copy translation** (messages with text): copies the full translation (from the cache)
  to the clipboard.
- **Message menu → Clear translation notes** or **`/tr clear`**: removes every translation note this plugin
  made (the cache stays, so translating again is free).
- **`/tr <lang> <text>`**: translates `<text>` into `<lang>` (for example `/tr fr good morning`) and
  inserts the result in the composer. It never sends anything by itself; you press Enter.
- Translations are also cached per message in the plugin's private storage (64 entries, oldest evicted;
  a message edited since is translated again).
- Errors (HTTP status, rate limit, bad reply, unreachable server) show as a toast, in English or Spanish
  following the app language (menu item names come from the manifest and stay in English).

## Settings

| Setting | Default | Notes |
|---|---|---|
| Target language | `auto` | `auto` = the app language (English or Spanish); or en es fr de it pt ru zh ja ko ar tr nl pl uk |
| Server URL | `https://libretranslate.com` | HTTPS base URL, no port; its host must be a built-in one or added under Extra hosts |
| API key | empty | Secret field: masked, stored in the system keyring, sent in the JSON body as LibreTranslate expects |
| API key (old, plain text) | empty | From 0.1.x, kept as a fallback while the secret is empty. Re-enter the key in the secret field and clear this one |
| Show original language badge | on | |

`libretranslate.com` itself requires an API key (get one from the service) or a self-hosted server;
public community instances come and go, and the ones listed below are not guaranteed to be online.

## Permissions and network hosts

| Permission | Why |
|---|---|
| `network` | `POST <server>/translate` |
| `decorations` | the translation line and badge (persisted by the host) |
| `clipboard` | "Copy translation" |
| `composer` | `/tr` inserts the result |
| `storage` | translation cache |

Built-in hosts (declared in `plugin.toml`): `libretranslate.com`, `translate.argosopentech.com`,
`translate.terraprint.co`. The plugin also sets `user_network_hosts`, so you can add hosts of your own
(see below). The message text (and your API key, if set) is sent to the configured server and nowhere
else; no message is read unless you pick Translate.

### Using your own server

On the plugin's card in Settings → Plugins, add the server's host under **Extra hosts** (a bare domain,
for example `translate.example.org`; no IP addresses, ports or local names), then set **Server URL** to
`https://translate.example.org`. Until the host is allowed, translating shows a toast saying so.

## Install

Download `translate-<version>.ferroplug` (and check the `.sha256`) from
[Releases](https://github.com/Dasemu/ferrocord-plugin-translate/releases), then in Ferrocord:
Settings → Plugins → Install from file (or use the in-app Browse catalog if your version has it), and
enable it. Manual install: copy the file or its unzipped folder into the plugins folder
(Linux `~/.config/ferrocord/plugins/`).

## Build

```sh
rustup target add wasm32-unknown-unknown
./build.sh                       # dist/translate-0.2.0.ferroplug + .sha256
cargo test                       # unit tests; FERROCORD_EXPECT_WASM=1 makes the wasm smoke test mandatory
```

MIT licensed, see [LICENSE](LICENSE).
