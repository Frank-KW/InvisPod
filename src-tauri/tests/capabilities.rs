use serde_json::Value;
use std::{fs, path::PathBuf};

#[test]
fn main_window_can_finish_the_guarded_close_flow() {
    let capability_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("capabilities")
        .join("default.json");
    let capability: Value = serde_json::from_str(
        &fs::read_to_string(&capability_path).expect("default capability must be readable"),
    )
    .expect("default capability must be valid JSON");

    let windows = capability["windows"]
        .as_array()
        .expect("default capability must declare its windows");
    assert!(
        windows.iter().any(|window| window == "main"),
        "default capability must apply to the main window"
    );

    let permissions = capability["permissions"]
        .as_array()
        .expect("default capability must declare permissions");
    assert!(
        permissions
            .iter()
            .any(|permission| permission == "core:window:allow-destroy"),
        "the guarded close flow finishes with appWindow.destroy()"
    );
}
