use gpui::App;
use rust_i18n::t;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub(crate) enum Locale {
    #[default]
    #[serde(rename = "system")]
    System,
    #[serde(rename = "en-US")]
    EnUs,
    #[serde(rename = "zh-CN")]
    ZhCn,
    #[serde(rename = "ja-JP")]
    JaJp,
    #[serde(rename = "ko-KR")]
    KoKr,
}

impl Locale {
    pub const ALL: [Self; 5] = [Self::System, Self::EnUs, Self::ZhCn, Self::JaJp, Self::KoKr];

    pub fn code(self) -> &'static str {
        match self {
            Self::System => resolve_system(),
            Self::EnUs => "en-US",
            Self::ZhCn => "zh-CN",
            Self::JaJp => "ja-JP",
            Self::KoKr => "ko-KR",
        }
    }

    pub fn label(self) -> String {
        match self {
            Self::System => t!("settings.display.locale_system").into_owned(),
            Self::EnUs => t!("settings.display.locale_en_us").into_owned(),
            Self::ZhCn => t!("settings.display.locale_zh_cn").into_owned(),
            Self::JaJp => t!("settings.display.locale_ja_jp").into_owned(),
            Self::KoKr => t!("settings.display.locale_ko_kr").into_owned(),
        }
    }
}

pub fn resolve_tag(tag: &str) -> &'static str {
    let normalized = tag.trim().to_ascii_lowercase().replace('_', "-");
    if normalized.starts_with("zh") {
        "zh-CN"
    } else if normalized.starts_with("ja") {
        "ja-JP"
    } else if normalized.starts_with("ko") {
        "ko-KR"
    } else {
        "en-US"
    }
}

fn resolve_system() -> &'static str {
    sys_locale::get_locale()
        .as_deref()
        .map(resolve_tag)
        .unwrap_or("en-US")
}

pub fn apply(locale: Locale, cx: Option<&mut App>) {
    let code = locale.code();
    gpui_kit::component::set_locale(code);
    rust_i18n::set_locale(code);
    if let Some(cx) = cx {
        cx.refresh_windows();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_supported_language_tags_and_falls_back_to_en_us() {
        assert_eq!(resolve_tag("zh_CN"), "zh-CN");
        assert_eq!(resolve_tag("zh-Hans-CN"), "zh-CN");
        assert_eq!(resolve_tag("ja"), "ja-JP");
        assert_eq!(resolve_tag("ko-KR"), "ko-KR");
        assert_eq!(resolve_tag("ko_KR.UTF-8"), "ko-KR");
        assert_eq!(resolve_tag("en-GB"), "en-US");
        assert_eq!(resolve_tag("fr-FR"), "en-US");
        assert_eq!(resolve_tag(""), "en-US");
    }

    #[test]
    fn switches_all_supported_locales_and_round_trips_config_tags() {
        let cases = [
            (Locale::EnUs, "en-US", "Settings"),
            (Locale::ZhCn, "zh-CN", "\u{8bbe}\u{7f6e}"),
            (Locale::JaJp, "ja-JP", "\u{8a2d}\u{5b9a}"),
            (Locale::KoKr, "ko-KR", "\u{c124}\u{c815}"),
        ];
        for (locale, code, expected) in cases {
            apply(locale, None);
            assert_eq!(&*gpui_kit::component::locale(), code);
            assert_eq!(t!("common.settings").as_ref(), expected);

            #[derive(Serialize, Deserialize, Debug, PartialEq)]
            struct Wrap {
                locale: Locale,
            }
            let encoded = toml::to_string(&Wrap { locale }).unwrap();
            assert!(encoded.contains(&format!("locale = \"{code}\"")));
            let decoded: Wrap = toml::from_str(&encoded).unwrap();
            assert_eq!(decoded.locale, locale);
        }
        apply(Locale::EnUs, None);
    }
}
