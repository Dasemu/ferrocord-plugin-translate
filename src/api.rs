//! LibreTranslate request building and response parsing (pure, host-testable).

use serde_json::{Value, json};

use crate::i18n::{Lang, tr, trf};

pub const DEFAULT_URL: &str = "https://libretranslate.com";
/// Longest text sent in one request, in characters.
pub const MAX_SOURCE_CHARS: usize = 4000;

/// A successful translation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Translation {
    pub text: String,
    /// Detected source language code (lowercase), if the server told us.
    pub detected: Option<String>,
}

/// Why a translation failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApiError {
    Transport(String),
    Http {
        status: u16,
        message: Option<String>,
    },
    BadJson,
    Empty,
}

fn clip(s: &str, max: usize) -> String {
    let s: String = s.chars().filter(|c| !c.is_control()).collect();
    if s.chars().count() <= max {
        s
    } else {
        let mut t: String = s.chars().take(max.saturating_sub(1)).collect();
        t.push('…');
        t
    }
}

impl ApiError {
    /// A short, user-facing sentence (fits a toast).
    pub fn user_message(&self, lang: Lang) -> String {
        match self {
            Self::Transport(e) => trf(
                lang,
                "Translation request failed: {error}",
                &[("error", &clip(e, 120))],
            ),
            Self::Http { status: 429, .. } => tr(
                lang,
                "The translation server is rate limiting you (HTTP 429). Try again later or set an API key.",
            ),
            Self::Http {
                status: s @ (401 | 403),
                message,
            } => trf(
                lang,
                "The translation server refused the request (HTTP {status}): check your API key.{detail}",
                &[("status", &s.to_string()), ("detail", &suffix(message))],
            ),
            Self::Http {
                status: 400,
                message,
            } => trf(
                lang,
                "The translation server rejected the request.{detail}",
                &[("detail", &suffix(message))],
            ),
            Self::Http { status, .. } if *status >= 500 => trf(
                lang,
                "The translation server had a problem (HTTP {status}).",
                &[("status", &status.to_string())],
            ),
            Self::Http { status, message } => trf(
                lang,
                "Translation failed (HTTP {status}).{detail}",
                &[
                    ("status", &status.to_string()),
                    ("detail", &suffix(message)),
                ],
            ),
            Self::BadJson => tr(lang, "The translation server sent an unreadable reply."),
            Self::Empty => tr(lang, "The translation server returned no text."),
        }
    }
}

fn suffix(message: &Option<String>) -> String {
    match message {
        Some(m) if !m.trim().is_empty() => format!(" ({})", clip(m.trim(), 80)),
        _ => String::new(),
    }
}

/// The host part of an `https://` URL (lowercase), or why it is unusable.
pub fn host_of(url: &str, lang: Lang) -> Result<String, String> {
    let rest = url
        .trim()
        .strip_prefix("https://")
        .or_else(|| url.trim().strip_prefix("HTTPS://"))
        .ok_or_else(|| tr(lang, "The server URL must start with https://"))?;
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if host.is_empty() || host.contains(['@', ':']) {
        return Err(tr(
            lang,
            "The server URL must be a plain host without user or port.",
        ));
    }
    Ok(host.to_ascii_lowercase())
}

/// `<base>/translate`. Whether the host is allowed (declared in
/// `network_hosts` or added by the user on the plugin card) is enforced by
/// Ferrocord (`HostNotAllowed`).
pub fn endpoint(base: &str, lang: Lang) -> Result<String, String> {
    let base = base.trim().trim_end_matches('/');
    host_of(base, lang)?;
    if base.ends_with("/translate") {
        Ok(base.to_owned())
    } else {
        Ok(format!("{base}/translate"))
    }
}

/// JSON body of `POST /translate` (source language is auto-detected).
pub fn build_body(text: &str, target: &str, api_key: Option<&str>) -> Vec<u8> {
    let q: String = text.chars().take(MAX_SOURCE_CHARS).collect();
    let mut v = json!({ "q": q, "source": "auto", "target": target, "format": "text" });
    if let Some(k) = api_key.map(str::trim).filter(|k| !k.is_empty()) {
        v["api_key"] = Value::String(k.to_owned());
    }
    v.to_string().into_bytes()
}

/// Turns the host's HTTP answer into a [`Translation`].
pub fn parse_response(
    status: u16,
    body: &[u8],
    error: Option<&str>,
) -> Result<Translation, ApiError> {
    if let Some(e) = error {
        return Err(ApiError::Transport(e.to_owned()));
    }
    let json: Result<Value, _> = serde_json::from_slice(body);
    if !(200..300).contains(&status) {
        let message = json
            .ok()
            .and_then(|v| v.get("error").and_then(Value::as_str).map(str::to_owned));
        return Err(ApiError::Http { status, message });
    }
    let v = json.map_err(|_| ApiError::BadJson)?;
    let text = match v.get("translatedText") {
        Some(Value::String(s)) => s.as_str(),
        Some(Value::Array(a)) => a.first().and_then(Value::as_str).ok_or(ApiError::BadJson)?,
        _ => return Err(ApiError::BadJson),
    };
    let text = text.trim();
    if text.is_empty() {
        return Err(ApiError::Empty);
    }
    let detected = match v.get("detectedLanguage") {
        Some(Value::Array(a)) => a.first().and_then(|d| d.get("language")),
        Some(d) => d.get("language"),
        None => None,
    }
    .and_then(Value::as_str)
    .map(str::to_ascii_lowercase)
    .filter(|l| !l.is_empty());
    Ok(Translation {
        text: text.to_owned(),
        detected,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn endpoint_en(base: &str) -> Result<String, String> {
        endpoint(base, Lang::En)
    }

    fn body(v: &[u8]) -> Value {
        serde_json::from_slice(v).unwrap()
    }

    #[test]
    fn request_body_without_key() {
        let b = body(&build_body("Hello", "es", None));
        assert_eq!(b["q"], "Hello");
        assert_eq!(b["source"], "auto");
        assert_eq!(b["target"], "es");
        assert_eq!(b["format"], "text");
        assert!(b.get("api_key").is_none());
    }

    #[test]
    fn request_body_with_key_and_blank_key() {
        let b = body(&build_body("Hi", "fr", Some(" secret ")));
        assert_eq!(b["api_key"], "secret");
        assert!(
            body(&build_body("Hi", "fr", Some("  ")))
                .get("api_key")
                .is_none()
        );
    }

    #[test]
    fn request_body_escapes_and_caps_text() {
        let b = body(&build_body("a \"quoted\"\nline", "de", None));
        assert_eq!(b["q"], "a \"quoted\"\nline");
        let long = "é".repeat(MAX_SOURCE_CHARS + 10);
        let b = body(&build_body(&long, "de", None));
        assert_eq!(b["q"].as_str().unwrap().chars().count(), MAX_SOURCE_CHARS);
    }

    #[test]
    fn endpoint_checks_scheme_and_shape() {
        assert_eq!(
            endpoint_en("https://libretranslate.com").unwrap(),
            "https://libretranslate.com/translate"
        );
        assert_eq!(
            endpoint_en(" https://LibreTranslate.com/ ").unwrap(),
            "https://LibreTranslate.com/translate"
        );
        assert_eq!(
            endpoint_en("https://translate.argosopentech.com/translate").unwrap(),
            "https://translate.argosopentech.com/translate"
        );
        assert!(
            endpoint_en("http://libretranslate.com")
                .unwrap_err()
                .contains("https")
        );
        assert!(endpoint_en("https://libretranslate.com:5000").is_err());
        assert!(endpoint_en("https://user@libretranslate.com").is_err());
        assert_eq!(
            endpoint_en("https://my.server.example/api/").unwrap(),
            "https://my.server.example/api/translate"
        );
        assert!(endpoint_en("").is_err());
    }

    #[test]
    fn parses_detected_language_object() {
        let r = parse_response(
            200,
            br#"{"detectedLanguage":{"confidence":92,"language":"EN"},"translatedText":" Hola "}"#,
            None,
        )
        .unwrap();
        assert_eq!(r.text, "Hola");
        assert_eq!(r.detected.as_deref(), Some("en"));
    }

    #[test]
    fn parses_without_detection_and_array_forms() {
        let r = parse_response(200, br#"{"translatedText":"Hola"}"#, None).unwrap();
        assert_eq!(r.detected, None);
        let r = parse_response(
            200,
            br#"{"detectedLanguage":[{"confidence":1,"language":"fr"}],"translatedText":["Hola"]}"#,
            None,
        )
        .unwrap();
        assert_eq!(
            (r.text.as_str(), r.detected.as_deref()),
            ("Hola", Some("fr"))
        );
    }

    #[test]
    fn parse_errors() {
        assert_eq!(parse_response(200, b"<html>", None), Err(ApiError::BadJson));
        assert_eq!(
            parse_response(200, br#"{"x":1}"#, None),
            Err(ApiError::BadJson)
        );
        assert_eq!(
            parse_response(200, br#"{"translatedText":"  "}"#, None),
            Err(ApiError::Empty)
        );
        assert_eq!(
            parse_response(0, b"", Some("timeout")),
            Err(ApiError::Transport("timeout".into()))
        );
        assert_eq!(
            parse_response(400, br#"{"error":"es is not supported"}"#, None),
            Err(ApiError::Http {
                status: 400,
                message: Some("es is not supported".into())
            })
        );
        assert_eq!(
            parse_response(502, b"bad gateway", None),
            Err(ApiError::Http {
                status: 502,
                message: None
            })
        );
    }

    #[test]
    fn user_messages() {
        let m = |s, msg: Option<&str>| {
            ApiError::Http {
                status: s,
                message: msg.map(Into::into),
            }
            .user_message(Lang::En)
        };
        assert!(m(429, None).contains("rate limiting"));
        assert!(m(403, Some("Invalid API key")).contains("Invalid API key"));
        assert!(m(400, Some("bad")).contains("(bad)"));
        assert!(m(503, None).contains("503"));
        assert!(m(418, None).contains("418"));
        assert!(
            ApiError::BadJson
                .user_message(Lang::En)
                .contains("unreadable")
        );
        assert!(
            ApiError::Transport("x\ny".into())
                .user_message(Lang::En)
                .ends_with("xy")
        );
        assert!(
            ApiError::Empty
                .user_message(Lang::Es)
                .contains("no devolvió")
        );
    }
}
