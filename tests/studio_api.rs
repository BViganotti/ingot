//! Studio model, CAM, and boolean API endpoints.

use ingot::json::parse;
use ingot::studio::{StudioOptions, StudioServer};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::thread;

fn token(server_url: &str) -> String {
    // The token is the last component of the tokenized URL.
    server_url.split("token=").nth(1).unwrap().to_string()
}

fn call_with_token(method: &str, path: &str, body: &str) -> (String, String) {
    let server = StudioServer::bind(StudioOptions {
        port: 0,
        open_browser: false,
    })
    .unwrap();
    let tok = server.token().to_string();
    let addr = server.addr();
    let handle = thread::spawn(move || {
        let _ = server.handle_one();
    });
    let mut stream = TcpStream::connect(addr).unwrap();
    let path = format!("{path}?token={tok}");
    let req = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(req.as_bytes()).unwrap();
    stream.shutdown(std::net::Shutdown::Write).ok();
    let mut out = String::new();
    stream.read_to_string(&mut out).unwrap();
    handle.join().unwrap();
    (tok, out)
}

#[test]
fn model_endpoint_rebuilds_and_reports() {
    let body = r#"{"width":40,"depth":30,"thickness":6,"hole_radius":4}"#;
    let (_tok, res) = call_with_token("POST", "/api/model", body);
    assert!(res.starts_with("HTTP/1.1 200"), "{res}");
    let payload = res.split("\r\n\r\n").nth(1).unwrap();
    let v = parse(payload).unwrap();
    assert_eq!(v.get("part").unwrap().as_str(), Some("parametric_plate"));
    assert!(v.get("steps").unwrap().as_array().unwrap().len() >= 2);
    assert!(v.get("analysis").unwrap().get("thickness").is_some());
    assert!(v.get("mesh").unwrap().get("face_thickness").is_some());
}

#[test]
fn cam_endpoint_returns_segments_and_gcode() {
    let body = r#"{"part":"pocket_plate","operation":"pocket","tool_radius":1.5,"stepdown":1,"stepover":1}"#;
    let (_tok, res) = call_with_token("POST", "/api/cam", body);
    assert!(res.starts_with("HTTP/1.1 200"), "{res}");
    let payload = res.split("\r\n\r\n").nth(1).unwrap();
    let v = parse(payload).unwrap();
    assert!(!v.get("segments").unwrap().as_array().unwrap().is_empty());
    assert!(v.get("gcode").unwrap().as_str().unwrap().contains("G21"));
    assert!(v.get("interference").unwrap().get("pass").is_some());
}

#[test]
fn boolean_endpoint_returns_a_valid_mesh() {
    let body = r#"{"a":"plate_hole","b":"plate_hole","operation":"union"}"#;
    let (_tok, res) = call_with_token("POST", "/api/boolean", body);
    assert!(res.starts_with("HTTP/1.1 200"), "{res}");
    let payload = res.split("\r\n\r\n").nth(1).unwrap();
    let v = parse(payload).unwrap();
    assert!(v.get("volume").unwrap().as_f64().unwrap() > 0.0);
    assert!(v.get("mesh").unwrap().get("positions").is_some());
}

#[test]
fn invalid_operation_is_a_400() {
    let body = r#"{"part":"pocket_plate","operation":"laser"}"#;
    let (_tok, res) = call_with_token("POST", "/api/cam", body);
    assert!(res.starts_with("HTTP/1.1 400"), "{res}");
    let payload = res.split("\r\n\r\n").nth(1).unwrap();
    let v = parse(payload).unwrap();
    assert!(v.get("error").unwrap().as_str().unwrap().contains("unknown operation"));
}

#[test]
fn token_is_exposed_for_the_launcher() {
    let s = StudioServer::bind(StudioOptions {
        port: 0,
        open_browser: false,
    })
    .unwrap();
    let url = s.local_url();
    assert_eq!(token(&url), s.token());
    assert!(url.starts_with("http://127.0.0.1:"));
}
