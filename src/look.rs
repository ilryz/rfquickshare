//! RustyFiles' versioned add-on appearance. Only the panel owner watches the file.
//! A launch from the Dock or another process must not replace it with a stale snapshot.
use gpui_kit::{Hsla, WindowBackgroundAppearance as Background, rgba};
use serde::Deserialize;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Material {
    Mica,
    MicaAlt,
    Acrylic,
    Solid,
    Glass,
}

impl Material {
    pub fn background(self) -> Background {
        match self {
            Self::Mica => Background::MicaBackdrop,
            Self::MicaAlt => Background::MicaAltBackdrop,
            Self::Acrylic => Background::Blurred,
            Self::Solid => Background::Opaque,
            Self::Glass => Background::Transparent,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
pub struct Glass {
    pub frost: u8,
    pub tint: u8,
    pub refraction: u8,
    pub saturation: u8,
    pub surface: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Color(u32);

impl Color {
    pub fn hsla(self) -> Hsla {
        rgba(self.0).into()
    }
}

impl<'de> Deserialize<'de> for Color {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        use serde::de::Error;
        let s = String::deserialize(d)?;
        let hex = s
            .strip_prefix('#')
            .ok_or_else(|| D::Error::custom("expected #"))?;
        if !matches!(hex.len(), 6 | 8) || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(D::Error::custom("expected RGB or RGBA"));
        }
        let value = u32::from_str_radix(hex, 16).map_err(D::Error::custom)?;
        Ok(Self(if hex.len() == 6 {
            (value << 8) | 255
        } else {
            value
        }))
    }
}

#[derive(Debug, Deserialize, Eq, PartialEq)]
pub struct Palette {
    pub window: Color,
    pub content: Color,
    pub card: Color,
    pub text: Color,
    pub text_secondary: Color,
    pub divider: Color,
    pub accent_text: Color,
    pub hover: Color,
    pub pressed: Color,
    pub selection: Color,
    pub danger: Color,
}

#[derive(Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Theme {
    Light,
    Dark,
    Black,
}

#[derive(Debug, Deserialize, Eq, PartialEq)]
pub struct Look {
    version: u32,
    theme: Theme,
    pub language: String,
    pub accent: Color,
    pub font: String,
    text_percent: u16,
    pub material: Material,
    pub glass: Option<Glass>,
    pub colors: Palette,
}

impl Look {
    fn parse(bytes: &[u8]) -> Option<Self> {
        let mut v: Self = serde_json::from_slice(bytes).ok()?;
        if v.version != 1 || v.language.trim().is_empty() || v.font.len() > 256 {
            return None;
        }
        if v.theme == Theme::Black {
            v.material = Material::Solid;
        }
        if v.material == Material::Glass {
            let g = v.glass?;
            if [g.frost, g.tint, g.refraction, g.saturation, g.surface]
                .iter()
                .any(|&v| v > 100)
            {
                return None;
            }
        }
        Some(v)
    }

    pub fn dark(&self) -> bool {
        self.theme != Theme::Light
    }

    pub fn scale(&self) -> f32 {
        self.text_percent.clamp(87, 125) as f32 / 100.
    }

    // Match rf-app/theme.rs glass_washes. The exported colours are the base palette.
    pub fn layers(&self, running: bool, solid: bool) -> (Hsla, Hsla) {
        let mut window = self.colors.window.hsla();
        let mut content = self.colors.content.hsla();
        if self.theme == Theme::Black {
            return (rgba(0x000000ff).into(), rgba(0).into());
        }
        if solid || self.material == Material::Solid {
            window.a = 1.;
        } else if running && let Some(g) = self.glass {
            let t = f32::from(g.surface) / 50.;
            let wash = |mid: f32, max: f32| mid * t.min(1.) + (max - mid) * (t - 1.).max(0.);
            (window.a, content.a) = if self.dark() {
                (wash(0.18, 0.40), wash(0.22, 0.45))
            } else {
                (wash(0.20, 0.30), wash(0.35, 0.50))
            };
        }
        (window, content)
    }
}

fn location(explicit: Option<PathBuf>, exe: &Path) -> Option<PathBuf> {
    explicit.filter(|p| p.is_absolute()).or_else(|| {
        // <add-ons>/<id>/<version>/rfquickshare.exe
        Some(exe.parent()?.parent()?.parent()?.join("look.json"))
    })
}

pub struct Watch {
    path: PathBuf,
    stamp: Option<(SystemTime, u64)>,
}

impl Watch {
    pub fn new() -> Option<Self> {
        let explicit = std::env::var_os("RUSTYFILES_LOOK").map(PathBuf::from);
        let path = location(explicit, &std::env::current_exe().ok()?)?;
        Some(Self { path, stamp: None })
    }

    pub fn start(mut self, tx: futures::channel::mpsc::UnboundedSender<crate::panel::Msg>) {
        use crate::panel::Msg;
        if let Some(next) = self.changed() {
            let _ = tx.unbounded_send(Msg::Look(Box::new(next)));
        }
        std::thread::spawn(move || {
            while !tx.is_closed() {
                std::thread::sleep(std::time::Duration::from_secs(1));
                if let Some(next) = self.changed() {
                    let _ = tx.unbounded_send(Msg::Look(Box::new(next)));
                }
            }
        });
    }

    /// The host atomically replaces the whole file. Keep the last good look on a
    /// transient read failure, a missing file, or a future incompatible version.
    pub fn changed(&mut self) -> Option<Look> {
        const LIMIT: u64 = 64 * 1024;
        let meta = std::fs::metadata(&self.path).ok()?;
        let stamp = (meta.modified().ok()?, meta.len());
        if !meta.is_file() || meta.len() > LIMIT || self.stamp == Some(stamp) {
            return None;
        }
        let mut bytes = Vec::new();
        std::fs::File::open(&self.path)
            .ok()?
            .take(LIMIT + 1)
            .read_to_end(&mut bytes)
            .ok()?;
        if bytes.len() as u64 > LIMIT {
            return None;
        }
        let look = Look::parse(&bytes)?;
        self.stamp = Some(stamp);
        Some(look)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> serde_json::Value {
        json!({
            "version":1,"theme":"dark","theme_setting":"system","language":"ru",
            "accent":"#29F7FF","font":"Segoe UI Variable Text","text_percent":112,
            "material":"glass","glass":{"frost":72,"tint":50,"refraction":40,"saturation":35,"surface":50},
            "colors":{"window":"#20202066","content":"#14141473","card":"#2C2C2C","text":"#FFFFFFF0",
                "text_secondary":"#FFFFFFB3","divider":"#FFFFFF12","accent_text":"#000000E6",
                "hover":"#FFFFFF0F","pressed":"#FFFFFF1A","selection":"#FFFFFF16","danger":"#FF99A4"},
            "future":true
        })
    }

    #[test]
    fn host_path_and_standalone_layout() {
        let exe = Path::new(r"C:\тест сборки\addons\rfquickshare\1.2.3\rfquickshare.exe");
        let other = PathBuf::from(r"D:\Host portable\addons\look.json");
        assert_eq!(location(Some(other.clone()), exe), Some(other));
        assert_eq!(
            location(None, exe).unwrap(),
            Path::new(r"C:\тест сборки\addons\look.json")
        );
    }

    #[test]
    fn reads_palette_and_glass_with_correct_alpha() {
        let v = Look::parse(sample().to_string().as_bytes()).unwrap();
        assert_eq!(v.accent.0, 0x29f7ffff);
        assert_eq!(v.colors.text.0, 0xfffffff0);
        assert_eq!(v.scale(), 1.12);
        assert_eq!(v.glass.unwrap().frost, 72);
        let (w, c) = v.layers(true, false);
        assert_eq!((w.a, c.a), (0.18, 0.22));
        assert_eq!(v.layers(false, true).0.a, 1.);
    }

    #[test]
    fn materials_and_black_override() {
        for (name, expected) in [
            ("mica", Background::MicaBackdrop),
            ("mica_alt", Background::MicaAltBackdrop),
            ("solid", Background::Opaque),
            ("acrylic", Background::Blurred),
            ("glass", Background::Transparent),
        ] {
            let mut s = sample();
            s["theme"] = json!("light");
            s["material"] = json!(name);
            let v = Look::parse(s.to_string().as_bytes()).unwrap();
            assert!(!v.dark());
            assert_eq!(v.material.background(), expected);
            s["theme"] = json!("black");
            let black = Look::parse(s.to_string().as_bytes()).unwrap();
            assert_eq!(black.material, Material::Solid);
            assert_eq!(black.layers(false, false).0, Hsla::from(rgba(0xff)));
        }
    }

    #[test]
    fn watches_replacements_and_ignores_invalid_data() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("look.json");
        let mut reader = Watch {
            path: path.clone(),
            stamp: None,
        };
        assert!(reader.changed().is_none());
        let mut s = sample();
        std::fs::write(&path, s.to_string()).unwrap();
        assert_eq!(reader.changed().unwrap().language, "ru");
        assert!(reader.changed().is_none());
        for (key, value) in [
            ("version", json!(2)),
            ("accent", json!("#ZZZZZZ")),
            ("glass", json!(null)),
        ] {
            let mut invalid = s.clone();
            invalid[key] = value;
            std::fs::write(&path, invalid.to_string()).unwrap();
            assert!(reader.changed().is_none());
        }
        s["language"] = json!("fr");
        s["font"] = json!("Arial");
        s["text_percent"] = json!(125);
        let temp = dir.path().join("look.tmp");
        std::fs::write(&temp, s.to_string()).unwrap();
        std::fs::rename(temp, path).unwrap();
        let changed = reader.changed().unwrap();
        assert_eq!(
            (
                changed.language.as_str(),
                changed.font.as_str(),
                changed.scale()
            ),
            ("fr", "Arial", 1.25)
        );
    }

    /// Run separately on a Windows 11 desktop. Exercise a real GPUI window and the
    /// production file watcher, never the user's settings, clipboard or network.
    #[test]
    #[ignore = "requires an interactive Windows 11 desktop"]
    fn live_window_tracks_file_without_losing_draft() {
        use crate::i18n::{Key, Language};
        use crate::panel::Panel;
        use futures::{StreamExt, channel::mpsc};
        use gpui_kit::{AppContext, WindowKind, WindowOptions};
        use windows::Win32::Graphics::Dwm::{
            DWMSBT_MAINWINDOW, DWMSBT_NONE, DWMSBT_TABBEDWINDOW, DWMSBT_TRANSIENTWINDOW,
            DWMWA_SYSTEMBACKDROP_TYPE, DwmGetWindowAttribute,
        };

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("look.json");
        let mut sample = sample();
        sample["material"] = json!("mica");
        sample["text_percent"] = json!(100);
        sample["glass"] = json!(null);
        if let Some(from) = std::env::var_os("RFQS_TEST_LOOK") {
            sample = serde_json::from_slice(&std::fs::read(from).unwrap()).unwrap();
        }
        let cases = [
            ("mica", "ru", 100, DWMSBT_MAINWINDOW),
            ("mica_alt", "fr", 112, DWMSBT_TABBEDWINDOW),
            ("acrylic", "de", 125, DWMSBT_TRANSIENTWINDOW),
            ("solid", "xx", 87, DWMSBT_NONE),
        ];
        let (tx, mut rx) = mpsc::unbounded();
        let watch = Watch {
            path: path.clone(),
            stamp: None,
        };
        let mut write = move |n: usize| {
            let (material, lang, size, _) = cases[n];
            if n > 0 {
                sample["language"] = json!(lang);
                sample["theme"] = json!(if n == 3 { "black" } else { "light" });
                sample["material"] = json!(material);
                sample["text_percent"] = json!(size);
                sample["font"] = json!("Arial");
                sample["accent"] = json!("#FF8800");
            }
            let tmp = path.with_extension("tmp");
            std::fs::write(&tmp, sample.to_string()).unwrap();
            std::fs::rename(tmp, &path).unwrap();
        };
        write(0);
        watch.start(tx.clone());
        gpui_kit::application()
            .with_assets(gpui_kit::assets::AllAssets)
            .run(move |cx| {
                gpui_kit::init(cx);
                let options = WindowOptions {
                    show: false,
                    focus: false,
                    titlebar: None,
                    kind: WindowKind::PopUp,
                    window_background: Background::Transparent,
                    ..Default::default()
                };
                let home = dir.path().to_path_buf();
                let win = cx
                    .open_window_sync(options, move |w, cx| {
                        cx.new(|cx| Panel::new(home, false, tx, w, cx))
                    })
                    .unwrap();
                cx.spawn(async move |cx| {
                    for (n, (name, language, size, expected)) in cases.into_iter().enumerate() {
                        let msg = rx.next().await.unwrap();
                        win.update(cx, |p, w, c| {
                            if n == 0 {
                                p.hidden = false;
                                p.payload.paths.push("draft.txt".into());
                            }
                            p.event(msg, w, c);
                            let mut seen = DWMSBT_NONE;
                            unsafe {
                                DwmGetWindowAttribute(
                                    crate::native::hwnd(w),
                                    DWMWA_SYSTEMBACKDROP_TYPE,
                                    &mut seen as *mut _ as _,
                                    std::mem::size_of_val(&seen) as u32,
                                )
                                .unwrap();
                            }
                            assert_eq!(seen, expected);
                            assert_eq!(
                                p.t(Key::Settings),
                                Language::from_tag(language).text(Key::Settings)
                            );
                            let look = p.look.as_ref().unwrap();
                            assert_eq!(look.text_percent, size);
                            if n > 0 {
                                assert_eq!(look.font, "Arial");
                                assert_eq!(look.accent.0, 0xff8800ff);
                            }
                            assert_eq!(p.payload.paths, vec![PathBuf::from("draft.txt")]);
                            println!("PASS {name} {language} {size}%, preserved draft");
                        })
                        .unwrap();
                        if n + 1 < cases.len() {
                            write(n + 1);
                        }
                    }
                    drop(dir);
                    cx.update(|cx| cx.quit());
                })
                .detach();
            });
    }
}
