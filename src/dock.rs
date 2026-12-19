//! Same rf-glass engine, wash, motion and palette as RustyFiles' Control Centre.
//! Read settings before opening GPUI. Relay the snapshot to the owner on every launch.
use gpui_kit::{Window, WindowAppearance};
use serde::{Deserialize, Serialize};
use std::time::Instant;

#[derive(Debug, Serialize, Deserialize, Clone, Copy)]
pub struct Live {
    pub dark: bool,
    pub glass: bool,
    pub animate: bool,
    pub colors: [u32; 10],
}

#[derive(Default, Debug, Serialize, Deserialize, Clone, Copy)]
pub struct Placement {
    pub enabled: bool,
    pub right: bool,
    pub reserve: bool,
    pub tall: bool,
    pub size: f32,
    pub side: f32,
}

#[derive(Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Style {
    pub live: Option<Live>,
    pub placement: Placement,
    pub flat: bool,
    pub reduced_motion: bool,
    pub look: [Option<u8>; 4],
    pub opacity: Option<u8>,
    pub accent: Option<[u32; 2]>,
    pub text: Option<u32>,
}

fn color(value: &str) -> Option<u32> {
    let v = value.trim().trim_start_matches('#');
    if !v.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    match v.len() {
        6 => u32::from_str_radix(v, 16).ok(),
        3 => u32::from_str_radix(&v.chars().flat_map(|c| [c, c]).collect::<String>(), 16).ok(),
        _ => None,
    }
}

fn shades(base: u32) -> [u32; 2] {
    let mix = |target: f32, t: f32| {
        [0, 8, 16].into_iter().fold(0u32, |out, shift| {
            let v = ((base >> shift) & 255) as f32;
            out | (((v + (target - v) * t).round() as u32) << shift)
        })
    };
    [mix(255., 0.36), mix(0., 0.15)]
}

fn system_shades() -> Option<[u32; 2]> {
    let key = windows_registry::CURRENT_USER
        .open(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent")
        .ok()?;
    let data = key.get_value("AccentPalette").ok()?;
    let raw: &[u8] = &data;
    let read = |i: usize| u32::from_be_bytes([0, raw[i], raw[i + 1], raw[i + 2]]);
    (raw.len() >= 28).then(|| [read(4), read(16)])
}

impl Style {
    pub fn load(from_dock: bool) -> Self {
        let config = std::env::var_os("RUSTYFILES_CONFIG_DIR")
            .filter(|p| !p.is_empty())
            .map(std::path::PathBuf::from)
            .or_else(|| dirs::config_dir().map(|p| p.join("rustyfiles")));
        let table = config
            .and_then(|p| std::fs::read_to_string(p.join("settings.toml")).ok())
            .and_then(|s| toml::from_str(&s).ok())
            .unwrap_or_default();
        let mut style = Self::from_settings(&table);
        if from_dock {
            style.live = std::env::var("RFQUICKSHARE_DOCK_STYLE")
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok());
        }
        style.accent = style.accent.or_else(system_shades);
        style.flat |= std::env::var_os("RUSTYFILES_NO_BACKDROP").is_some();
        style
    }

    fn from_settings(t: &toml::Table) -> Self {
        let flag = |name: &str| {
            t.get(name)
                .and_then(toml::Value::as_bool)
                .unwrap_or_default()
        };
        let word = |name: &str| {
            t.get(name)
                .and_then(toml::Value::as_str)
                .unwrap_or_default()
        };
        let percent = |name: &str| {
            t.get(name)
                .and_then(toml::Value::as_integer)
                .map(|v| v.clamp(0, 100) as u8)
        };
        let size = t
            .get("dock_size")
            .and_then(toml::Value::as_float)
            .filter(|x| x.is_finite())
            .unwrap_or(1.)
            .clamp(0.5, 2.) as f32;
        let side = if t.get("dock_side_same").and_then(toml::Value::as_bool) == Some(false) {
            t.get("dock_side_size")
                .and_then(toml::Value::as_integer)
                .unwrap_or(100)
                .clamp(50, 200) as f32
                / 100.
        } else {
            size
        };
        Self {
            placement: Placement {
                enabled: flag("dock_enabled"),
                right: word("dock_position") == "right",
                reserve: flag("dock_reserve"),
                tall: flag("dock_side_tall"),
                size,
                side,
            },
            flat: flag("dock_opaque")
                || flag("dock_performance")
                || word("dock_panel_backdrop") == "solid",
            reduced_motion: word("animations") == "off",
            look: ["hg_frost", "hg_tint", "hg_refraction", "hg_saturation"].map(percent),
            opacity: percent("dock_opacity"),
            accent: color(word("accent_color")).map(shades),
            text: color(word("dock_text_color")),
            live: None,
        }
    }

    pub fn dark(&self, theme: &str, w: &Window) -> bool {
        self.live.map(|s| s.dark).unwrap_or_else(|| match theme {
            "light" => false,
            "dark" | "black" => true,
            _ => !matches!(
                w.appearance(),
                WindowAppearance::Light | WindowAppearance::VibrantLight
            ),
        })
    }
}

#[derive(Default)]
pub struct Glass {
    hwnd: Option<isize>,
    opened: Option<Instant>,
}

impl Glass {
    pub fn open(&mut self, w: &Window, style: &Style, theme: &str) {
        self.close();
        let id = crate::native::hwnd(w).0 as isize;
        if style.live.map_or(!style.reduced_motion, |s| s.animate) {
            self.opened = Some(Instant::now());
        }
        if style.flat || style.live.is_some_and(|s| !s.glass) {
            return;
        }
        let [f, t, r, s] = style.look;
        rf_glass::set_look(rf_glass::LookParams {
            frost: f.unwrap_or(52) as f32,
            tint: t.unwrap_or(50) as f32,
            refraction: r.unwrap_or(67) as f32,
            saturation: s.unwrap_or(62) as f32,
        });
        rf_glass::set_tint_opacity_override(style.opacity.map(|v| v as f32 / 100.));
        if rf_glass::attach(id, style.dark(theme, w)) {
            self.hwnd = Some(id);
        } else {
            rf_glass::detach(id);
        }
    }

    pub fn frame(&mut self, w: &mut Window) -> (bool, f32) {
        let mut running = false;
        if let Some(id) = self.hwnd {
            match rf_glass::state(id) {
                rf_glass::GlassState::Running => running = true,
                rf_glass::GlassState::Starting => w.request_animation_frame(),
                _ => {
                    rf_glass::detach(id);
                    self.hwnd = None;
                }
            }
        }
        let mut opacity = 1.;
        if let Some(start) = self.opened {
            let x = start.elapsed().as_secs_f32() / 0.120;
            if x < 1. {
                // rf_win::dock::spring::curve, critically damped, normalised at 120 ms.
                let at = |t: f32| 1. - (1. + t) * (-t).exp();
                opacity = at(7.854 * x) / at(7.854);
                w.request_animation_frame();
            } else {
                self.opened = None;
            }
        }
        (running, opacity)
    }

    pub fn close(&mut self) {
        self.opened = None;
        if let Some(id) = self.hwnd.take() {
            rf_glass::detach(id);
        }
    }
}
impl Drop for Glass {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_follow_dock_scaling_and_appearance() {
        let t=toml::from_str("dock_size=0.9\ndock_enabled=true\ndock_opaque=true\naccent_color='#abc'\nhg_frost=120\ndock_opacity=73").unwrap();
        let s = Style::from_settings(&t);
        assert!(s.flat && s.placement.enabled);
        assert_eq!(s.placement.side, 0.9);
        assert_eq!(s.accent, Some(shades(0xaabbcc)));
        assert_eq!(s.look[0], Some(100));
        assert_eq!(s.opacity, Some(73));
    }
    #[test]
    fn relay_preserves_live_palette_and_placement() {
        let s = Style {
            live: Some(Live {
                dark: true,
                glass: false,
                animate: true,
                colors: [0x4cc2ffff; 10],
            }),
            ..Style::default()
        };
        let decoded: Style = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
        assert_eq!(decoded.live.unwrap().colors[8], 0x4cc2ffff);
        assert!(!decoded.live.unwrap().glass);
    }
}
