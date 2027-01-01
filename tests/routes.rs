//! Route configuration is an allowlist, not a way to select arbitrary endpoints.
use egressloom::{settings::Routes, Denial};
use serde_json::{json, Value};
use std::time::Duration;

fn route(provider: &str, model: &str, timeout: u64) -> Value {
    json!({"enabled":true, "provider":provider, "model":model, "timeout_seconds":timeout})
}

fn sample() -> Value {
    json!({"schema":1,"routes":{"claude":route("anthropic","claude-test",30)}})
}

fn reject(input: &str) {
    assert_eq!(Routes::parse(input).err(), Some(Denial::Configuration));
}

#[test]
fn enabled_routes_resolve_independently_at_both_timeout_boundaries() {
    let mut config = sample();
    config["routes"]["codex"] = route("openai", "gpt-5", 5);
    config["routes"]["opencode"] = route("openai-compatible", "sample", 45);
    let routes = Routes::parse(&config.to_string()).unwrap();
    for (client, seconds) in [("claude", 30), ("codex", 5), ("opencode", 45)] {
        assert_eq!(routes.resolve(client), Ok(Duration::from_secs(seconds)));
    }
}

#[test]
fn omitted_disabled_and_reserved_routes_never_launch() {
    let mut config = sample();
    let partial = Routes::parse(&config.to_string()).unwrap();
    assert_eq!(partial.resolve("claude"), Ok(Duration::from_secs(30)));
    for client in ["codex", "opencode", "copilot", "jetbrains-ai"] {
        assert_eq!(partial.resolve(client), Err(Denial::Policy));
    }
    config["routes"]["claude"]["enabled"] = json!(false);
    for (client, provider) in [("copilot", "github"), ("jetbrains-ai", "jetbrains")] {
        config["routes"][client] = route(provider, "unconfigured", 30);
        reject(&config.to_string());
        config["routes"][client]["enabled"] = json!(false);
        let mut bad = config.clone();
        bad["routes"][client]["model"] = json!("claude-test");
        reject(&bad.to_string());
    }
    let disabled = Routes::parse(&config.to_string()).unwrap();
    for client in ["claude", "copilot", "jetbrains-ai"] {
        assert_eq!(disabled.resolve(client), Err(Denial::Policy));
    }
}

#[test]
fn schema_and_all_fields_are_mandatory_and_closed() {
    for input in [
        "",
        "null",
        "[]",
        "{}",
        r#"{"schema":1,"routes":{}}"#,
        r#"{"schema":1,"routes":[]}"#,
    ] {
        reject(input);
    }
    for key in ["schema", "routes"] {
        let mut config = sample();
        config.as_object_mut().unwrap().remove(key);
        reject(&config.to_string());
    }
    for key in ["enabled", "model", "provider", "timeout_seconds"] {
        let mut config = sample();
        config["routes"]["claude"]
            .as_object_mut()
            .unwrap()
            .remove(key);
        reject(&config.to_string());
    }
    for pointer in ["", "/routes", "/routes/claude"] {
        let mut config = sample();
        config.pointer_mut(pointer).unwrap()["unknown"] = json!(false);
        reject(&config.to_string());
    }
    let mut config = sample();
    config["routes"]["unknown"] = route("anthropic", "claude-test", 30);
    config["routes"]["unknown"]["enabled"] = json!(false);
    reject(&config.to_string());
}

#[test]
fn invalid_options_reject_the_whole_config_instead_of_falling_back() {
    for (path, bad) in [
        ("/schema", json!(2)),
        ("/schema", json!("1")),
        ("/schema", json!(1.0)),
        ("/routes/claude/provider", json!("openai")),
        ("/routes/claude/model", json!("gpt-5")),
        ("/routes/claude/enabled", json!("true")),
        ("/routes/claude/timeout_seconds", json!(-1)),
        ("/routes/claude/timeout_seconds", json!(4)),
        ("/routes/claude/timeout_seconds", json!(46)),
        ("/routes/claude/timeout_seconds", json!(5.5)),
        ("/routes/claude/timeout_seconds", json!("30")),
        ("/routes/claude/timeout_seconds", json!(true)),
    ] {
        let mut config = sample();
        config["routes"]["codex"] = route("openai", "gpt-5", 30);
        *config.pointer_mut(path).unwrap() = bad;
        reject(&config.to_string());
    }
}

#[test]
fn duplicate_keys_cannot_override_a_route_decision() {
    let rule = route("anthropic", "claude-test", 30).to_string();
    let config = sample().to_string();
    reject(&config.replace(r#""schema":1"#, r#""schema":1,"schema":1"#));
    reject(&config.replace(r#""enabled":true"#, r#""enabled":false,"enabled":true"#));
    reject(&format!(
        r#"{{"schema":1,"routes":{{"claude":{rule},"claude":{rule}}}}}"#
    ));
}

#[test]
fn installed_settings_have_predictable_precedence_and_no_working_directory_fallback() {
    use std::{fs, process::Command};
    let root = std::env::temp_dir().join(format!(
        "settings fixture {:016x}",
        getrandom::u64().unwrap()
    ));
    fs::create_dir(&root).unwrap();
    let user = if cfg!(target_os = "macos") {
        root.join("Library/Application Support/EgressLoom/routes.json")
    } else if cfg!(windows) {
        root.join("EgressLoom/routes.json")
    } else {
        root.join(".config/egressloom/routes.json")
    };
    let check = |file: Option<&std::path::Path>| {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_egressloom"));
        cmd.current_dir(&root)
            .env("HOME", &root)
            .env("APPDATA", &root)
            .env_remove("XDG_CONFIG_HOME")
            .env_remove("EGRESSLOOM_SETTINGS")
            .args(["doctor", "--check-settings"]);
        if let Some(path) = file {
            cmd.env("EGRESSLOOM_SETTINGS", path);
        }
        let out = cmd.output().unwrap();
        if out.status.success() {
            assert!(out.stderr.is_empty());
            Some(serde_json::from_slice::<Value>(&out.stdout).unwrap())
        } else {
            assert_eq!(out.status.code(), Some(2));
            assert!(out.stdout.is_empty());
            assert_eq!(out.stderr, b"Invalid or unreadable route settings.\n");
            None
        }
    };
    let local = root.join("routes.json");
    fs::write(&local, sample().to_string()).unwrap();
    assert_eq!(check(None).unwrap()["source"], "defaults");
    assert!(!user.exists());
    fs::create_dir_all(user.parent().unwrap()).unwrap();
    let mut disabled = sample();
    disabled["routes"]["claude"]["enabled"] = json!(false);
    fs::write(&user, disabled.to_string()).unwrap();
    assert_eq!(
        check(None).unwrap(),
        json!({"source":"user","protected":false,"enabled":[]})
    );
    assert!(check(Some(&root.join("missing"))).is_none());
    fs::write(&user, "private marker").unwrap();
    assert!(check(None).is_none());
    assert_eq!(
        check(Some(&local)).unwrap(),
        json!({"source":"override","protected":false,"enabled":["claude"]})
    );
    #[cfg(unix)]
    {
        fs::remove_file(&user).unwrap();
        std::os::unix::fs::symlink(&local, &user).unwrap();
        assert!(check(None).is_none());
    }
    fs::remove_dir_all(root).unwrap();
}
