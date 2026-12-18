mod christmas_2026;

use anyhow::{Result, ensure};
use gpui::{Bounds, Context, Pixels, Render, Size, Window, canvas, prelude::*};
use gpui_kit::component::ActiveTheme;
use rust_i18n::t;
use std::{collections::BTreeMap, time::Instant};

#[derive(Clone, Copy, Debug)]
pub(crate) struct EffectSettingSpec {
    pub key: &'static str,
    pub label_id: &'static str,
    pub min: f32,
    pub max: f32,
    pub step: f32,
    pub default: f32,
}

impl EffectSettingSpec {
    pub fn label(&self) -> String {
        t!(self.label_id).into_owned()
    }

    pub fn quantize(&self, value: f32) -> f64 {
        let clamped = f64::from(value.clamp(self.min, self.max));
        let step = f64::from(self.step);
        if step <= 0. {
            return clamped;
        }
        let steps = (clamped / step).round();
        ((steps * step) * 10_000.).round() / 10_000.
    }

    pub fn read_f32(&self, table: Option<&toml::Table>) -> f32 {
        table
            .and_then(|values| values.get(self.key))
            .and_then(toml_number)
            .map(|value| (value as f32).clamp(self.min, self.max))
            .unwrap_or(self.default)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct EffectDescriptor {
    pub key: &'static str,
    pub label_id: &'static str,
    pub settings: &'static [EffectSettingSpec],
}

impl EffectDescriptor {
    pub fn label(&self) -> String {
        t!(self.label_id).into_owned()
    }
}

pub(crate) fn catalog() -> &'static [EffectDescriptor] {
    &[christmas_2026::DESCRIPTOR]
}

pub(crate) fn find(key: &str) -> Option<&'static EffectDescriptor> {
    catalog().iter().find(|descriptor| descriptor.key == key)
}

pub(crate) fn default_options() -> BTreeMap<String, toml::Value> {
    let mut map = BTreeMap::new();
    for descriptor in catalog() {
        if descriptor.settings.is_empty() {
            continue;
        }
        let mut table = toml::Table::new();
        for spec in descriptor.settings {
            table.insert(
                spec.key.to_owned(),
                toml::Value::Float(spec.quantize(spec.default)),
            );
        }
        map.insert(descriptor.key.to_owned(), toml::Value::Table(table));
    }
    map
}

pub(crate) fn validate_options(options: &BTreeMap<String, toml::Value>) -> Result<()> {
    for descriptor in catalog() {
        let Some(section) = options.get(descriptor.key) else {
            continue;
        };
        let table = section
            .as_table()
            .ok_or_else(|| anyhow::anyhow!("{}", t!("config.error.invalid_schema")))?;
        for spec in descriptor.settings {
            let Some(raw) = table.get(spec.key) else {
                continue;
            };
            let value = toml_number(raw).ok_or_else(|| {
                anyhow::anyhow!(
                    "{}",
                    t!(
                        "config.error.range",
                        label = spec.label(),
                        min = spec.min,
                        max = spec.max
                    )
                )
            })?;
            ensure!(
                value.is_finite() && (f64::from(spec.min)..=f64::from(spec.max)).contains(&value),
                "{}",
                t!(
                    "config.error.range",
                    label = spec.label(),
                    min = spec.min,
                    max = spec.max
                )
            );
        }
    }
    Ok(())
}

fn toml_number(value: &toml::Value) -> Option<f64> {
    match value {
        toml::Value::Float(value) => Some(*value),
        toml::Value::Integer(value) => Some(*value as f64),
        _ => None,
    }
}

fn instantiate(key: &str, options: Option<&toml::Table>) -> Option<Box<dyn Effect>> {
    match key {
        christmas_2026::KEY => Some(Box::new(christmas_2026::Christmas2026::new(options))),
        _ => None,
    }
}

trait Effect: 'static {
    fn key(&self) -> &'static str;
    fn configure(&mut self, options: Option<&toml::Table>);
    fn tick(&mut self, dt: f32, size: Size<Pixels>) -> bool;
    fn paint(&self, viewport: Bounds<Pixels>, dark: bool, window: &mut Window);
}

pub(super) struct EffectHost {
    effect: Box<dyn Effect>,
    last_frame: Option<Instant>,
}

impl EffectHost {
    fn advance(&mut self, now: Instant, size: Size<Pixels>, reduced_motion: bool) -> bool {
        let dt = self
            .last_frame
            .filter(|_| !reduced_motion)
            .map_or(0., |last| now.duration_since(last).as_secs_f32().min(0.05));
        let animate = self.effect.tick(dt, size) && !reduced_motion;
        self.last_frame = animate.then_some(now);
        animate
    }
}

impl super::Client {
    pub(super) fn sync_effect(&mut self, cx: &mut Context<Self>) {
        let config = &self.config.value.effect;
        let Some(key) = config.active.as_deref() else {
            self.effect = None;
            return;
        };
        let key = key.trim();
        let options = config.options_for(key);
        if let Some(host) = &self.effect
            && host.read(cx).effect.key() == key
        {
            host.update(cx, |host, cx| {
                host.effect.configure(options);
                cx.notify();
            });
            return;
        }
        self.effect = instantiate(key, options).map(|effect| {
            cx.new(|_| EffectHost {
                effect,
                last_frame: None,
            })
        });
    }
}

impl Render for EffectHost {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let host = cx.entity().downgrade();
        canvas(
            |_, _, _| {},
            move |bounds, _, window, cx| {
                if bounds.size.width <= gpui::px(0.) || bounds.size.height <= gpui::px(0.) {
                    return;
                }
                let reduced_motion = cx.reduce_motion();
                let dark = cx.theme().is_dark();
                let _ = host.update(cx, |host, _| {
                    let animating = host.advance(Instant::now(), bounds.size, reduced_motion);
                    host.effect.paint(bounds, dark, window);
                    if animating {
                        window.request_animation_frame();
                    }
                });
            },
        )
        .absolute()
        .inset_0()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{px, size};

    #[test]
    fn reduced_motion_and_empty_scenes_stop_frame_requests_until_resumed() {
        let mut host = EffectHost {
            effect: instantiate(christmas_2026::KEY, None).unwrap(),
            last_frame: None,
        };
        let viewport = size(px(1280.), px(800.));
        let now = Instant::now();
        assert!(host.advance(now, viewport, false));
        assert!(!host.advance(now, viewport, true));
        assert!(host.last_frame.is_none());
        assert!(host.advance(now, viewport, false));
        let off = toml::toml! {
            snow_intensity = 0
            light_density = 0
        };
        host.effect.configure(Some(&off));
        assert!(!host.advance(now, viewport, false));
        host.effect.configure(None);
        assert!(host.advance(now, viewport, false));
    }

    #[test]
    fn registry_resolves_christmas_2026_and_ignores_unknown_keys() {
        assert!(find(christmas_2026::KEY).is_some());
        assert!(find("unknown-seasonal-effect").is_none());
        assert!(instantiate(christmas_2026::KEY, None).is_some());
        assert!(instantiate("unknown-seasonal-effect", None).is_none());
    }

    #[test]
    fn validates_effect_option_bounds_and_ignores_unregistered_tables() {
        let mut options = default_options();
        validate_options(&options).unwrap();

        options
            .get_mut(christmas_2026::KEY)
            .and_then(toml::Value::as_table_mut)
            .unwrap()
            .insert("wind_strength".into(), toml::Value::Float(1.1));
        assert!(validate_options(&options).is_err());

        options
            .get_mut(christmas_2026::KEY)
            .and_then(toml::Value::as_table_mut)
            .unwrap()
            .insert("wind_strength".into(), toml::Value::Float(-0.1));
        assert!(validate_options(&options).is_err());

        options
            .get_mut(christmas_2026::KEY)
            .and_then(toml::Value::as_table_mut)
            .unwrap()
            .insert("wind_strength".into(), toml::Value::Float(0.7));
        let mut retired = toml::Table::new();
        retired.insert("density".into(), toml::Value::Float(99.));
        options.insert("retired-2025".into(), toml::Value::Table(retired));
        validate_options(&options).unwrap();
    }
}
