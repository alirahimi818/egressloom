//! Test only synthetic history passed to the engine, never the developer's repo.
use egressloom::{
    offline::{Engine, DEFAULT_POLICY},
    Denial,
};
use serde_json::json;
use std::{
    fs,
    path::PathBuf,
    process::{Command, Stdio},
};

struct Fixture(PathBuf);

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

impl Fixture {
    fn new() -> Self {
        // Windows canonicalization produces verbatim paths that Git for Windows
        // does not consistently accept as work trees.
        let temp = std::env::temp_dir();
        #[cfg(unix)]
        let temp = temp.canonicalize().unwrap();
        let path = temp.join(format!(
            "egressloom history {:016x}",
            getrandom::u64().unwrap()
        ));
        fs::create_dir(&path).unwrap();
        let fixture = Self(path);
        fs::create_dir(fixture.0.join("empty")).unwrap();
        fs::write(fixture.0.join("config"), b"").unwrap();
        fixture.git(&["init", "--quiet", "--template="]);
        fixture
    }

    fn git(&self, args: &[&str]) -> String {
        let mut git = Command::new("git");
        git.current_dir(&self.0).env_clear();
        #[cfg(windows)]
        {
            git.env("SystemRoot", std::env::var_os("SystemRoot").unwrap())
                .env("TEMP", &self.0)
                .env("TMP", &self.0);
        }
        let output = git
            .env("HOME", &self.0)
            .env("XDG_CONFIG_HOME", &self.0)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", self.0.join("config"))
            .env("GIT_ATTR_NOSYSTEM", "1")
            .env("GIT_DIR", ".git")
            .env("GIT_WORK_TREE", ".")
            .env("GIT_ALLOW_PROTOCOL", "")
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("LC_ALL", "C")
            .stdin(Stdio::null())
            .args([
                "--no-pager",
                "-c",
                "core.hooksPath=empty",
                "-c",
                "commit.gpgSign=false",
                "-c",
                "user.name=Fixture Author",
                "-c",
                "user.email=author@example.invalid",
            ])
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "fixture git {} failed: {}",
            args[0],
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap()
    }
}

fn check(text: &str, originals: &[&str], mask: &Engine, deny: &Engine) {
    for original in originals {
        assert!(text.contains(original), "expected fixture field missing");
    }
    for (mut body, pointer) in [
        (
            json!({"messages":[{"role":"tool","tool_call_id":"history","content":text}]}),
            "/messages/0/content",
        ),
        (
            json!({"input":[{"type":"function_call_output","call_id":"history","output":text}]}),
            "/input/0/output",
        ),
        (json!({"input":text}), "/input"),
    ] {
        let wire = body.to_string();
        assert_eq!(deny.process(&wire).err(), Some(Denial::Policy));
        let (document, vault) = mask.process(&wire).unwrap();
        let released = document.into_value();
        let serialized = released.to_string();
        for original in originals {
            assert!(!serialized.contains(original), "original escaped masking");
        }
        let masked = released.pointer(pointer).unwrap().as_str().unwrap();
        let mut display = vault.display();
        let mut restored = String::new();
        for chunk in masked.as_bytes().chunks(7) {
            restored.push_str(&display.push(chunk).unwrap());
        }
        restored.push_str(&display.finish().unwrap());
        assert_eq!(restored, text);
        *body.pointer_mut(pointer).unwrap() = masked.into();
        assert_eq!(released, body);
    }
}

#[test]
fn deleted_file_contents_and_commit_metadata_are_protected_on_each_route() {
    let fixture = Fixture::new();
    let contact = format!("archive-{:08x}@example.invalid", getrandom::u32().unwrap());
    let secret = format!("fixture-only-{:016x}", getrandom::u64().unwrap());
    let file = fixture.0.join("sample.txt");
    fs::write(
        &file,
        format!("Contact: {contact}\nOPENAI_API_KEY={secret}\n"),
    )
    .unwrap();
    fixture.git(&["add", "--", "sample.txt"]);
    fixture.git(&[
        "commit",
        "-qm",
        "Review message@example.invalid for B-AB 1234",
    ]);
    fixture.git(&["rm", "-q", "--", "sample.txt"]);
    fixture.git(&["commit", "-qm", "Remove sample"]);
    assert!(!file.exists());
    assert!(fixture.git(&["ls-files"]).is_empty());

    let mask = Engine::new(DEFAULT_POLICY).unwrap();
    let deny = Engine::new(r#"{"base-email":"deny"}"#).unwrap();
    let fields = [
        contact.as_str(),
        secret.as_str(),
        "Fixture Author",
        "author@example.invalid",
        "message@example.invalid",
        "B-AB 1234",
    ];
    for history in [
        fixture.git(&["log", "--format=fuller", "-p"]),
        fixture.git(&["show", "--format=fuller", "-p", "HEAD^"]),
    ] {
        check(&history, &fields, &mask, &deny);
    }
    let diff = fixture.git(&["diff", "HEAD^", "HEAD", "--", "sample.txt"]);
    assert!(diff.contains(&format!("-Contact: {contact}")));
    check(&diff, &[&contact, &secret], &mask, &deny);
    let secrets = Engine::new(r#"{"base-secret-assignment":"deny","base-email":"allow"}"#).unwrap();
    assert_eq!(
        secrets.process(&json!({"input":diff}).to_string()).err(),
        Some(Denial::Policy)
    );
}
