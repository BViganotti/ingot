//! HTTP parser bounds and malformed request handling.

use ingot::studio::{StudioOptions, StudioServer};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::thread;

fn raw(req: &[u8]) -> String {
    let server = StudioServer::bind(StudioOptions {
        port: 0,
        open_browser: false,
    })
    .unwrap();
    let addr = server.addr();
    let handle = thread::spawn(move || {
        let _ = server.handle_one();
    });
    let mut stream = TcpStream::connect(addr).unwrap();
    stream.write_all(req).unwrap();
    stream.shutdown(std::net::Shutdown::Write).ok();
    let mut out = String::new();
    let _ = stream.read_to_string(&mut out);
    let _ = handle.join();
    out
}

#[test]
fn oversized_headers_are_rejected() {
    let mut req = b"GET / HTTP/1.1\r\nHost: 127.0.0.1\r\nX-Pad: ".to_vec();
    req.extend(std::iter::repeat(b'A').take(40_000));
    req.extend_from_slice(b"\r\n\r\n");
    let res = raw(&req);
    assert!(res.starts_with("HTTP/1.1 400"), "{}", &res[..res.len().min(80)]);
}

#[test]
fn oversized_body_declaration_is_rejected_before_allocation() {
    let req = b"POST /api/analyze HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: 999999999\r\n\r\n";
    let res = raw(req);
    assert!(res.starts_with("HTTP/1.1 400"));
}

#[test]
fn malformed_request_line_is_rejected() {
    for req in [
        b"BAD\r\n\r\n".as_slice(),
        b"\r\n\r\n".as_slice(),
        b"GET\r\n\r\n".as_slice(),
    ] {
        let res = raw(req);
        assert!(res.starts_with("HTTP/1.1 400"), "{res}");
    }
}

#[test]
fn invalid_content_length_is_rejected() {
    let req = b"POST /api/analyze HTTP/1.1\r\nHost: x\r\nContent-Length: nope\r\n\r\n";
    let res = raw(req);
    assert!(res.starts_with("HTTP/1.1 400"));
}

#[test]
fn unknown_static_path_is_404() {
    let req = b"GET /etc/passwd HTTP/1.1\r\nHost: x\r\n\r\n";
    let res = raw(req);
    assert!(res.starts_with("HTTP/1.1 404"));
}
