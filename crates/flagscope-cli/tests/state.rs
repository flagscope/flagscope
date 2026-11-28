//! End-to-end tests that need neither the feature store nor a saved list:
//! invalid feature IDs (RF-01.2) and builds are rejected before any query.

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
