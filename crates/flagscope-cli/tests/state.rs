//! End-to-end tests that change nothing: invalid feature IDs (RF-01.2,
//! RF-03.3), builds, and elevated-step inputs (AD-37) are rejected first.

use std::process::Command;

#[test]
fn values_that_are_not_feature_ids_are_rejected() {
    for value in ["abc", "-1", "4294967296"] {
        let result = Command::new(env!("CARGO_BIN_EXE_flagscope"))
            .args(["state", value])
            .output()
            .expect("run flagscope");

        assert!(!result.status.success(), "{value}");
        assert!(result.stdout.is_empty(), "{value}");
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(
            stderr.contains(&format!("\"{value}\" is not a feature ID")),
            "{value}: {stderr}"
        );
    }
}

#[test]
fn a_value_that_is_not_a_build_is_rejected() {
    let result = Command::new(env!("CARGO_BIN_EXE_flagscope"))
        .args(["search", "explorer", "--build", "26100.2314_WNC"])
        .output()
        .expect("run flagscope");

    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(
        stderr.contains("\"26100.2314_WNC\" is not a build"),
        "{stderr}"
    );
}

#[test]
fn a_change_with_an_invalid_id_is_rejected_before_elevation() {
    let result = Command::new(env!("CARGO_BIN_EXE_flagscope"))
        .args(["enable", "1", "abc"])
        .output()
        .expect("run flagscope");

    assert!(!result.status.success());
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(stderr.contains("\"abc\" is not a feature ID"), "{stderr}");
}

#[test]
fn the_elevated_step_refuses_a_file_outside_its_operations_folder() {
    let file = std::env::temp_dir().join(format!("flagscope-apply-{}.txt", std::process::id()));
    std::fs::write(&file, "enable 1\n").expect("write the test file");

    let result = Command::new(env!("CARGO_BIN_EXE_flagscope"))
        .arg("apply")
        .arg(&file)
        .output()
        .expect("run flagscope");
    let _ = std::fs::remove_file(&file);

    assert!(!result.status.success());
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(
        stderr.contains("not an operation file of flagscope"),
        "{stderr}"
    );
}
