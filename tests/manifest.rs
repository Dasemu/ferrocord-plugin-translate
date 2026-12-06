//! `plugin.toml` stays consistent with the code.

use ferrocord_plugin_translate::api::{DEFAULT_URL, host_of};

fn manifest() -> toml::Table {
    include_str!("../plugin.toml")
        .parse()
        .expect("plugin.toml parses")
}

#[test]
fn default_server_host_is_declared() {
    let m = manifest();
    let hosts: Vec<&str> = m["network_hosts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|h| h.as_str().unwrap())
        .collect();
    assert!(hosts.len() >= 2 && hosts.len() <= 16);
    assert!(
        hosts.contains(&host_of(DEFAULT_URL).unwrap().as_str()),
        "the default server's host is declared"
    );
}

#[test]
fn settings_defaults_are_valid() {
    let m = manifest();
    let settings = m["settings"].as_array().unwrap();
    let keys: Vec<&str> = settings
        .iter()
        .map(|s| s["key"].as_str().unwrap())
        .collect();
    assert_eq!(
        keys,
        ["target_language", "server_url", "api_key", "show_badge"]
    );
    let target = &settings[0];
    let choices = target["choices"].as_array().unwrap();
    assert!(choices.len() <= 16);
    assert!(choices.contains(&target["default"]));
    assert_eq!(
        settings[1]["default"].as_str(),
        Some(ferrocord_plugin_translate::api::DEFAULT_URL)
    );
}

#[test]
fn minimal_permissions() {
    let m = manifest();
    let mut p: Vec<&str> = m["permissions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    p.sort();
    assert_eq!(
        p,
        ["clipboard", "composer", "decorations", "network", "storage"]
    );
    assert!(m.get("events").is_none(), "no message observers needed");
}
