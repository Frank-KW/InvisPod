use serde_json::Value;
use std::{fs, path::PathBuf};

#[test]
fn main_window_has_required_custom_chrome_permissions() {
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
    assert!(
        permissions
            .iter()
            .any(|permission| permission == "core:window:allow-start-dragging"),
        "the custom title bar delegates drag gestures to start_dragging()"
    );

    let opener = permissions
        .iter()
        .find(|permission| permission["identifier"] == "opener:allow-open-url")
        .expect("external links must use an explicitly scoped opener permission");
    let allowed_urls = opener["allow"]
        .as_array()
        .expect("the opener permission must list its allowed URLs");
    let expected_urls = [
        "https://frank-kw.github.io/InvisPod/privacy/",
        "https://frank-kw.github.io/InvisPod/support/",
        "mailto:frank.wong@cambtic.com",
    ];
    assert_eq!(
        allowed_urls.len(),
        expected_urls.len(),
        "the opener permission must not grant broader URL access"
    );
    for expected in expected_urls {
        assert!(
            allowed_urls.iter().any(|entry| entry["url"] == expected),
            "the opener scope must include {expected}"
        );
    }
}
