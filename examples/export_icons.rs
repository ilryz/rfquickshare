//! Regenerate the Windows and catalogue artwork from the theme-aware panel glyph.
use resvg::{tiny_skia, usvg};
use std::{fs, path::Path};

fn output(name: &str, data: &[u8], check: bool) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(name);
    if check {
        assert!(
            fs::read(path).is_ok_and(|bytes| bytes == data),
            "Stale {name}"
        );
    } else {
        fs::write(path, data).unwrap();
    }
}

fn main() {
    let check = std::env::args().nth(1).as_deref() == Some("--check");
    let mask = include_str!("../assets/quick-share.svg").replace("\r\n", "\n");
    let group = mask[mask.find("<g ").unwrap()..mask.find("</g>").unwrap() + 4]
        .replace("currentColor", "#fafafa")
        .replacen("<g ", r#"<g transform="translate(4 4)" "#, 1);
    let badge = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="512" height="512" viewBox="0 0 32 32">
  <title>Quick Share</title>
  <rect width="32" height="32" rx="7" fill="#292929"/>
  {group}
</svg>
"##
    );
    let resolvers = usvg::Resolvers::default();
    let tree =
        usvg::Tree::from_data(badge.as_bytes(), &usvg::Options::default(), &resolvers).unwrap();
    let render = |size| {
        let scale = size as f32 / tree.size().width();
        let mut pixels = tiny_skia::Pixmap::new(size, size).unwrap();
        resvg::render(
            &tree,
            tiny_skia::Transform::from_scale(scale, scale),
            &mut pixels.as_mut(),
        );
        pixels.encode_png().unwrap()
    };
    output("docs/icon.svg", badge.as_bytes(), check);
    output("docs/icon.png", &render(512), check);

    // ICO uses a zero dimension to represent 256 pixels.
    let sizes = [16, 20, 24, 32, 40, 48, 64, 96, 128, 256];
    let mut ico = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut offset = 6 + 16 * sizes.len() as u32;
    let mut images = Vec::new();
    for size in sizes {
        let png = render(size);
        ico.extend([size as u8, size as u8, 0, 0, 1, 0, 32, 0]);
        let length = png.len() as u32;
        ico.extend(length.to_le_bytes());
        ico.extend(offset.to_le_bytes());
        offset += length;
        images.extend(png);
    }
    ico.extend(images);
    output("assets/quick-share.ico", &ico, check);
}
