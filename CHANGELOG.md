# Changelog

## 0.2.0

Requires Ferrocord 0.23.0 or newer (the manifest uses `type = "secret"`, `user_network_hosts`
and action `when` filters, which older versions refuse).

- The API key is now a masked **secret** setting stored in the system keyring. The old plain-text
  "API key" setting is still read as a fallback while the secret is empty, but please re-enter your key
  in the new field and clear the old one. The key is never logged.
- Your own LibreTranslate server: add its host under **Extra hosts** on the plugin card and put its
  URL in **Server URL**. No more editing `plugin.toml`. The built-in hosts stay.
- Target language `auto` (the new default) follows the app language (English or Spanish). A language
  you picked explicitly is kept. The list lost `hi` to make room for `auto` (host limit of 16
  choices); `/tr hi ...` still works, as does any other language code.
- Translations are persisted with the message across restarts (no need to press Translate again) and
  can be removed with the "Clear translation notes" menu item or `/tr clear`.
- The translation line has a tooltip "Translated EN → ES"; when the line is cut it also holds the full
  text. The extra "Full translation" badge is gone.
- "Translate" and "Copy translation" only appear on messages that have text.
- Toasts and tooltips are shown in Spanish or English following the app language.

## 0.1.0

- Message menu "Translate": translation under the message as a `line` decoration,
  with an optional "EN → ES" badge. Long translations are cut at 100 characters and
  the badge tooltip holds up to 200.
- Message menu "Copy translation" (from the cache).
- `/tr <lang> <text>` puts the translation in the composer (never sends).
- Settings: target language, server URL, API key, show original language badge.
- Per-message cache in the plugin's private storage (64 entries, oldest evicted).
