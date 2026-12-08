//! English / Spanish strings, picked by `LoadInfo.locale` (English by default).

/// The plugin's UI language.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    En,
    Es,
}

impl Lang {
    /// `"es"` (or `"es-ES"`) is Spanish, anything else (also empty, from
    /// hosts older than `LoadInfo.locale`) is English.
    pub fn from_locale(locale: &str) -> Self {
        let primary = locale.split(['-', '_']).next().unwrap_or_default();
        if primary.eq_ignore_ascii_case("es") {
            Self::Es
        } else {
            Self::En
        }
    }

    /// The language code used as the default translation target.
    pub fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Es => "es",
        }
    }
}

/// (English, Spanish). The English text is the key used in the code.
pub const CATALOG: &[(&str, &str)] = &[
    (
        "The server host is not allowed. Add it under \"Extra hosts\" on the plugin card.",
        "El host del servidor no está permitido. Añádelo en \"Hosts extra\" de la tarjeta del plugin.",
    ),
    (
        "Too many translations in progress. Try again in a moment.",
        "Demasiadas traducciones en curso. Inténtalo de nuevo en un momento.",
    ),
    (
        "The network permission is missing.",
        "Falta el permiso de red.",
    ),
    (
        "Could not start the translation ({error}).",
        "No se pudo iniciar la traducción ({error}).",
    ),
    (
        "This message has no text to translate.",
        "Este mensaje no tiene texto que traducir.",
    ),
    ("Translation copied.", "Traducción copiada."),
    (
        "Could not copy the translation.",
        "No se pudo copiar la traducción.",
    ),
    (
        "Translate the message first.",
        "Traduce primero el mensaje.",
    ),
    (
        "Could not show the translation.",
        "No se pudo mostrar la traducción.",
    ),
    (
        "Long translation: use \"Copy translation\" in the message menu for the full text.",
        "Traducción larga: usa \"Copiar traducción\" en el menú del mensaje para ver el texto completo.",
    ),
    (
        "Translation notes cleared.",
        "Notas de traducción borradas.",
    ),
    (
        "Could not clear the translation notes.",
        "No se pudieron borrar las notas de traducción.",
    ),
    (
        "The translation is too long for the composer (2000 characters).",
        "La traducción es demasiado larga para el cuadro de texto (2000 caracteres).",
    ),
    (
        "Could not insert the translation.",
        "No se pudo insertar la traducción.",
    ),
    ("Translated {pair}", "Traducido {pair}"),
    (
        "Translation request failed: {error}",
        "La solicitud de traducción falló: {error}",
    ),
    (
        "The translation server is rate limiting you (HTTP 429). Try again later or set an API key.",
        "El servidor de traducción te limita las solicitudes (HTTP 429). Inténtalo más tarde o configura una clave de API.",
    ),
    (
        "The translation server refused the request (HTTP {status}): check your API key.{detail}",
        "El servidor de traducción rechazó la solicitud (HTTP {status}): revisa tu clave de API.{detail}",
    ),
    (
        "The translation server rejected the request.{detail}",
        "El servidor de traducción rechazó la solicitud.{detail}",
    ),
    (
        "The translation server had a problem (HTTP {status}).",
        "El servidor de traducción tuvo un problema (HTTP {status}).",
    ),
    (
        "Translation failed (HTTP {status}).{detail}",
        "La traducción falló (HTTP {status}).{detail}",
    ),
    (
        "The translation server sent an unreadable reply.",
        "El servidor de traducción envió una respuesta ilegible.",
    ),
    (
        "The translation server returned no text.",
        "El servidor de traducción no devolvió texto.",
    ),
    (
        "The server URL must start with https://",
        "La URL del servidor debe empezar por https://",
    ),
    (
        "The server URL must be a plain host without user or port.",
        "La URL del servidor debe ser un host simple, sin usuario ni puerto.",
    ),
    (
        "Usage: /tr <lang> <text>, for example /tr fr good morning (/tr clear removes the notes)",
        "Uso: /tr <idioma> <texto>, por ejemplo /tr fr good morning (/tr clear borra las notas)",
    ),
    (
        "\"{lang}\" is not a language code (try es, fr, de...).",
        "\"{lang}\" no es un código de idioma (prueba es, fr, de...).",
    ),
];

/// Translates an English catalog string; unknown strings come back as is.
pub fn tr(lang: Lang, en: &str) -> String {
    match lang {
        Lang::En => en.to_owned(),
        Lang::Es => CATALOG
            .iter()
            .find(|(e, _)| *e == en)
            .map_or_else(|| en.to_owned(), |(_, es)| (*es).to_owned()),
    }
}

/// [`tr`] plus `{name}` placeholders.
pub fn trf(lang: Lang, en: &str, args: &[(&str, &str)]) -> String {
    let mut s = tr(lang, en);
    for (k, v) in args {
        s = s.replace(&format!("{{{k}}}"), v);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locale_defaults_to_english() {
        assert_eq!(Lang::from_locale("es"), Lang::Es);
        assert_eq!(Lang::from_locale("es-MX"), Lang::Es);
        assert_eq!(Lang::from_locale("en"), Lang::En);
        assert_eq!(Lang::from_locale(""), Lang::En);
        assert_eq!(Lang::from_locale("fr"), Lang::En);
    }

    fn placeholders(s: &str) -> Vec<&str> {
        let mut v: Vec<&str> = s
            .split('{')
            .skip(1)
            .filter_map(|p| p.split('}').next())
            .collect();
        v.sort();
        v
    }

    #[test]
    fn catalog_is_consistent() {
        for (i, (en, es)) in CATALOG.iter().enumerate() {
            assert!(!en.is_empty() && !es.is_empty());
            assert_eq!(placeholders(en), placeholders(es), "{en}");
            assert!(
                CATALOG[..i].iter().all(|(e, _)| e != en),
                "duplicate key {en}"
            );
        }
    }

    /// Every `tr(lang, "...")` / `trf(lang, "...", ..)` literal in the sources
    /// has a catalog entry.
    #[test]
    fn every_literal_is_in_the_catalog() {
        let sources = [
            include_str!("lib.rs"),
            include_str!("api.rs"),
            include_str!("text.rs"),
        ];
        let mut found = 0;
        for src in sources {
            // Only the code above the unit tests of each file.
            let src = src.split("#[cfg(test)]").next().unwrap_or(src);
            for marker in ["tr(", "trf("] {
                for (at, _) in src.match_indices(marker) {
                    let before = src[..at].chars().next_back();
                    if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                        continue;
                    }
                    let rest = &src[at + marker.len()..];
                    let Some((_, after)) = rest.split_once(',') else {
                        continue;
                    };
                    let after = after.trim_start();
                    let Some(lit) = after.strip_prefix('"') else {
                        continue;
                    };
                    let mut end = 0;
                    let mut esc = false;
                    for (i, c) in lit.char_indices() {
                        if esc {
                            esc = false;
                        } else if c == '\\' {
                            esc = true;
                        } else if c == '"' {
                            end = i;
                            break;
                        }
                    }
                    let text = lit[..end].replace("\\\"", "\"");
                    found += 1;
                    assert!(
                        CATALOG.iter().any(|(e, _)| *e == text),
                        "missing Spanish entry: {text}"
                    );
                }
            }
        }
        assert!(found > 10, "the scan found {found} literals");
    }
}
