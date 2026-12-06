//! Translate: a Ferrocord plugin that translates messages through a
//! LibreTranslate-compatible server. Inspired by Vencord's Translate plugin.
//!
//! The logic lives in pure modules ([`api`], [`text`], [`cache`]) that are
//! unit-tested on the host; this file is the glue to the host calls.

pub mod api;
pub mod cache;
pub mod text;

use std::collections::HashMap;

use ferrocord_plugin_sdk::prelude::*;

use cache::{Cache, Entry, Store, fnv1a};

const DEFAULT_TARGET: &str = "es";
/// The host allows 4 requests in flight per plugin.
const MAX_PENDING: usize = 4;

/// What an in-flight request was started for.
enum Pending {
    Message { id: u64, hash: u64, target: String },
    Command,
}

#[derive(Default)]
pub struct Translate {
    pending: HashMap<u64, Pending>,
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

fn target_language() -> String {
    setting_str("target_language")
        .and_then(|l| text::normalize_lang(&l))
        .unwrap_or_else(|| DEFAULT_TARGET.to_owned())
}

fn host_error(e: HostError) -> String {
    match e {
        HostError::HostNotAllowed => {
            "The server host is not declared in plugin.toml (network_hosts).".into()
        }
        HostError::Limit => "Too many translations in progress. Try again in a moment.".into(),
        HostError::Denied => "The network permission is missing.".into(),
        e => format!("Could not start the translation ({e:?})."),
    }
}

impl Translate {
    /// Starts a translation request and remembers what it was for.
    fn request(&mut self, text: &str, target: &str, pending: Pending) {
        if self.pending.len() >= MAX_PENDING {
            say(&host_error(HostError::Limit));
            return;
        }
        let base = setting_str("server_url").unwrap_or_else(|| api::DEFAULT_URL.to_owned());
        let url = match api::endpoint(&base) {
            Ok(u) => u,
            Err(e) => return say(&e),
        };
        let key = setting_str("api_key");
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
            Err(e) => say(&host_error(e)),
        }
    }

    fn translate_message(&mut self, m: MessageInfo) {
        if m.content.trim().is_empty() {
            return say("This message has no text to translate.");
        }
        let target = target_language();
        let hash = fnv1a(&m.content);
        if let Some(e) = Cache::new(HostStore)
            .get(m.id, hash)
            .filter(|e| e.target == target)
        {
            show(m.id, &e.text, e.src.as_deref(), &target);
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
        match Cache::new(HostStore).get(m.id, fnv1a(&m.content)) {
            Some(e) => match host::clipboard_write(&e.text) {
                Ok(()) => say("Translation copied."),
                Err(_) => say("Could not copy the translation."),
            },
            None => say("Translate the message first."),
        }
    }
}

/// Decorates `message` with the translation.
fn show(message: u64, translation: &str, src: Option<&str>, target: &str) {
    let show_badge = host::setting("show_badge")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);
    let built = text::build_decorations(translation, src, target, show_badge);
    if host::decorate(message, built.decorations).is_err() {
        return say("Could not show the translation.");
    }
    if built.beyond_tooltip {
        say("Long translation: use \"Copy translation\" in the message menu for the full text.");
    }
}

impl Plugin for Translate {
    fn action(&mut self, input: ActionInput) {
        match input.action.as_str() {
            "translate" => self.translate_message(input.message),
            "copy-translation" => self.copy_translation(input.message),
            _ => {}
        }
    }

    fn command(&mut self, input: CommandInput) {
        if input.name != "tr" {
            return;
        }
        match text::parse_command(&input.args) {
            Ok((lang, body)) => self.request(&body, &lang, Pending::Command),
            Err(e) => say(&e.user_message()),
        }
    }

    fn http_response(&mut self, r: HttpResponse) {
        let Some(pending) = self.pending.remove(&r.request_id) else {
            return;
        };
        let t = match api::parse_response(r.status, &r.body, r.error.as_deref()) {
            Ok(t) => t,
            Err(e) => return say(&e.user_message()),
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
                show(id, &t.text, t.detected.as_deref(), &target);
            }
            Pending::Command => match host::composer_insert(&t.text) {
                Ok(()) => {}
                Err(HostError::Limit) => {
                    say("The translation is too long for the composer (2000 characters).")
                }
                Err(_) => say("Could not insert the translation."),
            },
        }
    }
}

register_plugin!(Translate);
