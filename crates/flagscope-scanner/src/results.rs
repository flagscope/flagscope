//! Results of reading each distinct symbol file, kept between scans so that
//! an unchanged symbol file is never downloaded again (RF-17.1, AD-20).

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::io::{self, BufWriter, Write as _};
use std::path::{Path, PathBuf};

use flagscope_core::FeatureId;
use flagscope_symbols::PdbReference;

use crate::Extraction;

/// First line of a stored result.
const TITLE: &str = "# flagscope symbol file result";
/// Prefix of the lines that list names without a readable descriptor.
const UNREADABLE: &str = "# unreadable: ";

/// The file that holds the result of the symbol file `reference`.
pub(crate) fn path(directory: &Path, reference: &PdbReference) -> PathBuf {
    directory.join(format!("{}.txt", reference.server_path().replace('/', "_")))
}

/// Loads a stored result. Any missing or unreadable file gives `None`, so the
/// symbol file is simply read again.
pub(crate) fn load(directory: &Path, reference: &PdbReference) -> Option<Extraction> {
    let text = fs::read_to_string(path(directory, reference)).ok()?;
    if !text.starts_with(TITLE) {
        return None;
    }
    let unreadable = text
        .lines()
        .filter_map(|line| line.strip_prefix(UNREADABLE))
        .map(str::to_owned)
        .collect();
    let features = flagscope_core::read_list(text.as_bytes()).ok()?;
    Some(Extraction {
        features,
        unreadable,
    })
}

/// The components of every feature in the stored results of `directory`: the
/// names of the symbol files that hold it, without `.pdb`, sorted and distinct
/// (AD-49). A missing directory or an unreadable file adds nothing.
pub(crate) fn components(directory: &Path) -> HashMap<FeatureId, Vec<String>> {
    let mut found: HashMap<FeatureId, BTreeSet<String>> = HashMap::new();
    let Ok(entries) = fs::read_dir(directory) else {
        return HashMap::new();
    };
    for entry in entries.flatten() {
        let file = entry.file_name();
        // `<pdb>_<guid+age>_<pdb>.txt`, as `path` names it.
        let Some(component) = file
            .to_str()
            .and_then(|name| name.strip_suffix(".txt"))
            .and_then(|name| name.split_once(".pdb_"))
            .map(|(component, _)| component.to_owned())
        else {
            continue;
        };
        let Ok(text) = fs::read_to_string(entry.path()) else {
            continue;
        };
        if !text.starts_with(TITLE) {
            continue;
        }
        let Ok(features) = flagscope_core::read_list(text.as_bytes()) else {
            continue;
        };
        for feature in features {
            found
                .entry(feature.id)
                .or_default()
                .insert(component.clone());
        }
    }
    found
        .into_iter()
        .map(|(id, components)| (id, components.into_iter().collect()))
        .collect()
}

/// Stores a result, writing a temporary file first so that an interrupted
/// write never leaves a partial result.
pub(crate) fn save(
    directory: &Path,
    reference: &PdbReference,
    extraction: &Extraction,
) -> io::Result<()> {
    fs::create_dir_all(directory)?;
    let target = path(directory, reference);
    // The process ID keeps two scans running at once from writing the same file.
    let temporary = target.with_extension(format!("txt.{}.partial", std::process::id()));
    let written = (|| {
        let mut file = BufWriter::new(fs::File::create(&temporary)?);
        writeln!(file, "{TITLE}")?;
        for name in &extraction.unreadable {
            writeln!(file, "{UNREADABLE}{name}")?;
        }
        flagscope_core::write_list(file, &extraction.features)?;
        fs::rename(&temporary, &target)
    })();
    if written.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    written
}

#[cfg(test)]
mod tests {
    use super::*;
    use flagscope_core::{Feature, FeatureId};

    #[test]
    fn stored_result_is_loaded_back() {
        let directory =
            std::env::temp_dir().join(format!("flagscope-results-test-{}", std::process::id()));
        let reference = PdbReference {
            file_name: "shell32.pdb".to_owned(),
            guid: [7; 16],
            age: 1,
        };
        assert_eq!(load(&directory, &reference), None);

        let extraction = Extraction {
            features: vec![Feature {
                name: "Alpha".to_owned(),
                id: FeatureId(1),
            }],
            unreadable: vec!["Beta".to_owned()],
        };
        save(&directory, &reference, &extraction).unwrap();
        assert_eq!(load(&directory, &reference), Some(extraction));

        fs::write(path(&directory, &reference), "not a result\n").unwrap();
        assert_eq!(load(&directory, &reference), None);
        fs::remove_dir_all(&directory).unwrap();
    }

    #[test]
    fn components_map_each_feature_to_its_symbol_files() {
        let directory =
            std::env::temp_dir().join(format!("flagscope-components-test-{}", std::process::id()));
        assert!(components(&directory).is_empty());
        let result = |file_name: &str, features: &[(&str, u32)]| {
            let reference = PdbReference {
                file_name: file_name.to_owned(),
                guid: [3; 16],
                age: 2,
            };
            let extraction = Extraction {
                features: features
                    .iter()
                    .map(|&(name, id)| Feature {
                        name: name.to_owned(),
                        id: FeatureId(id),
                    })
                    .collect(),
                unreadable: Vec::new(),
            };
            save(&directory, &reference, &extraction).unwrap();
        };
        result("PrintWorkflowService.pdb", &[("1001620794", 62_763_728)]);
        result("shell32.pdb", &[("Shared", 7), ("Only", 8)]);
        result("explorer.pdb", &[("Shared", 7)]);
        fs::write(directory.join("notes.txt"), "not a result\n").unwrap();

        let found = components(&directory);
        assert_eq!(found[&FeatureId(62_763_728)], ["PrintWorkflowService"]);
        assert_eq!(found[&FeatureId(7)], ["explorer", "shell32"]);
        assert_eq!(found[&FeatureId(8)], ["shell32"]);
        assert_eq!(found.len(), 3);
        fs::remove_dir_all(&directory).unwrap();
    }
}
