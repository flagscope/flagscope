//! Embeds every translation file under `i18n/` (AD-41), so adding a language
//! is adding a file.

use std::fmt::Write as _;
use std::path::Path;
use std::{env, fs};

fn main() {
    let folder = Path::new(&env::var("CARGO_MANIFEST_DIR").expect("set by Cargo")).join("i18n");
    println!("cargo::rerun-if-changed={}", folder.display());
    let mut files: Vec<_> = fs::read_dir(&folder)
        .expect("the i18n folder exists")
        .map(|entry| entry.expect("readable i18n folder").path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "txt"))
        .collect();
    files.sort();
    let mut code = String::from(
        "/// Every embedded language: tag and file text.\npub static LANGUAGES: &[(&str, &str)] = &[\n",
    );
    for path in &files {
        let tag = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .expect("UTF-8 file name");
        writeln!(
            code,
            "    ({tag:?}, include_str!({:?})),",
            path.display().to_string()
        )
        .expect("write to a string");
    }
    code.push_str("];\n");
    let out = Path::new(&env::var("OUT_DIR").expect("set by Cargo")).join("languages.rs");
    fs::write(out, code).expect("write languages.rs");
}
