//! End-to-end tests of `flagscope state` that do not read the feature store:
//! the value is rejected before any query (RF-01.2).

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
