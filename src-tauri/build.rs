use std::{env, fs, path::Path};

fn main() {
    embed_locales();
    tauri_build::build()
}

/// Embeds every ui/locales/<tag>.json, so adding a language is adding one file (see i18n.rs).
fn embed_locales() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../ui/locales");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut tags: Vec<String> = fs::read_dir(&dir)
        .expect("ui/locales")
        .filter_map(|e| {
            let path = e.ok()?.path();
            println!("cargo:rerun-if-changed={}", path.display());
            (path.extension()? == "json").then(|| path.file_stem()?.to_str().map(String::from))?
        })
        .collect();
    tags.sort();
    let entries: String = tags
        .iter()
        .map(|tag| format!("    ({tag:?}, include_str!({:?})),\n", dir.join(format!("{tag}.json")).display().to_string()))
        .collect();
    let out = Path::new(&env::var("OUT_DIR").unwrap()).join("locales.rs");
    fs::write(out, format!("pub static LOCALES: &[(&str, &str)] = &[\n{entries}];\n")).unwrap();
}
