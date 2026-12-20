use super::*;
use clap::CommandFactory;
use std::{
    io::{BufRead, BufReader},
    net::TcpListener,
    thread,
    time::Duration,
};
const PROJECT: &str = "12345678-1234-1234-1234-123456789abc";

fn run(args: &[&str], status: u16, body: &'static str) -> (Result<()>, String, Vec<u8>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let api = Api::mock(listener.local_addr().unwrap());
    let server = thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let mut input = BufReader::new(&socket);
        let mut head = String::new();
        while !head.ends_with("\r\n\r\n") {
            assert!(input.read_line(&mut head).unwrap() > 0);
        }
        let len = head
            .lines()
            .find_map(|s| s.strip_prefix("content-length: "))
            .unwrap_or("0")
            .parse()
            .unwrap();
        let mut data = vec![0; len];
        input.read_exact(&mut data).unwrap();
        write!(
            socket,
            "HTTP/1.1 {status} Test\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        (head, data)
    });
    let cli = Cli::parse_from(
        ["rose", "-p", PROJECT]
            .into_iter()
            .chain(args.iter().copied()),
    );
    let result = execute(&api, cli);
    let (head, data) = server.join().unwrap();
    assert!(head.contains("authorization: Bearer mock-token"));
    (result, head, data)
}
#[test]
fn cli_is_consistent() {
    Cli::command().debug_assert();
}
#[test]
fn reject_ambiguous_paths() {
    for p in ["", "../bad", "/absolute", "a//b", "a/./b", "a\\b", "a\nb"] {
        assert!(parts(p).is_err());
    }
}
#[test]
fn create_project() {
    let (r, h, b) = run(
        &["project", "create", "game", "--language", "java"],
        201,
        "{}",
    );
    r.unwrap();
    assert!(h.starts_with("POST /api/projects HTTP"));
    assert_eq!(
        serde_json::from_slice::<Value>(&b).unwrap(),
        json!({"name":"game","language":"java"})
    );
}
#[test]
fn save_binary_with_etag() {
    let path = std::env::temp_dir().join(format!("rose-{}-binary", std::process::id()));
    private_file(&path)
        .unwrap()
        .write_all(&[0, 255, 1])
        .unwrap();
    let (r, h, b) = run(
        &[
            "file",
            "write",
            "dir/a #?.png",
            path.to_str().unwrap(),
            "--if-match",
            "\"abc\"",
        ],
        200,
        "{}",
    );
    fs::remove_file(path).unwrap();
    r.unwrap();
    assert!(h.starts_with(&format!(
        "PUT /api/projects/{PROJECT}/files/dir/a%20%23%3F.png "
    )));
    assert!(h.contains("if-match: \"abc\""));
    assert_eq!(b, [0, 255, 1]);
}
#[test]
fn failed_publish_is_an_error() {
    let (r, h, b) = run(
        &["deploy", "-m", "fix"],
        201,
        r#"{"status":"failed","problems":[]}"#,
    );
    assert!(r.is_err());
    assert!(h.contains("/versions HTTP"));
    assert_eq!(b, br#"{"message":"fix"}"#);
}
#[test]
fn key_is_saved_privately() {
    let path = std::env::temp_dir().join(format!("rose-{}-key", std::process::id()));
    let (r, _, _) = run(
        &["key", "create", "dev", "-o", path.to_str().unwrap()],
        201,
        r#"{"id":"dev","key":"dummy"}"#,
    );
    r.unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "dummy");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o077, 0);
    }
    assert!(private_file(&path).is_err());
    fs::remove_file(path).unwrap();
}
#[test]
fn destructive_requires_confirmation() {
    let api = Api::new("test").unwrap();
    for command in [
        vec!["project", "delete"],
        vec!["file", "delete", "a"],
        vec!["rollback", "1"],
        vec!["key", "delete", "k"],
    ] {
        let cli = Cli::parse_from(["rose", "-p", PROJECT].into_iter().chain(command));
        assert!(
            execute(&api, cli)
                .unwrap_err()
                .to_string()
                .contains("--yes")
        );
    }
}
#[test]
fn report_server_error() {
    let (r, _, _) = run(&["history"], 403, r#"{"detail":"Denied"}"#);
    assert!(r.unwrap_err().to_string().contains("Denied"));
}
#[test]
fn compare_manifests() {
    let a =
        json!([{"path":"a","sha256":"1"},{"path":"b","sha256":"1"},{"path":"same","sha256":"1"}]);
    let b =
        json!([{"path":"b","sha256":"2"},{"path":"c","sha256":"1"},{"path":"same","sha256":"1"}]);
    assert_eq!(
        diff(&a, &b).unwrap(),
        json!({"a":"deleted","b":"modified","c":"added"})
    );
}
