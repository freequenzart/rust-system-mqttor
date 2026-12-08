use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    English,
    German,
}

impl Language {
    pub fn from_tag(tag: &str) -> Self {
        if tag
            .split(['-', '_', '.'])
            .next()
            .is_some_and(|language| language.eq_ignore_ascii_case("de"))
        {
            Self::German
        } else {
            Self::English
        }
    }

    fn detect() -> Self {
        #[cfg(windows)]
        {
            let language = unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() };
            Self::from_tag(if language & 0x03ff == 0x07 {
                "de"
            } else {
                "en"
            })
        }
        #[cfg(not(windows))]
        {
            let tag = ["LC_ALL", "LC_MESSAGES", "LANG"]
                .into_iter()
                .filter_map(|name| std::env::var(name).ok())
                .find(|value| !value.is_empty())
                .unwrap_or_default();
            Self::from_tag(&tag)
        }
    }
}

pub fn tr(english: &'static str, german: &'static str) -> &'static str {
    static LANGUAGE: OnceLock<Language> = OnceLock::new();
    match LANGUAGE.get_or_init(Language::detect) {
        Language::English => english,
        Language::German => german,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn german_locales_and_english_fallback() {
        for tag in ["de", "de-DE", "de_AT.UTF-8", "DE-ch"] {
            assert_eq!(Language::from_tag(tag), Language::German);
        }
        for tag in ["", "en-US", "fr-FR", "C", "default"] {
            assert_eq!(Language::from_tag(tag), Language::English);
        }
        assert!(!tr("Settings", "Einstellungen").is_empty());
    }
}
