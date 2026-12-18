# Effect

[🇺🇸 English](effects.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](effects.ko-KR.md)

Effects appear over the main window, behind menus and dialogs.

## Selection and Configuration

Select an effect on the **Appearance** tab of the [Settings dialog](../settings/dialog.md), or assign its key to `effect.active` in the [configuration file](../settings/config-files.md#configuration-keys). Effects are disabled by default when `effect.active` is unset or empty.

Per-effect parameters are stored in `[effect.<effect_key>]` tables. The Settings dialog displays controls for the selected effect. Reloading the configuration preserves tables for unregistered effects without reporting an error.

## Runtime and Motion

Disabling an effect or configuring an unregistered key releases the previous effect’s runtime state.

Effects follow the app's [animation preferences](layout.md#motion-and-animations). When motion is reduced, active effects render a static scene without scheduling animation frames.

## Seasonal Effect (`christmas-2026`)

With `christmas-2026`, snowflakes drift in the wind. Closer flakes appear larger and fall faster. The snow fades near the bottom of the window, while soft golden lights slowly brighten and fade along the top and sides. You can pair the effect with the Christmas presets under [Themes](../settings/config-files.md#themes-themestoml).

Parameters under `[effect.christmas-2026]` accept numbers from `0` to `1`. The Settings dialog adjusts them in `0.1` steps. Setting both snow and light density to `0` stops animation frame requests for this effect.

| Key | Description |
| --- | --- |
| `snow_intensity` | Snowfall density |
| `wind_strength` | Horizontal wind slant applied to falling snow |
| `wind_gustiness` | Irregular wind gust variation |
| `light_density` | Number of golden lights along the window edges |
