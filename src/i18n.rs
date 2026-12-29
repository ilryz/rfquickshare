//! Use the language supplied by RustyFiles on every launch, including IPC reopens.
include!(concat!(env!("OUT_DIR"), "/locales.rs"));

#[derive(Clone, Copy)]
pub struct Language(&'static Table);

impl Language {
    pub fn resolve(tag: Option<&str>) -> Self {
        match tag.map(str::trim) {
            Some(s) if !s.is_empty() && !s.eq_ignore_ascii_case("system") => Self::from_tag(s),
            _ => Self::from_tag(&crate::native::ui_language()),
        }
    }

    pub fn from_tag(tag: &str) -> Self {
        let normal = tag.trim().replace('_', "-").to_ascii_lowercase();
        let mut parts = normal.split('-');
        let base = parts.next().unwrap_or_default();
        let target = match base {
            "zh" => {
                let script = parts.clone().find(|p| matches!(*p, "hant" | "hans"));
                match script {
                    Some("hant") => "zh-hant",
                    None if parts.any(|p| matches!(p, "tw" | "mo" | "hk")) => "zh-hant",
                    _ => "zh-hans",
                }
            }
            "pt" if parts.next() == Some("br") => "pt-br",
            "pt" => "pt-pt",
            "no" | "nn" => "nb",
            "tl" => "fil",
            _ => base,
        };
        let find = |name: &str| {
            CATALOGS
                .iter()
                .find(|(code, _)| *code == name)
                .map(|(_, t)| *t)
        };
        Self(
            find(&normal)
                .or_else(|| find(target))
                .or_else(|| find("en"))
                .unwrap(),
        )
    }

    pub fn text(self, key: Key) -> &'static str {
        self.0[key as usize]
    }
}

/// Application-owned details can be translated again after a language change.
pub enum NoticeDetail {
    Diagnostic(String),
    Localized(Key),
}

impl NoticeDetail {
    pub fn text(&self, language: Language) -> &str {
        match self {
            Self::Diagnostic(text) => text,
            Self::Localized(key) => language.text(*key),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn regional_variants_and_fallback() {
        for (tag, catalog) in [
            ("ru-RU", "ru"),
            ("ru_KZ", "ru"),
            ("TR-tr", "tr"),
            ("uk-UA", "uk"),
            ("de-AT", "de"),
            ("fr-CA", "fr"),
            ("es-419", "es"),
            ("pt_BR", "pt-br"),
            ("pt-AO", "pt-pt"),
            ("zh", "zh-hans"),
            ("zh-SG", "zh-hans"),
            ("zh_hant_TW", "zh-hant"),
            ("zh-HK", "zh-hant"),
            ("zh-MO", "zh-hant"),
            ("zh-Hans-HK", "zh-hans"),
            ("en-GB", "en"),
            ("no-NO", "nb"),
            ("nn-NO", "nb"),
            ("tl-PH", "fil"),
            ("sr-Cyrl-RS", "sr"),
            ("ar", "en"),
            ("fa-IR", "en"),
            ("xx", "en"),
            ("rubbish", "en"),
        ] {
            let expected = CATALOGS
                .iter()
                .find(|(code, _)| *code == catalog)
                .unwrap()
                .1;
            assert_eq!(Language::from_tag(tag).0, expected, "{tag}");
        }
    }

    #[test]
    fn standalone_uses_windows_ui_language() {
        let expected = Language::from_tag(&crate::native::ui_language());
        for tag in [None, Some(""), Some(" System ")] {
            assert_eq!(Language::resolve(tag).0, expected.0);
        }
    }

    #[test]
    fn protocol_detail_follows_current_language_without_changing_diagnostics() {
        let detail = NoticeDetail::Localized(Key::ProtocolVersion);
        assert_eq!(detail.text(Language::from_tag("ko-KR")), "프로토콜 버전이 호환되지 않습니다.");
        assert_eq!(detail.text(Language::from_tag("en")), "Protocol version");
        let detail = NoticeDetail::Diagnostic("Protocol version".into());
        assert_eq!(detail.text(Language::from_tag("ko-KR")), "Protocol version");
    }

    #[test]
    fn reopening_translates_existing_status() {
        let status = Key::Complete;
        assert_eq!(
            Language::resolve(Some("ru")).text(status),
            "Передача завершена"
        );
        assert_eq!(
            Language::resolve(Some("en-US")).text(status),
            "Transfer complete"
        );
        for (tag, table) in CATALOGS {
            assert_eq!(Language::resolve(Some(tag)).0, *table, "{tag}");
            assert!(
                Language::from_tag(tag)
                    .text(Key::SearchHint)
                    .contains("Quick Share")
            );
        }
    }
}
