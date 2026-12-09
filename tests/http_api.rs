//! Embedded Studio HTTP contract tests.

use ingot::json::parse;
use ingot::studio::{StudioOptions, StudioServer};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::thread;

fn request(server: StudioServer, method: &str, path: &str, body: &str, extra: &str) -> String {
    let addr = server.addr();
    let handle = thread::spawn(move || {
        let _ = server.handle_one();
    });
    let mut stream = TcpStream::connect(addr).unwrap();
    let req = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: {}\r\n{extra}Connection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(req.as_bytes()).unwrap();
    stream.shutdown(std::net::Shutdown::Write).ok();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    handle.join().unwrap();
    response
}

fn bind() -> StudioServer {
    StudioServer::bind(StudioOptions {
        port: 0,
        open_browser: false,
    })
    .unwrap()
}

#[test]
fn static_index_and_unauthorized_api() {
    let s = bind();
    let addr = s.addr();
    let idx = request(s, "GET", "/", "", "");
    assert!(idx.starts_with("HTTP/1.1 200"));
    assert!(idx.contains("Ingot Studio"));

    // A fresh server, because handle_one accepts exactly one connection.
    let s = bind();
    let _ = addr;
    let token = s.token().to_string();
    let res = request(s, "GET", &format!("/api/parts?token={token}x"), "", "");
    assert!(res.starts_with("HTTP/1.1 401"), "{res}");
}

#[test]
fn parts_and_analyze_endpoints() {
    let s = bind();
    let token = s.token().to_string();
    let res = request(s, "GET", &format!("/api/parts?token={token}"), "", "");
    assert!(res.starts_with("HTTP/1.1 200"));
    let body = res.split("\r\n\r\n").nth(1).unwrap();
    let v = parse(body).unwrap();
    let parts = v.get("parts").unwrap().as_array().unwrap();
    assert!(parts.iter().any(|p| p.get("id").unwrap().as_str() == Some("bracket")));

    let s = bind();
    let token = s.token().to_string();
    let body = r#"{"part":"plate_hole","pull":[0,0,1],"min_wall":1,"min_draft_deg":0,"tool_radius":2}"#;
    let res = request(
        s,
        "POST",
        &format!("/api/analyze?token={token}"),
        body,
        "Content-Type: application/json\r\n",
    );
    assert!(res.starts_with("HTTP/1.1 200"), "{res}");
    let payload = res.split("\r\n\r\n").nth(1).unwrap();
    let v = parse(payload).unwrap();
    assert_eq!(v.get("part").unwrap().as_str(), Some("plate_hole"));
    let analysis = v.get("analysis").unwrap();
    assert!(analysis.get("thickness").is_some());
    assert!(analysis.get("features").is_some());
    let mesh = v.get("mesh").unwrap();
    assert!(mesh.get("face_thickness").is_some());
    assert!(mesh.get("positions").unwrap().as_array().unwrap().len() > 100);
}

#[test]
fn header_token_and_health() {
    let s = bind();
    let token = s.token().to_string();
    let res = request(
        s,
        "GET",
        "/api/health",
        "",
        &format!("X-Ingot-Token: {token}\r\n"),
    );
    assert!(res.starts_with("HTTP/1.1 200"));
    assert!(res.contains("\"ok\":true"));
}

#[test]
fn report_endpoint_returns_json() {
    let s = bind();
    let token = s.token().to_string();
    let res = request(
        s,
        "GET",
        &format!("/api/report?token={token}&part=plate_hole&min_wall=1"),
        "",
        "",
    );
    assert!(res.starts_with("HTTP/1.1 200"), "{res}");
    let payload = res.split("\r\n\r\n").nth(1).unwrap();
    let v = parse(payload).unwrap();
    assert_eq!(v.get("part").unwrap().as_str(), Some("plate_hole"));
    assert!(v.get("analysis").unwrap().get("thickness").is_some());
    assert!(v.get("mesh").unwrap().get("face_thickness").is_some());
}

#[test]
fn malformed_json_and_unknown_endpoints_are_rejected() {
    let s = bind();
    let token = s.token().to_string();
    let res = request(
        s,
        "POST",
        &format!("/api/analyze?token={token}"),
        "{not json",
        "Content-Type: application/json\r\n",
    );
    assert!(res.starts_with("HTTP/1.1 400"));

    let s = bind();
    let token = s.token().to_string();
    let res = request(s, "GET", &format!("/api/nope?token={token}"), "", "");
    assert!(res.starts_with("HTTP/1.1 404"));
}
