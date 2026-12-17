# Font Selection and Multilingual Rendering

[🇺🇸 English](typography.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](typography.ko-KR.md)

Regular and SemiBold weights of [IBM Plex Sans](https://github.com/IBM/plex) are bundled into the executable. At build time, OpenType vertical metrics for all embedded fonts (`OS/2` `USE_TYPO_METRICS` enabled, `hhea` aligned with `sTypo*`, `lineGap` set to 0) are normalized so text aligns consistently horizontally with icons and neighboring elements across Windows, macOS, Linux, and all UI languages. In automatic selection mode, the base Latin font and the font matching the UI language are registered first: KR for Korean, JP for Japanese, and SC for Simplified Chinese. Other fonts are registered on demand when a character requiring them is first displayed and are reused until the app exits. Fonts are neither installed to the operating system nor downloaded at runtime.

When multiple languages are mixed in track titles, artist names, album titles, or playlist names, fonts are selected per character run. Hangul uses KR, while Japanese kana and CJK ideographs in titles containing kana use JP. Bopomofo uses TC. Emoji and combining character sequences are kept intact as single grapheme units.

Because CJK ideographs alone cannot uniquely identify the language, glyph forms are chosen based on the UI language. When the UI language follows the system setting and the operating system uses Traditional Chinese, TC is applied to CJK ideograph titles while UI translations continue to use the existing Simplified Chinese catalog. Ideographs and emoji absent from the bundled fonts fall back to operating system fonts. Text itself is never converted between Simplified and Traditional Chinese.

Specifying a font name explicitly in the [font setting](../settings/config-files.md#configuration-keys) takes precedence over automatic selection. Distributions include the [IBM Plex font license](../../../assets/fonts/ibm-plex/LICENSE.txt).
