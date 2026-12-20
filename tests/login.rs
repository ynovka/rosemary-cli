use std::process::{Command, Stdio};

fn login(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_rosemary-cli"))
        .arg("login")
        .args(args)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

#[test]
fn headless_prints_url_without_prompting_in_pipes() {
    for flag in ["--headless", "--headles"] {
        let out = login(&[flag]);
        assert!(out.status.success());
        assert_eq!(
            String::from_utf8(out.stdout).unwrap().trim(),
            "https://rosemary.meek-dev.com/account"
        );
        assert!(String::from_utf8_lossy(&out.stderr).contains("No token saved"));
    }
}
#[test]
fn stdin_with_empty_input_fails_without_browser_prompt() {
    let out = login(&["--stdin"]);
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("Empty token"));
}
