mod common;

use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use app::serve::{self, Options, RpcError, Server};
use common::TempDir;
use serde_json::{json, Value};

fn root(name: &str) -> TempDir {
    let dir = TempDir::new(name);
    std::fs::write(
        dir.path().join("index.html"),
        "<!doctype html><title>tracker</title>",
    )
    .expect("write page");
    std::fs::write(dir.path().join("app.js"), "console.log(1);").expect("write script");
    std::fs::write(dir.path().join("style.css"), "body{}").expect("write style");
    dir
}

fn options(dir: &TempDir) -> Options {
    let rpc = Arc::new(|method: &str, args: &[Value]| match method {
        "double" => Ok(json!(args.first().and_then(Value::as_i64).unwrap_or(0) * 2)),
        "nothing" => Ok(Value::Null),
        "boom" => Err(RpcError::Failed),
        _ => Err(RpcError::Unknown),
    });
    let mut options = Options::new(dir.path(), rpc);
    options.port = 0;
    options
}

fn start(dir: &TempDir) -> Server {
    serve::start(options(dir)).expect("start server")
}

fn exchange(port: u16, request: &str, until: Option<&str>) -> String {
    let mut socket = TcpStream::connect(("127.0.0.1", port)).expect("connect");
    socket
        .set_read_timeout(Some(Duration::from_secs(5)))
        .expect("timeout");
    socket.write_all(request.as_bytes()).expect("write");
    let mut out = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        match socket.read(&mut chunk) {
            Ok(0) => break,
            Ok(read) => {
                out.extend_from_slice(&chunk[..read]);
                let text = String::from_utf8_lossy(&out);
                if until.is_some_and(|marker| text.contains(marker)) {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    String::from_utf8_lossy(&out).to_string()
}

fn get(port: u16, path: &str) -> String {
    exchange(
        port,
        &format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"),
        None,
    )
}

fn post(port: u16, path: &str) -> String {
    exchange(
        port,
        &format!("POST {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
        None,
    )
}

fn rpc(port: u16, content_type: &str, payload: &str, origin: Option<&str>) -> String {
    let mut request = format!(
        "POST /api/rpc HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n",
        payload.len()
    );
    if let Some(origin) = origin {
        request.push_str(&format!("Origin: {origin}\r\n"));
    }
    request.push_str("\r\n");
    request.push_str(payload);
    exchange(port, &request, None)
}

fn status(response: &str) -> u16 {
    response
        .split_whitespace()
        .nth(1)
        .and_then(|value| value.parse().ok())
        .expect("status line")
}

fn header(response: &str, name: &str) -> Option<String> {
    response
        .split("\r\n\r\n")
        .next()?
        .split("\r\n")
        .skip(1)
        .find_map(|line| {
            let (key, value) = line.split_once(':')?;
            key.eq_ignore_ascii_case(name)
                .then(|| value.trim().to_string())
        })
}

fn body(response: &str) -> &str {
    response
        .split_once("\r\n\r\n")
        .map(|(_, body)| body)
        .unwrap_or_default()
}

fn read_until(socket: &mut TcpStream, seen: &mut String, marker: &str) {
    let mut chunk = [0u8; 4096];
    while !seen.contains(marker) {
        let read = socket.read(&mut chunk).expect("read");
        assert!(read > 0, "stream closed before {marker}: {seen}");
        seen.push_str(&String::from_utf8_lossy(&chunk[..read]));
    }
}

fn capture_log(options: &mut Options) -> Arc<Mutex<Vec<String>>> {
    let lines = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&lines);
    options.on_request = Some(Arc::new(move |line: &str| {
        sink.lock().expect("log").push(line.to_string())
    }));
    lines
}

#[test]
fn a_page_is_served_with_its_type_and_cache_headers() {
    let dir = root("serve-page");
    let mut server = start(&dir);
    let port = server.port();

    let page = get(port, "/");
    assert_eq!(status(&page), 200);
    assert_eq!(
        header(&page, "content-type").as_deref(),
        Some("text/html; charset=utf-8")
    );
    assert_eq!(header(&page, "cache-control").as_deref(), Some("no-cache"));
    assert_eq!(
        header(&page, "x-content-type-options").as_deref(),
        Some("nosniff")
    );
    assert!(body(&page).contains("<title>tracker</title>"));

    let script = get(port, "/app.js");
    assert_eq!(status(&script), 200);
    assert_eq!(
        header(&script, "content-type").as_deref(),
        Some("text/javascript; charset=utf-8")
    );
    assert_eq!(
        header(&script, "cache-control").as_deref(),
        Some("max-age=3600")
    );
    assert_eq!(body(&script), "console.log(1);");

    let head = exchange(
        port,
        &format!("HEAD /style.css HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"),
        None,
    );
    assert_eq!(status(&head), 200);
    assert_eq!(
        header(&head, "content-type").as_deref(),
        Some("text/css; charset=utf-8")
    );
    assert!(body(&head).is_empty());

    server.close();
}

#[test]
fn what_the_page_may_not_ask_for_is_refused() {
    let dir = root("serve-refused");
    let mut options = options(&dir);
    let lines = capture_log(&mut options);
    let mut server = serve::start(options).expect("start");
    let port = server.port();

    let missing = get(port, "/nope.html");
    assert_eq!(status(&missing), 404);
    assert_eq!(body(&missing), "Not found");

    let folder = get(port, "/nothing/");
    assert_eq!(status(&folder), 404);

    let escape = get(port, "/%2e%2e/secret");
    assert_eq!(status(&escape), 403);
    assert_eq!(body(&escape), "Forbidden");

    let malformed = get(port, "/%zz");
    assert_eq!(status(&malformed), 400);

    assert_eq!(status(&post(port, "/index.html")), 405);
    assert_eq!(status(&get(port, "/api/rpc")), 405);
    assert_eq!(status(&post(port, "/api/events")), 405);

    let foreign = exchange(
        port,
        "GET / HTTP/1.1\r\nHost: tracker.example.com\r\nConnection: close\r\n\r\n",
        None,
    );
    assert_eq!(status(&foreign), 421);
    assert_eq!(body(&foreign), "Misdirected request");

    let logged = lines.lock().expect("log").clone();
    assert!(
        logged
            .iter()
            .any(|line| line == "GET ? 421 (host tracker.example.com)"),
        "{logged:?}"
    );
    assert!(
        logged.iter().any(|line| line == "GET /nope.html 404"),
        "{logged:?}"
    );

    server.close();
}

#[test]
fn rpc_answers_the_renderer_contract() {
    let dir = root("serve-rpc");
    let mut server = start(&dir);
    let port = server.port();
    let origin = format!("http://127.0.0.1:{port}");

    let call = rpc(
        port,
        "application/json",
        r#"{"method":"double","args":[21]}"#,
        None,
    );
    assert_eq!(status(&call), 200);
    assert_eq!(
        header(&call, "content-type").as_deref(),
        Some("application/json")
    );
    assert_eq!(header(&call, "cache-control").as_deref(), Some("no-store"));
    assert_eq!(body(&call), r#"{"result":42}"#);

    let nothing = rpc(
        port,
        "application/json; charset=utf-8",
        r#"{"method":"nothing"}"#,
        Some(&origin),
    );
    assert_eq!(body(&nothing), r#"{"result":null}"#);

    let typed = rpc(
        port,
        "text/plain",
        r#"{"method":"double","args":[1]}"#,
        None,
    );
    assert_eq!(status(&typed), 415);
    assert_eq!(body(&typed), "JSON only");

    let foreign = rpc(
        port,
        "application/json",
        r#"{"method":"nothing"}"#,
        Some("http://evil.example"),
    );
    assert_eq!(status(&foreign), 403);

    let broken = rpc(port, "application/json", "{", None);
    assert_eq!(status(&broken), 400);

    let unknown = rpc(port, "application/json", r#"{"method":"nope"}"#, None);
    assert_eq!(status(&unknown), 404);
    assert_eq!(body(&unknown), "Unknown method");

    let failed = rpc(port, "application/json", r#"{"method":"boom"}"#, None);
    assert_eq!(status(&failed), 500);
    assert_eq!(body(&failed), "Failed");

    server.close();
}

#[test]
fn events_start_with_a_retry_frame_and_carry_broadcasts() {
    let dir = root("serve-events");
    let server = Arc::new(start(&dir));
    let port = server.port();

    let mut socket = TcpStream::connect(("127.0.0.1", port)).expect("connect");
    socket
        .set_read_timeout(Some(Duration::from_secs(5)))
        .expect("timeout");
    socket
        .write_all(
            format!("GET /api/events HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAccept: text/event-stream\r\n\r\n")
                .as_bytes(),
        )
        .expect("write");

    let mut seen = String::new();
    read_until(&mut socket, &mut seen, "retry: 2000\n\n");
    assert_eq!(
        header(&seen, "content-type").as_deref(),
        Some("text/event-stream")
    );
    assert_eq!(header(&seen, "cache-control").as_deref(), Some("no-store"));
    assert_eq!(header(&seen, "connection").as_deref(), Some("keep-alive"));
    assert_eq!(server.clients(), 1);

    server.broadcast("state", &json!({ "done": 3 }));
    read_until(&mut socket, &mut seen, "data: {\"done\":3}\n\n");
    assert!(seen.contains("event: state\n"), "{seen}");
}

#[test]
fn a_base_path_hides_everything_else() {
    let dir = root("serve-base");
    let mut options = options(&dir);
    options.base_path = Some("/abc12345/".to_string());
    let mut server = serve::start(options).expect("start");
    let port = server.port();

    let page = get(port, "/abc12345/");
    assert_eq!(status(&page), 200);
    assert!(body(&page).contains("<title>tracker</title>"));
    assert_eq!(status(&get(port, "/")), 404);
    assert_eq!(status(&get(port, "/other/index.html")), 404);

    server.close();
}
