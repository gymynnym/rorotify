use crate::{config::Appearance, i18n::Locale};
use gpui::{App, Div, Global, SharedString, StyledText, TextSystem, div, prelude::*, rems};
use gpui_kit::component::{ActiveTheme, Theme};
use std::{borrow::Cow, cell::OnceCell, ops::Range};
use unicode_script::{Script, UnicodeScript};
use unicode_segmentation::UnicodeSegmentation;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Family {
    Latin,
    Korean,
    Japanese,
    Simplified,
    Traditional,
}

macro_rules! faces {
    ($prefix:literal) => {
        [
            include_bytes!(concat!(env!("OUT_DIR"), "/fonts/", $prefix, "-Regular.otf")).as_slice(),
            include_bytes!(concat!(
                env!("OUT_DIR"),
                "/fonts/",
                $prefix,
                "-SemiBold.otf"
            ))
            .as_slice(),
        ]
    };
}

impl Family {
    const ALL: [Self; 5] = [
        Self::Latin,
        Self::Korean,
        Self::Japanese,
        Self::Simplified,
        Self::Traditional,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::Latin => "IBM Plex Sans",
            Self::Korean => "IBM Plex Sans KR",
            Self::Japanese => "IBM Plex Sans JP",
            Self::Simplified => "IBM Plex Sans SC",
            Self::Traditional => "IBM Plex Sans TC",
        }
    }

    fn faces(self) -> [&'static [u8]; 2] {
        match self {
            Self::Latin => faces!("IBMPlexSans"),
            Self::Korean => faces!("IBMPlexSansKR"),
            Self::Japanese => faces!("IBMPlexSansJP"),
            Self::Simplified => faces!("IBMPlexSansSC"),
            Self::Traditional => faces!("IBMPlexSansTC"),
        }
    }

    fn for_language(tag: &str) -> Self {
        let language = tag.split(['.', '@']).next().unwrap_or_default();
        let normalized = language.to_ascii_lowercase().replace('_', "-");
        let mut parts = normalized.split('-');
        match parts.next() {
            Some("ko") => Self::Korean,
            Some("ja") => Self::Japanese,
            Some("zh") => {
                let mut family = Self::Simplified;
                for part in parts {
                    match part {
                        "hant" => return Self::Traditional,
                        "hans" => return Self::Simplified,
                        "tw" | "mo" | "hk" => family = Self::Traditional,
                        _ => {}
                    }
                }
                family
            }
            _ => Self::Latin,
        }
    }
}

#[derive(Default)]
struct Fonts {
    loaded: [OnceCell<bool>; Family::ALL.len()],
    media: Option<Family>,
}

impl Global for Fonts {}

impl Fonts {
    fn ensure(&self, family: Family, system: &TextSystem) -> bool {
        *self.loaded[family as usize].get_or_init(|| {
            let data = family.faces().into_iter().map(Cow::Borrowed).collect();
            system.add_fonts(data).is_ok()
        })
    }
}

pub fn configure(settings: &Appearance, cx: &mut App) -> SharedString {
    let system = cx.text_system().clone();
    let fonts = cx.default_global::<Fonts>();
    let custom = settings.font_family.trim();
    if !custom.is_empty() {
        fonts.media = None;
        if let Some(family) = Family::ALL
            .into_iter()
            .find(|f| f.name().eq_ignore_ascii_case(custom))
            && fonts.ensure(family, &system)
        {
            return family.name().into();
        }
        return custom.to_owned().into();
    }

    let ui = Family::for_language(settings.locale.code());
    fonts.media = Some(if settings.locale == Locale::System {
        sys_locale::get_locale()
            .as_deref()
            .map(Family::for_language)
            .unwrap_or(ui)
    } else {
        ui
    });
    let latin = fonts.ensure(Family::Latin, &system);
    if fonts.ensure(ui, &system) {
        ui.name().into()
    } else if latin {
        Family::Latin.name().into()
    } else {
        Theme::default().font_family
    }
}

fn media_ranges(text: &str, locale: Family) -> Vec<(Range<usize>, Family)> {
    let han = text
        .chars()
        .find_map(|ch| match ch.script() {
            Script::Hiragana | Script::Katakana => Some(Family::Japanese),
            Script::Bopomofo => Some(Family::Traditional),
            _ => None,
        })
        .unwrap_or(locale);
    let mut ranges: Vec<(Range<usize>, Family)> = Vec::new();
    for (start, cluster) in text.grapheme_indices(true) {
        let ch = cluster.chars().next().unwrap();
        let family = match ch.script() {
            Script::Hangul => Family::Korean,
            Script::Common if matches!(ch, '\u{30fc}' | '\u{ff70}') => Family::Japanese,
            Script::Hiragana | Script::Katakana => Family::Japanese,
            Script::Han => han,
            Script::Bopomofo => Family::Traditional,
            Script::Latin => Family::Latin,
            _ => continue,
        };
        let end = start + cluster.len();
        if let Some((last, previous)) = ranges.last_mut()
            && *previous == family
            && last.end == start
        {
            last.end = end;
        } else {
            ranges.push((start..end, family));
        }
    }
    ranges
}

#[track_caller]
pub fn media_label(text: impl Into<SharedString>, cx: &App) -> gpui::Stateful<Div> {
    let text = text.into();
    let mut styled = StyledText::new(text.clone());
    let fonts = cx.global::<Fonts>();
    if let Some(locale) = fonts.media
        && !text.is_ascii()
    {
        let overrides: Vec<_> = media_ranges(&text, locale)
            .into_iter()
            .filter(|(_, family)| {
                family.name() != cx.theme().font_family.as_ref()
                    && fonts.ensure(*family, cx.text_system())
            })
            .map(|(range, family)| (range, SharedString::from(family.name())))
            .collect();
        if !overrides.is_empty() {
            // GPUI applies family overrides to complete runs only.
            styled = styled
                .with_highlights(
                    overrides
                        .iter()
                        .map(|(range, _)| (range.clone(), Default::default())),
                )
                .with_font_family_overrides(overrides);
        }
    }
    div()
        .id(gpui::ElementId::CodeLocation(
            *std::panic::Location::caller(),
        ))
        .when(
            fonts.media.is_some()
                && text.is_ascii()
                && fonts.ensure(Family::Latin, cx.text_system()),
            |label| label.font_family(Family::Latin.name()),
        )
        .role(gpui::Role::Label)
        .aria_value(text)
        .line_height(rems(1.25))
        .text_color(cx.theme().foreground)
        .child(styled)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_script_before_chinese_region_and_ignores_encoding() {
        for (tag, expected) in [
            ("ko-KR", Family::Korean),
            ("ja_JP", Family::Japanese),
            ("zh-CN", Family::Simplified),
            ("zh-Hans-TW", Family::Simplified),
            ("zh_Hant_CN", Family::Traditional),
            ("zh_TW.UTF-8", Family::Traditional),
            ("zh-HK", Family::Traditional),
            ("en-US", Family::Latin),
        ] {
            assert_eq!(Family::for_language(tag), expected);
        }
    }

    #[test]
    fn mixed_runs_keep_graphemes_and_leave_emoji_to_the_system() {
        let title = "e\u{301} \u{1112}\u{1161}\u{11ab} \u{97f3}\u{697d}\u{306e}\u{30c6}\u{30fc}\u{30de} \u{1f3a7}\u{fe0f}";
        let segments: Vec<_> = media_ranges(title, Family::Simplified)
            .into_iter()
            .map(|(range, family)| (&title[range], family))
            .collect();
        assert_eq!(
            segments,
            [
                ("e\u{301}", Family::Latin),
                ("\u{1112}\u{1161}\u{11ab}", Family::Korean),
                (
                    "\u{97f3}\u{697d}\u{306e}\u{30c6}\u{30fc}\u{30de}",
                    Family::Japanese
                ),
            ]
        );
    }

    #[test]
    fn ambiguous_han_follows_the_selected_language() {
        let title = "\u{76f4}\u{7dda}";
        for family in Family::ALL {
            assert_eq!(media_ranges(title, family), [(0..title.len(), family)]);
        }
    }

    #[test]
    fn embedded_fonts_cover_their_script_in_both_weights() {
        use skrifa::{FontRef, MetadataProvider};
        for (family, glyph) in [
            (Family::Latin, 'A'),
            (Family::Korean, '\u{d55c}'),
            (Family::Japanese, '\u{3042}'),
            (Family::Simplified, '\u{4e50}'),
            (Family::Traditional, '\u{6a02}'),
        ] {
            for (bytes, weight) in family.faces().into_iter().zip([400., 600.]) {
                let face = FontRef::new(bytes).unwrap();
                assert_eq!(
                    face.attributes().weight.value(),
                    weight,
                    "{}",
                    family.name()
                );
                assert!(face.charmap().map(glyph).is_some());
                assert!(face.charmap().map('m').is_some());
            }
        }
    }

    #[test]
    fn embedded_fonts_have_normalized_cross_platform_vertical_metrics() {
        use skrifa::{
            FontRef, MetadataProvider,
            prelude::{LocationRef, Size},
            raw::{TableProvider, tables::os2::SelectionFlags},
        };

        for family in Family::ALL {
            for bytes in family.faces() {
                let face = FontRef::new(bytes).unwrap();
                let hhea = face.hhea().unwrap();
                let os2 = face.os2().unwrap();
                let metrics = face.metrics(Size::unscaled(), LocationRef::default());

                let ascender = hhea.ascender().to_i16();
                let descender = hhea.descender().to_i16();

                assert!(
                    os2.fs_selection()
                        .contains(SelectionFlags::USE_TYPO_METRICS),
                    "{} must set USE_TYPO_METRICS",
                    family.name()
                );
                assert_eq!(hhea.line_gap().to_i16(), 0, "{}", family.name());
                assert_eq!(os2.s_typo_line_gap(), 0, "{}", family.name());
                assert_eq!(os2.s_typo_ascender(), ascender, "{}", family.name());
                assert_eq!(os2.s_typo_descender(), descender, "{}", family.name());
                assert!(
                    i32::from(os2.us_win_ascent()) >= i32::from(ascender),
                    "{}",
                    family.name()
                );
                assert!(
                    i32::from(os2.us_win_descent()) >= -i32::from(descender),
                    "{}",
                    family.name()
                );
                assert_eq!(metrics.ascent, f32::from(ascender), "{}", family.name());
                assert_eq!(metrics.descent, f32::from(descender), "{}", family.name());
                assert_eq!(metrics.leading, 0.0, "{}", family.name());

                let midpoint =
                    (metrics.ascent + metrics.descent) / (2.0 * f32::from(metrics.units_per_em));
                assert!(
                    (0.32..=0.40).contains(&midpoint),
                    "{} baseline midpoint {midpoint} out of expected range",
                    family.name()
                );
            }
        }
    }

    #[test]
    fn embedded_fonts_have_valid_sfnt_checksums() {
        fn sfnt_checksum(slice: &[u8]) -> u32 {
            let (chunks, rem) = slice.as_chunks::<4>();
            let mut sum = 0u32;
            for chunk in chunks {
                sum = sum.wrapping_add(u32::from_be_bytes(*chunk));
            }
            if !rem.is_empty() {
                let mut tail = [0u8; 4];
                tail[..rem.len()].copy_from_slice(rem);
                sum = sum.wrapping_add(u32::from_be_bytes(tail));
            }
            sum
        }

        for family in Family::ALL {
            for bytes in family.faces() {
                let num_tables = usize::from(u16::from_be_bytes([bytes[4], bytes[5]]));
                let mut head_offset = None;

                for index in 0..num_tables {
                    let entry = 12 + index * 16;
                    let tag = &bytes[entry..entry + 4];
                    let expected = u32::from_be_bytes([
                        bytes[entry + 4],
                        bytes[entry + 5],
                        bytes[entry + 6],
                        bytes[entry + 7],
                    ]);
                    let offset = u32::from_be_bytes([
                        bytes[entry + 8],
                        bytes[entry + 9],
                        bytes[entry + 10],
                        bytes[entry + 11],
                    ]) as usize;
                    let length = u32::from_be_bytes([
                        bytes[entry + 12],
                        bytes[entry + 13],
                        bytes[entry + 14],
                        bytes[entry + 15],
                    ]) as usize;
                    let actual = if tag == b"head" {
                        head_offset = Some(offset);
                        let mut head = bytes[offset..offset + length].to_vec();
                        head[8..12].fill(0);
                        sfnt_checksum(&head)
                    } else {
                        sfnt_checksum(&bytes[offset..offset + length])
                    };
                    assert_eq!(actual, expected, "{} table {:?}", family.name(), tag);
                }

                let head_offset = head_offset.expect("head table");
                let stored_adjustment = u32::from_be_bytes([
                    bytes[head_offset + 8],
                    bytes[head_offset + 9],
                    bytes[head_offset + 10],
                    bytes[head_offset + 11],
                ]);
                let mut whole = bytes.to_vec();
                whole[head_offset + 8..head_offset + 12].fill(0);
                let expected_adjustment = 0xB1B0_AFBAu32.wrapping_sub(sfnt_checksum(&whole));
                assert_eq!(stored_adjustment, expected_adjustment, "{}", family.name());
            }
        }
    }
}
