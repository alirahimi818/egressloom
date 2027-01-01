use super::*;

#[test]
fn allowlist_precedes_lookup_and_execution() {
    for name in ["", "./codex", "opencode --version", "sh", "../codex"] {
        assert_eq!(discover(name), Err("unsupported-client"));
    }
    assert_eq!(locate("codex", OsStr::new(".")), Err("not-found"));
}

#[test]
fn versions_are_exact_and_client_specific() {
    assert_eq!(
        supported("codex", "codex-cli 0.180.0\n").unwrap(),
        "0.180.0"
    );
    assert_eq!(supported("opencode", "1.19.6\r\n").unwrap(), "1.19.6");
    for line in [
        "1.19.6-preview",
        "1.19.60",
        "1.19.6\nmore",
        "codex-cli 0.180.0",
        "",
    ] {
        assert_eq!(supported("opencode", line), Err("unsupported-version"));
    }
}

#[cfg(unix)]
#[test]
fn isolated_profile_is_removed_after_probe() {
    let cwd = probe(
        Command::new("/bin/pwd"),
        OsStr::new("/bin"),
        Duration::from_secs(2),
    )
    .unwrap();
    let path = Path::new(cwd.trim_end());
    assert!(path
        .file_name()
        .unwrap()
        .to_string_lossy()
        .starts_with("egressloom-probe-"));
    assert!(!path.exists());
}

#[cfg(unix)]
#[test]
fn deadline_stops_a_stalled_probe() {
    let mut cmd = Command::new("/bin/sleep");
    cmd.arg("10");
    assert_eq!(
        probe(cmd, OsStr::new("/bin"), Duration::from_millis(30)),
        Err("timeout")
    );
}

#[test]
fn timeout_stops_the_wrapper_and_its_worker() {
    let outer = Profile::new().unwrap();
    let marker = outer.0.join("late-write");
    let mut cmd = Command::new("/bin/sh");
    cmd.arg("-c")
        .arg("(sleep 1; echo leaked > \"$1\") & wait")
        .arg("fixture")
        .arg(&marker);
    assert_eq!(
        probe(cmd, OsStr::new("/bin:/usr/bin"), Duration::from_millis(300)),
        Err("timeout")
    );
    thread::sleep(Duration::from_secs(1));
    assert!(!marker.exists());
}
