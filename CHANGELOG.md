# Changelog

## 0.1.0

- Message menu "Translate": translation under the message as a `line` decoration,
  with an optional "EN → ES" badge. Long translations are cut at 100 characters and
  the badge tooltip holds up to 200.
- Message menu "Copy translation" (from the cache).
- `/tr <lang> <text>` puts the translation in the composer (never sends).
- Settings: target language, server URL, API key, show original language badge.
- Per-message cache in the plugin's private storage (64 entries, oldest evicted).
