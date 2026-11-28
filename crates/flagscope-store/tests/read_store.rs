//! Integration test against the real feature store of the machine it runs on.

use flagscope_store::{configured_states, feature_state};

#[test]
#[ignore = "reads the real Windows feature store; run with --ignored on Windows 11"]
fn the_list_agrees_with_the_single_feature_query() {
    let states = configured_states().expect("read every configuration");
    assert!(
        !states.is_empty(),
        "a Windows 11 store holds configurations"
    );
    for &(id, state) in &states {
        assert_eq!(
            feature_state(id).expect("read one configuration"),
            state,
            "{id}"
        );
    }
}
