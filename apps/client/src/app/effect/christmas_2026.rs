use super::{Effect, EffectDescriptor, EffectSettingSpec};
use gpui::{Bounds, BoxShadow, Corners, Pixels, Point, Size, Window, fill, hsla, point, px, size};
use rand::{Rng, SeedableRng, rngs::SmallRng};
use std::f32::consts::{PI, TAU};

pub(super) const KEY: &str = "christmas-2026";

const SNOW_INTENSITY: EffectSettingSpec = EffectSettingSpec {
    key: "snow_intensity",
    label_id: "effect.christmas_2026_options.snow_intensity",
    min: 0.,
    max: 1.,
    step: 0.1,
    default: 0.6,
};

const WIND_STRENGTH: EffectSettingSpec = EffectSettingSpec {
    key: "wind_strength",
    label_id: "effect.christmas_2026_options.wind_strength",
    min: 0.,
    max: 1.,
    step: 0.1,
    default: 0.4,
};

const WIND_GUSTINESS: EffectSettingSpec = EffectSettingSpec {
    key: "wind_gustiness",
    label_id: "effect.christmas_2026_options.wind_gustiness",
    min: 0.,
    max: 1.,
    step: 0.1,
    default: 0.5,
};

const LIGHT_DENSITY: EffectSettingSpec = EffectSettingSpec {
    key: "light_density",
    label_id: "effect.christmas_2026_options.light_density",
    min: 0.,
    max: 1.,
    step: 0.1,
    default: 0.6,
};

const SETTINGS: [EffectSettingSpec; 4] =
    [SNOW_INTENSITY, WIND_STRENGTH, WIND_GUSTINESS, LIGHT_DENSITY];

pub(super) const DESCRIPTOR: EffectDescriptor = EffectDescriptor {
    key: KEY,
    label_id: "effect.christmas_2026",
    settings: &SETTINGS,
};

#[derive(Clone, Copy, Debug, PartialEq)]
struct Settings {
    snow_intensity: f32,
    wind_strength: f32,
    wind_gustiness: f32,
    light_density: f32,
}

impl Settings {
    fn from_table(table: Option<&toml::Table>) -> Self {
        Self {
            snow_intensity: SNOW_INTENSITY.read_f32(table),
            wind_strength: WIND_STRENGTH.read_f32(table),
            wind_gustiness: WIND_GUSTINESS.read_f32(table),
            light_density: LIGHT_DENSITY.read_f32(table),
        }
    }
}

struct Snowflake {
    x: f32,
    y: f32,
    depth: f32,
    phase: f32,
    frequency: f32,
}

impl Snowflake {
    fn new(rng: &mut SmallRng) -> Self {
        Self {
            x: rng.random::<f32>(),
            y: rng.random::<f32>(),
            depth: rng.random::<f32>().powi(2),
            phase: rng.random_range(0.0..TAU),
            frequency: rng.random_range(0.55..1.1),
        }
    }

    fn advance(&mut self, dt: f32, width: f32, height: f32, wind: f32) {
        self.phase = (self.phase + dt * self.frequency) % TAU;
        let fall = (17. + 31. * self.depth) * dt;
        let drift = wind + self.phase.sin() * 0.22;
        self.x = (self.x + drift * fall / width).rem_euclid(1.);
        self.y = (self.y + fall / height).fract();
    }

    fn opacity(&self) -> f32 {
        let fade_in = (self.y / 0.06).min(1.);
        let fade_out = ((1. - self.y) / 0.22).min(1.);
        let side = self.x.min(1. - self.x);
        let edge_fade = (side / 0.025).min(1.);
        (0.24 + 0.42 * self.depth) * fade_in * fade_out * edge_fade
    }

    fn paint(&self, viewport: Bounds<Pixels>, dark: bool, window: &mut Window) {
        let alpha = self.opacity();
        let radius = 0.9 + 1.7 * self.depth;
        let center = position(viewport, self.x, self.y);
        let color = if dark {
            hsla(210. / 360., 0.34, 0.97, alpha)
        } else {
            hsla(210. / 360., 0.38, 0.69, alpha * 0.8)
        };
        if self.depth > 0.65 {
            let halo = radius * 1.65;
            window.paint_quad(fill(disc(center, halo), color.opacity(0.13)).corner_radii(px(halo)));
        }
        window.paint_quad(fill(disc(center, radius), color).corner_radii(px(radius)));
    }
}

struct WarmLight {
    x: f32,
    y: f32,
    radius: f32,
    hue: f32,
    progress: f32,
    lifetime: f32,
}

impl WarmLight {
    fn new(rng: &mut SmallRng) -> Self {
        let inset = rng.random_range(0.025..0.14);
        let (x, y) = match rng.random_range(0..3) {
            0 => (inset, rng.random_range(0.08..0.8)),
            1 => (1. - inset, rng.random_range(0.08..0.8)),
            _ => (rng.random_range(0.14..0.86), inset),
        };
        Self {
            x,
            y,
            radius: rng.random_range(1.4..2.8),
            hue: rng.random_range(32.0..45.0) / 360.,
            progress: 0.,
            lifetime: rng.random_range(5.0..9.),
        }
    }

    fn paint(&self, viewport: Bounds<Pixels>, dark: bool, window: &mut Window) {
        let intensity = (self.progress * PI).sin().powi(2);
        if intensity < 0.01 {
            return;
        }
        let bounds = disc(position(viewport, self.x, self.y), self.radius);
        let radius = px(self.radius);
        window.paint_drop_shadows(
            bounds,
            Corners::all(radius),
            &[BoxShadow {
                color: hsla(self.hue, 0.9, 0.55, 0.32 * intensity),
                offset: point(px(0.), px(0.)),
                blur_radius: radius * 3.5,
                spread_radius: radius,
                inset: false,
            }],
        );
        let core = hsla(
            self.hue,
            0.92,
            if dark { 0.79 } else { 0.51 },
            0.68 * intensity,
        );
        window.paint_quad(fill(bounds, core).corner_radii(radius));
    }
}

fn position(viewport: Bounds<Pixels>, x: f32, y: f32) -> Point<Pixels> {
    viewport.origin + point(viewport.size.width * x, viewport.size.height * y)
}

fn disc(center: Point<Pixels>, radius: f32) -> Bounds<Pixels> {
    let r = px(radius);
    Bounds::new(center - point(r, r), size(r * 2., r * 2.))
}

pub(super) struct Christmas2026 {
    settings: Settings,
    rng: SmallRng,
    time: f32,
    flakes: Vec<Snowflake>,
    lights: Vec<WarmLight>,
}

impl Christmas2026 {
    pub(super) fn new(options: Option<&toml::Table>) -> Self {
        Self::with_rng(options, SmallRng::from_rng(&mut rand::rng()))
    }

    fn with_rng(options: Option<&toml::Table>, rng: SmallRng) -> Self {
        Self {
            settings: Settings::from_table(options),
            rng,
            time: 0.,
            flakes: Vec::new(),
            lights: Vec::new(),
        }
    }

    fn populate(&mut self, width: f32, height: f32) {
        let area = (width * height / (1280. * 800.)).clamp(0.65, 1.85);
        let flakes = (88. * area * self.settings.snow_intensity).ceil() as usize;
        let lights = (16. * area * self.settings.light_density).ceil() as usize;
        self.flakes
            .resize_with(flakes, || Snowflake::new(&mut self.rng));
        self.lights.resize_with(lights, || {
            let mut light = WarmLight::new(&mut self.rng);
            light.progress = self.rng.random::<f32>();
            light
        });
    }
}

impl Effect for Christmas2026 {
    fn key(&self) -> &'static str {
        KEY
    }

    fn configure(&mut self, options: Option<&toml::Table>) {
        self.settings = Settings::from_table(options);
    }

    fn tick(&mut self, dt: f32, size: Size<Pixels>) -> bool {
        let width = f32::from(size.width);
        let height = f32::from(size.height);
        self.populate(width, height);
        if self.flakes.is_empty() && self.lights.is_empty() {
            return false;
        }
        if dt == 0. {
            return true;
        }

        self.time += dt;
        let gust = (self.time * 0.62).sin() * 0.32 + (self.time * 1.13).sin() * 0.14;
        let wind = self.settings.wind_strength * 0.85 + self.settings.wind_gustiness * gust;
        for flake in &mut self.flakes {
            flake.advance(dt, width, height, wind);
        }
        for light in &mut self.lights {
            light.progress += dt / light.lifetime;
            if light.progress >= 1. {
                *light = WarmLight::new(&mut self.rng);
            }
        }
        true
    }

    fn paint(&self, viewport: Bounds<Pixels>, dark: bool, window: &mut Window) {
        for light in &self.lights {
            light.paint(viewport, dark, window);
        }
        for flake in &self.flakes {
            flake.paint(viewport, dark, window);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn viewport() -> Size<Pixels> {
        size(px(1280.), px(800.))
    }

    #[test]
    fn snow_fades_and_returns_to_the_top_without_stopping() {
        let mut effect = Christmas2026::with_rng(None, SmallRng::seed_from_u64(7));
        effect.tick(0., viewport());
        let flake = &mut effect.flakes[0];
        flake.x = 0.5;
        flake.y = 0.5;
        let opacity = flake.opacity();
        flake.y = 0.9999;
        assert!(flake.opacity() < opacity * 0.01);
        effect.tick(0.05, viewport());
        assert!(effect.flakes[0].y < 0.01);
        assert!(effect.flakes[0].opacity() < opacity * 0.1);
        let top = effect.flakes[0].y;
        effect.tick(0.05, viewport());
        assert!(effect.flakes[0].y > top);
    }

    #[test]
    fn resizing_a_static_scene_preserves_positions_and_scales_density() {
        let mut effect = Christmas2026::with_rng(None, SmallRng::seed_from_u64(21));
        effect.tick(0., viewport());
        let flake = &effect.flakes[0];
        let light = &effect.lights[0];
        let before = (flake.x, flake.y, light.x, light.y, light.progress);
        let counts = (effect.flakes.len(), effect.lights.len());
        effect.tick(0., size(px(1920.), px(1080.)));
        let flake = &effect.flakes[0];
        let light = &effect.lights[0];
        assert_eq!(before, (flake.x, flake.y, light.x, light.y, light.progress));
        assert!(effect.flakes.len() > counts.0 && effect.lights.len() > counts.1);
    }

    #[test]
    fn lights_stay_near_the_edges_across_cycles_with_snow_disabled() {
        let options = toml::toml! { snow_intensity = 0 };
        let mut effect = Christmas2026::with_rng(Some(&options), SmallRng::seed_from_u64(3));
        for _ in 0..400 {
            assert!(effect.tick(0.05, viewport()));
            assert!(effect.flakes.is_empty());
            assert!(!effect.lights.is_empty());
            for light in &effect.lights {
                assert!(light.y <= 0.8);
                assert!(light.y < 0.15 || !(0.15..=0.85).contains(&light.x));
            }
        }
    }

    #[test]
    fn wind_and_gusts_change_drift_without_speeding_up_the_fall() {
        let trajectory = |strength, gustiness| {
            let mut effect = Christmas2026::with_rng(None, SmallRng::seed_from_u64(11));
            effect.settings.wind_strength = strength;
            effect.settings.wind_gustiness = gustiness;
            effect.tick(0., viewport());
            effect.flakes[0].x = 0.5;
            for _ in 0..40 {
                effect.tick(0.05, viewport());
            }
            (effect.flakes[0].x, effect.flakes[0].y)
        };
        let calm = trajectory(0., 0.);
        let steady = trajectory(1., 0.);
        let gusty = trajectory(1., 1.);
        assert!(calm.0 < steady.0 && steady.0 < gusty.0);
        assert_eq!(calm.1, steady.1);
        assert_eq!(steady.1, gusty.1);
    }

    #[test]
    fn settings_change_density_and_drift_without_resetting_snow() {
        let mut effect = Christmas2026::with_rng(None, SmallRng::seed_from_u64(11));
        effect.tick(0., viewport());
        let count = effect.flakes.len();
        effect.flakes[0].x = 0.5;
        let options = toml::toml! {
            snow_intensity = 1
            light_density = 0
            wind_strength = 1
            wind_gustiness = 0
        };
        effect.configure(Some(&options));
        effect.tick(0.05, viewport());
        assert!(effect.flakes.len() > count);
        assert!(effect.lights.is_empty());
        assert!(effect.flakes[0].x > 0.5 && effect.flakes[0].x < 0.51);
    }
}
