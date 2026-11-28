//! Integration test of importing mach2 lists and finding saved lists (AD-32),
//! in a temporary folder.

use std::fs;

use flagscope_core::Build;
use flagscope_scanner::{Error, ScanOptions};

#[test]
fn a_mach2_list_is_imported_once_and_found_after_a_scanned_list() {
    let root = std::env::temp_dir().join(format!("flagscope-imported-{}", std::process::id()));
    let mut options = ScanOptions::for_this_machine().expect("Windows environment");
    options.lists_directory = root.join("lists");
    options.imported_directory = root.join("imported");
    let build = Build {
        major: 26_100,
        revision: 1,
    };
    fs::create_dir_all(&root).unwrap();
    let file = root.join("26100.1.txt");
    fs::write(
        &file,
        "## Unknown:\n  27285228: 27285228\n  Alpha|mach2.warning.duplicate0: 1\n\n## Other:\n  Beta: 2\n",
    )
    .unwrap();

    let saved = flagscope_scanner::import_mach2(&options, &file, build).unwrap();
    let list = flagscope_scanner::saved_list(&options, Some(build)).unwrap();
    assert_eq!(list.path, saved);
    let names: Vec<_> = list.features.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(
        names,
        ["27285228", "Alpha|mach2.warning.duplicate0", "Beta"]
    );

    // A second import of the same build is refused.
    assert!(matches!(
        flagscope_scanner::import_mach2(&options, &file, build),
        Err(Error::ListExists { .. })
    ));

    // A scanned list of the build is preferred to the imported one.
    fs::create_dir_all(&options.lists_directory).unwrap();
    let scanned = options.lists_directory.join("26100.1.txt");
    fs::write(&scanned, "Gamma: 3\n").unwrap();
    assert_eq!(
        flagscope_scanner::saved_list(&options, Some(build))
            .unwrap()
            .path,
        scanned
    );

    // A malformed file is refused and nothing is saved.
    let other = Build {
        major: 26_100,
        revision: 2,
    };
    let bad = root.join("bad.txt");
    fs::write(&bad, "Alpha: 1\nnot a feature\n").unwrap();
    assert!(matches!(
        flagscope_scanner::import_mach2(&options, &bad, other),
        Err(Error::NotAList { reason, .. }) if reason.contains("line 2")
    ));
    assert!(!options.imported_directory.join("26100.2.txt").exists());

    fs::remove_dir_all(&root).unwrap();
}
