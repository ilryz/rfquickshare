//! Generate typed keys and immutable string tables, with no runtime file access.
use std::{collections::BTreeMap, env, fmt::Write, fs, path::PathBuf};

#[path = "assets/windows.rs"]
mod resources;

fn main() {
    resources::embed("assets", "rfquickshare", "Quick Share");
    println!("cargo:rerun-if-changed=locales");
    let mut locales = BTreeMap::new();
    for file in fs::read_dir("locales").unwrap() {
        let path = file.unwrap().path();
        if path.extension().is_none_or(|x| x != "json") {
            continue;
        }
        let tag = path
            .file_stem()
            .unwrap()
            .to_str()
            .unwrap()
            .to_ascii_lowercase();
        let data = fs::read_to_string(&path).unwrap();
        let strings: BTreeMap<String, String> =
            serde_json::from_str(&data).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert!(
            locales.insert(tag.clone(), strings).is_none(),
            "Duplicate locale: {tag}"
        );
    }
    let en = &locales["en"];
    let mut code = String::from("#[derive(Clone, Copy, Debug)] pub enum Key {\n");
    for key in en.keys() {
        assert!(
            key.starts_with(|c: char| c.is_ascii_uppercase())
                && key.bytes().all(|c| c.is_ascii_alphanumeric()),
            "Invalid key: {key}"
        );
        writeln!(code, "{key},").unwrap();
    }
    writeln!(code, "}}\ntype Table = [&'static str; {}];", en.len()).unwrap();
    code.push_str("static CATALOGS: &[(&str, &Table)] = &[\n");
    for (tag, strings) in &locales {
        assert!(
            en.keys().eq(strings.keys()),
            "{tag}: keys must match locales/en.json"
        );
        writeln!(code, "({tag:?}, &[").unwrap();
        for (key, value) in strings {
            assert!(
                !value.trim().is_empty() && value.trim() == value,
                "{tag}: invalid {key}"
            );
            assert_eq!(
                en[key].lines().count(),
                value.lines().count(),
                "{tag}: lines in {key}"
            );
            writeln!(code, "{value:?},").unwrap();
        }
        code.push_str("]),\n");
    }
    code.push_str("];\n");
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("locales.rs"),
        code,
    )
    .unwrap();
}
