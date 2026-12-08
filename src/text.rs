//! Text helpers: truncation, decoration building, `/tr` parsing (pure).

use ferrocord_plugin_sdk::abi::{Decoration, DecorationKind};

use crate::i18n::{Lang, tr, trf};

/// Host limits for decorations.
pub const LINE_MAX: usize = 100;
pub const TOOLTIP_MAX: usize = 200;

/// Cuts `s` to at most `max` characters, ending in `…` when it was cut.
pub fn truncate_chars(s: &str, max: usize) -> (String, bool) {
    if s.chars().count() <= max {
        return (s.to_owned(), false);
    }
    let mut t: String = s.chars().take(max.saturating_sub(1)).collect();
    t.push('…');
    (t, true)
}

/// One line: every run of whitespace/control characters becomes one space.
pub fn collapse_whitespace(s: &str) -> String {
    s.split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Tooltip text: keeps newlines and tabs, drops other control characters.
fn tooltip_text(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control() || *c == '\n' || *c == '\t')
        .collect()
}

/// `EN → ES`.
pub fn lang_pair(src: Option<&str>, target: &str) -> String {
    format!(
        "{} → {}",
        src.map_or_else(|| "?".to_owned(), str::to_uppercase),
        target.to_uppercase()
    )
}

/// What the host shows under a translated message.
pub struct Built {
    pub decorations: Vec<Decoration>,
    /// The line was cut.
    pub truncated: bool,
    /// Even the tooltip could not hold the full text.
    pub beyond_tooltip: bool,
}

/// A `line` with the translation, whose tooltip says "Translated EN → ES" and,
/// when the line was cut, also holds the full text (up to the host's tooltip
/// limit). A badge with the language pair follows when `show_badge` is on.
pub fn build_decorations(
    translation: &str,
    src: Option<&str>,
    target: &str,
    show_badge: bool,
    lang: Lang,
) -> Built {
    let (line, truncated) = truncate_chars(&collapse_whitespace(translation), LINE_MAX);
    let pair = lang_pair(src, target);
    let mut tooltip = trf(lang, "Translated {pair}", &[("pair", &pair)]);
    let mut beyond_tooltip = false;
    if truncated {
        let room = TOOLTIP_MAX.saturating_sub(tooltip.chars().count() + 1);
        let (full, cut) = truncate_chars(tooltip_text(translation).trim(), room);
        beyond_tooltip = cut;
        tooltip.push('\n');
        tooltip.push_str(&full);
    }
    let mut decorations = vec![Decoration {
        kind: DecorationKind::Line,
        text: line,
        tooltip: Some(tooltip),
    }];
    if show_badge {
        decorations.push(Decoration {
            kind: DecorationKind::Badge,
            text: pair,
            tooltip: None,
        });
    }
    Built {
        decorations,
        truncated,
        beyond_tooltip,
    }
}

/// `xx`, `xxx` or `xx-Variant`; the primary subtag is lowercased.
pub fn normalize_lang(s: &str) -> Option<String> {
    let (primary, sub) = match s.split_once('-') {
        Some((p, v)) => (p, Some(v)),
        None => (s, None),
    };
    let ok_primary =
        (2..=3).contains(&primary.len()) && primary.chars().all(|c| c.is_ascii_alphabetic());
    let ok_sub = sub
        .is_none_or(|v| (2..=8).contains(&v.len()) && v.chars().all(|c| c.is_ascii_alphanumeric()));
    (ok_primary && ok_sub).then(|| match sub {
        Some(v) => format!("{}-{v}", primary.to_ascii_lowercase()),
        None => primary.to_ascii_lowercase(),
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandError {
    Usage,
    BadLang(String),
}

impl CommandError {
    pub fn user_message(&self, lang: Lang) -> String {
        match self {
            Self::Usage => tr(
                lang,
                "Usage: /tr <lang> <text>, for example /tr fr good morning (/tr clear removes the notes)",
            ),
            Self::BadLang(l) => trf(
                lang,
                "\"{lang}\" is not a language code (try es, fr, de...).",
                &[("lang", &l.chars().take(20).collect::<String>())],
            ),
        }
    }
}

/// `/tr <lang> <text>` arguments.
pub fn parse_command(args: &str) -> Result<(String, String), CommandError> {
    let args = args.trim();
    let (lang, text) = args
        .split_once(char::is_whitespace)
        .ok_or(CommandError::Usage)?;
    let text = text.trim();
    if text.is_empty() {
        return Err(CommandError::Usage);
    }
    let lang = normalize_lang(lang).ok_or_else(|| CommandError::BadLang(lang.to_owned()))?;
    Ok((lang, text.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncation_is_by_chars_and_marks_the_cut() {
        assert_eq!(truncate_chars("abc", 3), ("abc".into(), false));
        assert_eq!(truncate_chars("abcd", 3), ("ab…".into(), true));
        let (t, cut) = truncate_chars(&"ñ".repeat(150), LINE_MAX);
        assert!(cut);
        assert_eq!(t.chars().count(), LINE_MAX);
        assert!(t.ends_with('…'));
        assert_eq!(truncate_chars("", 0), (String::new(), false));
    }

    #[test]
    fn whitespace_collapses_to_a_single_line() {
        assert_eq!(collapse_whitespace(" a\n\nb\t c \r\n"), "a b c");
    }

    #[test]
    fn short_translation_is_a_line_with_tooltip_plus_badge() {
        let b = build_decorations("Hola\nmundo", Some("en"), "es", true, Lang::En);
        assert!(!b.truncated);
        assert_eq!(b.decorations.len(), 2);
        assert_eq!(b.decorations[0].kind, DecorationKind::Line);
        assert_eq!(b.decorations[0].text, "Hola mundo");
        assert_eq!(
            b.decorations[0].tooltip.as_deref(),
            Some("Translated EN → ES")
        );
        assert_eq!(b.decorations[1].kind, DecorationKind::Badge);
        assert_eq!(b.decorations[1].text, "EN → ES");
        assert_eq!(b.decorations[1].tooltip, None);
    }

    #[test]
    fn tooltip_is_localised() {
        let b = build_decorations("Hola", Some("en"), "es", false, Lang::Es);
        assert_eq!(
            b.decorations[0].tooltip.as_deref(),
            Some("Traducido EN → ES")
        );
    }

    #[test]
    fn badge_off_means_only_the_line() {
        let b = build_decorations("Hola", None, "es", false, Lang::En);
        assert_eq!(b.decorations.len(), 1);
        assert_eq!(
            b.decorations[0].tooltip.as_deref(),
            Some("Translated ? → ES")
        );
    }

    #[test]
    fn long_translation_puts_the_full_text_in_the_line_tooltip() {
        let long = "palabra ".repeat(20); // 160 chars
        let b = build_decorations(&long, Some("en"), "es", false, Lang::En);
        assert!(b.truncated && !b.beyond_tooltip);
        assert_eq!(b.decorations.len(), 1, "no extra badge any more");
        assert_eq!(b.decorations[0].text.chars().count(), LINE_MAX);
        assert_eq!(
            b.decorations[0].tooltip.as_deref(),
            Some(format!("Translated EN → ES\n{}", long.trim()).as_str())
        );
    }

    #[test]
    fn very_long_translation_cuts_the_tooltip_too() {
        let b = build_decorations(&"x".repeat(500), Some("en"), "es", true, Lang::En);
        assert!(b.beyond_tooltip);
        let tip = b.decorations[0].tooltip.as_deref().unwrap();
        assert_eq!(tip.chars().count(), TOOLTIP_MAX);
        assert!(tip.ends_with('…'));
        for d in &b.decorations {
            assert!(d.text.chars().count() <= 100);
            assert!(!d.text.chars().any(char::is_control));
        }
    }

    #[test]
    fn tooltip_keeps_newlines_but_not_other_controls() {
        let long = format!("{}\n{}\u{7}", "a".repeat(120), "b".repeat(10));
        let b = build_decorations(&long, None, "es", false, Lang::En);
        let tip = b.decorations[0].tooltip.as_deref().unwrap();
        assert!(tip.matches('\n').count() == 2 && !tip.contains('\u{7}'));
    }

    #[test]
    fn languages() {
        assert_eq!(normalize_lang("ES").as_deref(), Some("es"));
        assert_eq!(normalize_lang("zh-Hans").as_deref(), Some("zh-Hans"));
        assert_eq!(normalize_lang("ZH-Hant").as_deref(), Some("zh-Hant"));
        assert_eq!(normalize_lang("spanish"), None);
        assert_eq!(normalize_lang("e"), None);
        assert_eq!(normalize_lang("e1"), None);
        assert_eq!(normalize_lang("es-"), None);
    }

    #[test]
    fn tr_command_parsing() {
        assert_eq!(
            parse_command(" FR  good  morning "),
            Ok(("fr".into(), "good  morning".into()))
        );
        assert_eq!(parse_command(""), Err(CommandError::Usage));
        assert_eq!(parse_command("fr"), Err(CommandError::Usage));
        assert_eq!(parse_command("fr   "), Err(CommandError::Usage));
        assert_eq!(
            parse_command("hello world"),
            Err(CommandError::BadLang("hello".into()))
        );
        assert!(
            CommandError::Usage
                .user_message(Lang::En)
                .starts_with("Usage")
        );
        assert!(
            CommandError::Usage
                .user_message(Lang::Es)
                .starts_with("Uso")
        );
    }
}
