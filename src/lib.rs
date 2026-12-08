//! Translate: a Ferrocord plugin that translates messages through a
//! LibreTranslate-compatible server. Inspired by Vencord's Translate plugin.
//!
//! The logic lives in pure modules ([`api`], [`text`], [`cache`]) that are
//! unit-tested on the host; this file is the glue to the host calls.

pub mod api;
pub mod cache;
pub mod i18n;
pub mod text;

use std::collections::HashMap;

use ferrocord_plugin_sdk::prelude::*;

use cache::{Cache, Entry, Store, fnv1a};
use i18n::{Lang, tr, trf};

/// The host allows 4 requests in flight per plugin.
const MAX_PENDING: usize = 4;
/// `target_language` value meaning "the app's language".
const AUTO: &str = "auto";

/// What an in-flight request was started for.
enum Pending {
    Message { id: u64, hash: u64, target: String },
    Command,
}

#[derive(Default)]
pub struct Translate {
    pending: HashMap<u64, Pending>,
    /// From `LoadInfo.locale` (English until the host says otherwise).
    lang: Lang,
}

/// The cache's backing store: the plugin's private KV.
struct HostStore;

impl Store for HostStore {
    fn get(&mut self, key: &str) -> Option<Vec<u8>> {
        host::kv_get(key).ok().flatten()
    }
    fn set(&mut self, key: &str, value: &[u8]) {
        let _ = host::kv_set(key, value);
    }
    fn delete(&mut self, key: &str) {
        let _ = host::kv_delete(key);
    }
}

fn say(text: &str) {
    let t: String = text.chars().take(200).collect();
    let _ = host::toast(&t);
}

fn setting_str(key: &str) -> Option<String> {
    host::setting(key).and_then(|v| v.as_str().map(str::to_owned))
}

/// The configured language, or the app's when it is `auto` (or unusable).
fn target_language(lang: Lang) -> String {
    setting_str("target_language")
        .filter(|l| l != AUTO)
        .and_then(|l| text::normalize_lang(&l))
        .unwrap_or_else(|| lang.code().to_owned())
}

/// The API key: the secret field, else the old plain-text `api_key` setting
/// (kept readable for users who set it in 0.1.x). Never logged.
fn api_key() -> Option<String> {
    ["api_secret", "api_key"]
        .iter()
        .filter_map(|k| setting_str(k))
        .find(|v| !v.trim().is_empty())
}

fn host_error(lang: Lang, e: HostError) -> String {
    match e {
        HostError::HostNotAllowed => tr(
            lang,
            "The server host is not allowed. Add it under \"Extra hosts\" on the plugin card.",
        ),
        HostError::Limit => tr(
            lang,
            "Too many translations in progress. Try again in a moment.",
        ),
        HostError::Denied => tr(lang, "The network permission is missing."),
        e => trf(
            lang,
            "Could not start the translation ({error}).",
            &[("error", &format!("{e:?}"))],
        ),
    }
}

impl Translate {
    /// Starts a translation request and remembers what it was for.
    fn request(&mut self, text: &str, target: &str, pending: Pending) {
        let lang = self.lang;
        if self.pending.len() >= MAX_PENDING {
            say(&host_error(lang, HostError::Limit));
            return;
        }
        let base = setting_str("server_url").unwrap_or_else(|| api::DEFAULT_URL.to_owned());
        let url = match api::endpoint(&base, lang) {
            Ok(u) => u,
            Err(e) => return say(&e),
        };
        let key = api_key();
        let req = HttpRequest {
            method: "POST".into(),
            url,
            headers: vec![
                ("Content-Type".into(), "application/json".into()),
                ("Accept".into(), "application/json".into()),
            ],
            body: api::build_body(text, target, key.as_deref()),
        };
        match host::http_fetch(&req) {
            Ok(id) => {
                self.pending.insert(id, pending);
            }
            Err(e) => say(&host_error(lang, e)),
        }
    }

    fn translate_message(&mut self, m: MessageInfo) {
        let lang = self.lang;
        if m.content.trim().is_empty() {
            return say(&tr(lang, "This message has no text to translate."));
        }
        let target = target_language(lang);
        let hash = fnv1a(&m.content);
        if let Some(e) = Cache::new(HostStore)
            .get(m.id, hash)
            .filter(|e| e.target == target)
        {
            show(lang, m.id, &e.text, e.src.as_deref(), &target);
            return;
        }
        self.request(
            &m.content,
            &target,
            Pending::Message {
                id: m.id,
                hash,
                target: target.clone(),
            },
        );
    }

    fn copy_translation(&mut self, m: MessageInfo) {
        let lang = self.lang;
        match Cache::new(HostStore).get(m.id, fnv1a(&m.content)) {
            Some(e) => match host::clipboard_write(&e.text) {
                Ok(()) => say(&tr(lang, "Translation copied.")),
                Err(_) => say(&tr(lang, "Could not copy the translation.")),
            },
            None => say(&tr(lang, "Translate the message first.")),
        }
    }

    /// Removes every translation note (shown and persisted). The cache stays,
    /// so translating the same message again costs no request.
    fn clear_notes(&self) {
        match host::clear_decorations() {
            Ok(()) => say(&tr(self.lang, "Translation notes cleared.")),
            Err(_) => say(&tr(self.lang, "Could not clear the translation notes.")),
        }
    }
}

/// Decorates `message` with the translation; the host keeps it across restarts.
fn show(lang: Lang, message: u64, translation: &str, src: Option<&str>, target: &str) {
    let show_badge = host::setting("show_badge")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);
    let built = text::build_decorations(translation, src, target, show_badge, lang);
    if host::decorate_persistent(message, built.decorations).is_err() {
        return say(&tr(lang, "Could not show the translation."));
    }
    if built.beyond_tooltip {
        say(&tr(
            lang,
            "Long translation: use \"Copy translation\" in the message menu for the full text.",
        ));
    }
}

impl Plugin for Translate {
    fn load(&mut self, info: LoadInfo) {
        self.lang = Lang::from_locale(&info.locale);
    }

    fn action(&mut self, input: ActionInput) {
        match input.action.as_str() {
            "translate" => self.translate_message(input.message),
            "copy-translation" => self.copy_translation(input.message),
            "clear-translations" => self.clear_notes(),
            _ => {}
        }
    }

    fn command(&mut self, input: CommandInput) {
        if input.name != "tr" {
            return;
        }
        if input.args.trim().eq_ignore_ascii_case("clear") {
            return self.clear_notes();
        }
        match text::parse_command(&input.args) {
            Ok((lang, body)) => self.request(&body, &lang, Pending::Command),
            Err(e) => say(&e.user_message(self.lang)),
        }
    }

    fn http_response(&mut self, r: HttpResponse) {
        let Some(pending) = self.pending.remove(&r.request_id) else {
            return;
        };
        let t = match api::parse_response(r.status, &r.body, r.error.as_deref()) {
            Ok(t) => t,
            Err(e) => return say(&e.user_message(self.lang)),
        };
        match pending {
            Pending::Message { id, hash, target } => {
                Cache::new(HostStore).put(
                    id,
                    Entry {
                        text: t.text.clone(),
                        src: t.detected.clone(),
                        target: target.clone(),
                        hash,
                    },
                );
                show(self.lang, id, &t.text, t.detected.as_deref(), &target);
            }
            Pending::Command => match host::composer_insert(&t.text) {
                Ok(()) => {}
                Err(HostError::Limit) => say(&tr(
                    self.lang,
                    "The translation is too long for the composer (2000 characters).",
                )),
                Err(_) => say(&tr(self.lang, "Could not insert the translation.")),
            },
        }
    }
}

register_plugin!(Translate);
