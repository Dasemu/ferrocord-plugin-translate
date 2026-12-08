//! `plugin.toml` stays consistent with the code.

use ferrocord_plugin_translate::api::{DEFAULT_URL, host_of};
use ferrocord_plugin_translate::i18n::Lang;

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
        hosts.contains(&host_of(DEFAULT_URL, Lang::En).unwrap().as_str()),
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
        [
            "target_language",
            "server_url",
            "api_secret",
            "api_key",
            "show_badge"
        ]
    );
    let target = &settings[0];
    let choices = target["choices"].as_array().unwrap();
    assert!(choices.len() <= 16);
    assert!(choices.contains(&target["default"]));
    assert_eq!(target["default"].as_str(), Some("auto"));
    // The API key is a keyring-backed secret (no default); the old plain
    // setting stays readable as a fallback.
    assert_eq!(settings[2]["type"].as_str(), Some("secret"));
    assert!(settings[2].get("default").is_none());
    assert_eq!(settings[3]["type"].as_str(), Some("string"));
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

#[test]
fn users_can_add_hosts_and_actions_are_filtered() {
    let m = manifest();
    assert_eq!(m["user_network_hosts"].as_bool(), Some(true));
    assert_eq!(m["version"].as_str(), Some(env!("CARGO_PKG_VERSION")));
    let actions = m["actions"].as_array().unwrap();
    let ids: Vec<&str> = actions.iter().map(|a| a["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["translate", "copy-translation", "clear-translations"]);
    for a in &actions[..2] {
        assert_eq!(
            a["when"].as_array().unwrap()[0].as_str(),
            Some("has_content")
        );
    }
}
