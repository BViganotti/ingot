//! Embedded loopback HTTP server for the Studio.

use crate::assets;
use crate::parts::{part_mesh, parts, PartInfo};
use crate::StudioError;
use ingot_bool::{boolean, BooleanOp, BooleanOptions};
use ingot_cam::{
    check_interference, generate as generate_toolpath, to_gcode, GcodeOptions, InterferenceOptions,
    Operation, ToolpathOptions,
};
use ingot_dfm::{analyze as analyze_dfm, DfmOptions, DfmReport};
use ingot_field::vertex_heatmap;
use ingot_json::{parse as parse_json, Value};
use ingot_math::{Bounds3, Tolerance, Vec2, Vec3};
use ingot_mesh::Mesh;
use ingot_model::FeatureTree;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

const MAX_HEADER: usize = 32 * 1024;
const MAX_BODY: usize = 16 * 1024 * 1024;

#[derive(Clone, Copy, Debug)]
pub struct StudioOptions {
    pub port: u16,
    pub open_browser: bool,
}

impl Default for StudioOptions {
    fn default() -> Self {
        Self {
            port: 0,
            open_browser: true,
        }
    }
}

/// A bound Studio server.
pub struct StudioServer {
    listener: TcpListener,
    token: Arc<String>,
    addr: SocketAddr,
}

impl StudioServer {
    pub fn bind(options: StudioOptions) -> Result<Self, StudioError> {
        let listener = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, options.port))
            .map_err(|e| StudioError::Io(e.to_string()))?;
        let addr = listener
            .local_addr()
            .map_err(|e| StudioError::Io(e.to_string()))?;
        listener
            .set_nonblocking(false)
            .map_err(|e| StudioError::Io(e.to_string()))?;
        Ok(Self {
            listener,
            token: Arc::new(random_token()),
            addr,
        })
    }

    pub fn local_url(&self) -> String {
        format!("http://127.0.0.1:{}/?token={}", self.addr.port(), self.token)
    }

    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    pub fn token(&self) -> &str {
        self.token.as_str()
    }

    /// Open the default browser. Failure is non-fatal; the URL is still valid.
    pub fn open_browser(&self) -> bool {
        let url = self.local_url();
        let (program, args): (&str, Vec<&str>) = if cfg!(target_os = "macos") {
            ("open", vec![url.as_str()])
        } else if cfg!(target_os = "windows") {
            ("cmd", vec!["/C", "start", "", url.as_str()])
        } else {
            ("xdg-open", vec![url.as_str()])
        };
        Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .is_ok()
    }

    /// Serve until the process is terminated.
    pub fn serve(self) -> Result<(), StudioError> {
        for incoming in self.listener.incoming() {
            match incoming {
                Ok(mut stream) => {
                    let token = self.token.clone();
                    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        handle_connection(&mut stream, &token)
                    }));
                    match result {
                        Ok(Ok(())) => {}
                        Ok(Err(_)) => {
                            let _ = respond_text(&mut stream, 400, "text/plain", "bad request");
                        }
                        Err(_) => {
                            let _ = respond_text(
                                &mut stream,
                                500,
                                "text/plain",
                                "internal error",
                            );
                        }
                    }
                }
                Err(_) => continue,
            }
        }
        Ok(())
    }

    /// Handle exactly one request (used by tests and embedding).
    pub fn handle_one(&self) -> Result<(), StudioError> {
        let (mut stream, _) = self
            .listener
            .accept()
            .map_err(|e| StudioError::Io(e.to_string()))?;
        handle_connection(&mut stream, &self.token)
    }
}

#[derive(Clone, Debug)]
struct Request {
    method: String,
    path: String,
    query: HashMap<String, String>,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}

fn handle_connection(stream: &mut TcpStream, token: &str) -> Result<(), StudioError> {
    stream
        .set_read_timeout(Some(Duration::from_secs(15)))
        .ok();
    stream
        .set_write_timeout(Some(Duration::from_secs(15)))
        .ok();
    let request = match read_request(stream) {
        Ok(r) => r,
        Err(e) => {
            let _ = respond_text(stream, 400, "text/plain", &e.to_string());
            return Ok(());
        }
    };

    // Static assets are local-only and contain no secrets.
    if request.method == "GET" {
        match request.path.as_str() {
            "/" | "/index.html" => {
                return respond_text(stream, 200, "text/html; charset=utf-8", assets::INDEX_HTML)
            }
            "/app.js" => {
                return respond_text(
                    stream,
                    200,
                    "application/javascript; charset=utf-8",
                    assets::APP_JS,
                )
            }
            "/style.css" => {
                return respond_text(stream, 200, "text/css; charset=utf-8", assets::STYLE_CSS)
            }
            "/favicon.ico" => return respond_text(stream, 204, "image/x-icon", ""),
            _ => {}
        }
    }

    if !request.path.starts_with("/api/") {
        return respond_text(stream, 404, "text/plain", "not found");
    }
    let supplied = request
        .query
        .get("token")
        .cloned()
        .or_else(|| request.headers.get("x-ingot-token").cloned())
        .unwrap_or_default();
    if !constant_time_eq(supplied.as_bytes(), token.as_bytes()) {
        return respond_json(
            stream,
            401,
            &json_error("unauthorized: missing or invalid token"),
        );
    }

    let result: Result<Value, StudioError> = match (request.method.as_str(), request.path.as_str()) {
        ("GET", "/api/parts") => Ok(parts_json()),
        ("GET", "/api/part") => {
            let id = request.query.get("id").map(String::as_str).unwrap_or("bracket");
            part_mesh(id).map(|m| mesh_json(&m, None))
        }
        ("POST", "/api/analyze") => parse_json_body(&request).and_then(|body| api_analyze(&body)),
        ("POST", "/api/cam") => parse_json_body(&request).and_then(|body| api_cam(&body)),
        ("POST", "/api/model") => parse_json_body(&request).and_then(|body| api_model(&body)),
        ("POST", "/api/boolean") => parse_json_body(&request).and_then(|body| api_boolean(&body)),
        ("GET", "/api/report") => api_report(&request),
        ("GET", "/api/health") => {
            let mut v = Value::object();
            v.set("ok", Value::Bool(true));
            v.set("version", Value::str(env!("CARGO_PKG_VERSION")));
            Ok(v)
        }
        _ => {
            return respond_json(stream, 404, &json_error("unknown endpoint"));
        }
    };
    match result {
        Ok(value) => respond_json(stream, 200, &value),
        Err(e) => respond_json(stream, 400, &json_error(&e.to_string())),
    }
}

fn parse_json_body(request: &Request) -> Result<Value, StudioError> {
    let text = std::str::from_utf8(&request.body)
        .map_err(|_| StudioError::InvalidRequest("body is not UTF-8".to_string()))?;
    parse_json(text).map_err(|e| StudioError::InvalidRequest(e.to_string()))
}

fn parts_json() -> Value {
    let mut out = Value::object();
    out.set("version", Value::str(env!("CARGO_PKG_VERSION")));
    let list = parts()
        .iter()
        .map(|p: &PartInfo| {
            let mut item = Value::object();
            item.set("id", Value::str(p.id));
            item.set("name", Value::str(p.name));
            item.set("description", Value::str(p.description));
            item
        })
        .collect();
    out.set("parts", Value::Array(list));
    out
}

fn mesh_json(mesh: &Mesh, report: Option<&DfmReport>) -> Value {
    let mut out = Value::object();
    let positions: Vec<Value> = mesh
        .positions()
        .iter()
        .flat_map(|p| [Value::num(p.x), Value::num(p.y), Value::num(p.z)])
        .collect();
    let indices: Vec<Value> = mesh
        .triangles()
        .iter()
        .flat_map(|t| {
            [
                Value::num(t[0] as f64),
                Value::num(t[1] as f64),
                Value::num(t[2] as f64),
            ]
        })
        .collect();
    let normals: Vec<Value> = mesh
        .vertex_normals()
        .iter()
        .flat_map(|n| [Value::num(n.x), Value::num(n.y), Value::num(n.z)])
        .collect();
    out.set("positions", Value::Array(positions));
    out.set("indices", Value::Array(indices));
    out.set("normals", Value::Array(normals));
    out.set("triangle_count", Value::num(mesh.triangle_count() as f64));
    out.set("vertex_count", Value::num(mesh.vertex_count() as f64));
    out.set("bounds", bounds_json(mesh.bounds()));
    if let Some(report) = report {
        let heat = vertex_heatmap(mesh, &report.thickness);
        out.set(
            "vertex_thickness",
            Value::Array(
                heat.iter()
                    .map(|v| {
                        if v.is_finite() {
                            Value::num(*v)
                        } else {
                            Value::Null
                        }
                    })
                    .collect(),
            ),
        );
        out.set(
            "face_thickness",
            Value::Array(
                report
                    .thickness
                    .face_thickness
                    .iter()
                    .map(|v| {
                        if v.is_finite() {
                            Value::num(*v)
                        } else {
                            Value::Null
                        }
                    })
                    .collect(),
            ),
        );
    }
    out
}

fn bounds_json(b: Bounds3) -> Value {
    Value::Array(vec![
        Value::num(b.min.x),
        Value::num(b.min.y),
        Value::num(b.min.z),
        Value::num(b.max.x),
        Value::num(b.max.y),
        Value::num(b.max.z),
    ])
}

fn api_report(request: &Request) -> Result<Value, StudioError> {
    let part_id = request.query.get("part").map(String::as_str).unwrap_or("bracket");
    let min_wall = query_number(&request.query, "min_wall", 1.0)?;
    let min_draft = query_number(&request.query, "min_draft", 1.0)?;
    let tool = query_number(&request.query, "tool", 2.0)?;
    let max_samples = query_number(&request.query, "max_samples", 20_000.0)? as usize;
    let mesh = part_mesh(part_id)?;
    let report = analyze_dfm(
        &mesh,
        DfmOptions {
            min_wall_thickness: min_wall,
            min_draft_deg: min_draft,
            tool_radius: tool,
            max_samples: max_samples.clamp(1, 2_000_000),
            ..DfmOptions::default()
        },
    )?;
    let mut out = Value::object();
    out.set("part", Value::str(part_id));
    out.set("analysis", report.to_json());
    out.set("mesh", mesh_json(&mesh, Some(&report)));
    Ok(out)
}

fn query_number(
    query: &HashMap<String, String>,
    key: &str,
    default: f64,
) -> Result<f64, StudioError> {
    match query.get(key) {
        None => Ok(default),
        Some(text) => {
            let value = text
                .parse::<f64>()
                .map_err(|_| StudioError::InvalidRequest(format!("{key} must be a number")))?;
            if value.is_finite() {
                Ok(value)
            } else {
                Err(StudioError::InvalidRequest(format!("{key} is not finite")))
            }
        }
    }
}

fn api_analyze(body: &Value) -> Result<Value, StudioError> {
    let part_id = body
        .get("part")
        .and_then(Value::as_str)
        .unwrap_or("bracket");
    let pull = get_vec3(body, "pull").unwrap_or(Vec3::Z);
    let options = DfmOptions {
        pull,
        min_draft_deg: get_number(body, "min_draft_deg", 1.0)?,
        min_wall_thickness: get_number(body, "min_wall", 1.0)?,
        min_feature_size: get_number(body, "min_feature", 0.5)?,
        tool_radius: get_number(body, "tool_radius", 2.0)?,
        max_samples: get_number(body, "max_samples", 20_000.0)? as usize,
        tolerance: Tolerance::default(),
    };
    if options.max_samples == 0 || options.max_samples > 2_000_000 {
        return Err(StudioError::InvalidRequest(
            "max_samples must be in 1..=2,000,000".to_string(),
        ));
    }
    let mesh = part_mesh(part_id)?;
    let report = analyze_dfm(&mesh, options)?;
    let mut out = Value::object();
    out.set("part", Value::str(part_id));
    out.set("mesh", mesh_json(&mesh, Some(&report)));
    out.set("analysis", report.to_json());
    out.set("method", Value::str(report.thickness.method));
    Ok(out)
}

fn api_cam(body: &Value) -> Result<Value, StudioError> {
    let part_id = body
        .get("part")
        .and_then(Value::as_str)
        .unwrap_or("pocket_plate");
    let operation = match body
        .get("operation")
        .and_then(Value::as_str)
        .unwrap_or("pocket")
    {
        "contour" => Operation::Contour,
        "pocket" => Operation::Pocket,
        other => {
            return Err(StudioError::InvalidRequest(format!(
                "unknown operation {other}"
            )))
        }
    };
    let tool_radius = get_number(body, "tool_radius", 1.5)?;
    let stepdown = get_number(body, "stepdown", 1.0)?;
    let stepover = get_number(body, "stepover", 1.0)?;
    let safe_z = body.get("safe_z").and_then(Value::as_f64);
    let mesh = part_mesh(part_id)?;
    let path = generate_toolpath(
        &mesh,
        ToolpathOptions {
            operation,
            tool_radius,
            stepdown,
            stepover,
            safe_z,
            ..ToolpathOptions::default()
        },
    )?;
    let interference = check_interference(
        &path,
        &mesh,
        InterferenceOptions {
            tool_radius,
            tolerance: 1.0e-4,
            sample_spacing: 0.5,
        },
    )?;
    let gcode = to_gcode(
        &path,
        GcodeOptions {
            feed: get_number(body, "feed", 600.0)?,
            plunge_feed: get_number(body, "plunge_feed", 150.0)?,
            spindle: get_number(body, "spindle", 10_000.0)?,
            ..GcodeOptions::default()
        },
    );
    let segments: Vec<Value> = path
        .segments
        .iter()
        .map(|s| {
            let mut item = Value::object();
            item.set(
                "kind",
                Value::str(match s.kind {
                    ingot_cam::MoveKind::Rapid => "rapid",
                    ingot_cam::MoveKind::Plunge => "plunge",
                    ingot_cam::MoveKind::Cut => "cut",
                }),
            );
            item.set(
                "points",
                Value::Array(
                    s.points
                        .iter()
                        .flat_map(|p| [Value::num(p.x), Value::num(p.y), Value::num(p.z)])
                        .collect(),
                ),
            );
            item
        })
        .collect();
    let mut out = Value::object();
    out.set("part", Value::str(part_id));
    out.set("operation", Value::str(operation.as_str()));
    out.set("segments", Value::Array(segments));
    out.set("levels", Value::Array(path.levels.iter().map(|z| Value::num(*z)).collect()));
    out.set("cutting_length", Value::num(path.cutting_length));
    out.set("rapid_length", Value::num(path.rapid_length));
    out.set("warnings", Value::Array(path.warnings.iter().map(|w| Value::str(w.clone())).collect()));
    out.set("gcode", Value::str(gcode));
    let mut interference_json = Value::object();
    interference_json.set("pass", Value::Bool(interference.pass));
    interference_json.set("gouges", Value::num(interference.gouges.len() as f64));
    interference_json.set("min_clearance", Value::num(interference.min_clearance));
    interference_json.set("checked_points", Value::num(interference.checked_points as f64));
    out.set("interference", interference_json);
    Ok(out)
}

fn api_model(body: &Value) -> Result<Value, StudioError> {
    let width = get_number(body, "width", 40.0)?;
    let depth = get_number(body, "depth", 30.0)?;
    let thickness = get_number(body, "thickness", 6.0)?;
    let hole_radius = get_number(body, "hole_radius", 4.0)?;
    let tree = FeatureTree::plate_with_hole(Vec2::new(width, depth), thickness, hole_radius)?;
    let rebuilt = tree.rebuild()?;
    let options = DfmOptions {
        pull: get_vec3(body, "pull").unwrap_or(Vec3::Z),
        min_wall_thickness: get_number(body, "min_wall", 1.0)?,
        min_draft_deg: get_number(body, "min_draft_deg", 1.0)?,
        min_feature_size: get_number(body, "min_feature", 0.5)?,
        tool_radius: get_number(body, "tool_radius", 2.0)?,
        max_samples: 20_000,
        tolerance: Tolerance::default(),
    };
    let report = analyze_dfm(&rebuilt.mesh, options)?;
    let mut out = Value::object();
    out.set("part", Value::str("parametric_plate"));
    out.set("mesh", mesh_json(&rebuilt.mesh, Some(&report)));
    out.set("analysis", report.to_json());
    out.set(
        "steps",
        Value::Array(
            rebuilt
                .steps
                .iter()
                .map(|s| {
                    let mut item = Value::object();
                    item.set("name", Value::str(s.name.clone()));
                    item.set("op", Value::str(s.op.as_str()));
                    item.set("triangles", Value::num(s.triangles as f64));
                    item.set("volume", Value::num(s.volume));
                    item
                })
                .collect(),
        ),
    );
    out.set(
        "warnings",
        Value::Array(rebuilt.warnings.iter().map(|w| Value::str(w.clone())).collect()),
    );
    Ok(out)
}

fn api_boolean(body: &Value) -> Result<Value, StudioError> {
    let a_id = body.get("a").and_then(Value::as_str).unwrap_or("bracket");
    let b_id = body.get("b").and_then(Value::as_str).unwrap_or("plate_hole");
    let op = match body
        .get("operation")
        .and_then(Value::as_str)
        .unwrap_or("subtract")
    {
        "union" => BooleanOp::Union,
        "subtract" => BooleanOp::Subtract,
        "intersect" => BooleanOp::Intersect,
        _ => {
            return Err(StudioError::InvalidRequest(
                "operation must be union, subtract, or intersect".to_string(),
            ))
        }
    };
    let a = part_mesh(a_id)?;
    let b = part_mesh(b_id)?;
    let result = boolean(&a, &b, op, BooleanOptions::default())?;
    let mut out = Value::object();
    out.set("operation", Value::str(op.to_string()));
    out.set("volume", Value::num(result.volume));
    out.set("mesh", mesh_json(&result.mesh, None));
    Ok(out)
}

fn get_number(body: &Value, key: &str, default: f64) -> Result<f64, StudioError> {
    match body.get(key) {
        None => Ok(default),
        Some(Value::Number(n)) => {
            if n.is_finite() {
                Ok(*n)
            } else {
                Err(StudioError::InvalidRequest(format!("{key} is not finite")))
            }
        }
        Some(_) => Err(StudioError::InvalidRequest(format!(
            "{key} must be a number"
        ))),
    }
}

fn get_vec3(body: &Value, key: &str) -> Option<Vec3> {
    let arr = body.get(key)?.as_array()?;
    if arr.len() != 3 {
        return None;
    }
    let x = arr[0].as_f64()?;
    let y = arr[1].as_f64()?;
    let z = arr[2].as_f64()?;
    let v = Vec3::new(x, y, z);
    if v.is_finite() {
        Some(v)
    } else {
        None
    }
}

fn json_error(message: &str) -> Value {
    let mut v = Value::object();
    v.set("error", Value::str(message));
    v
}

fn read_request(stream: &mut TcpStream) -> Result<Request, StudioError> {
    let mut buf = Vec::with_capacity(4096);
    let mut tmp = [0u8; 4096];
    let header_end = loop {
        if let Some(pos) = find_subslice(&buf, b"\r\n\r\n") {
            break pos + 4;
        }
        if buf.len() > MAX_HEADER {
            return Err(StudioError::InvalidRequest("header too large".to_string()));
        }
        let n = stream
            .read(&mut tmp)
            .map_err(|e| StudioError::Io(e.to_string()))?;
        if n == 0 {
            return Err(StudioError::InvalidRequest(
                "connection closed before headers".to_string(),
            ));
        }
        buf.extend_from_slice(&tmp[..n]);
    };
    if header_end > MAX_HEADER {
        return Err(StudioError::InvalidRequest("header too large".to_string()));
    }
    let head = std::str::from_utf8(&buf[..header_end])
        .map_err(|_| StudioError::InvalidRequest("headers are not UTF-8".to_string()))?;
    let mut lines = head.split("\r\n");
    let request_line = lines
        .next()
        .ok_or_else(|| StudioError::InvalidRequest("missing request line".to_string()))?;
    let mut parts = request_line.split_whitespace();
    let method = parts
        .next()
        .ok_or_else(|| StudioError::InvalidRequest("missing method".to_string()))?
        .to_string();
    let target = parts
        .next()
        .ok_or_else(|| StudioError::InvalidRequest("missing target".to_string()))?;
    let mut headers = HashMap::new();
    for line in lines {
        if line.is_empty() {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }
    let (path, query) = split_target(target);
    let content_length: usize = headers
        .get("content-length")
        .map(|v| {
            v.parse::<usize>()
                .map_err(|_| StudioError::InvalidRequest("invalid content length".to_string()))
        })
        .transpose()?
        .unwrap_or(0);
    if content_length > MAX_BODY {
        return Err(StudioError::InvalidRequest("body too large".to_string()));
    }
    let mut body = buf[header_end..].to_vec();
    while body.len() < content_length {
        let n = stream
            .read(&mut tmp)
            .map_err(|e| StudioError::Io(e.to_string()))?;
        if n == 0 {
            break;
        }
        body.extend_from_slice(&tmp[..n]);
    }
    body.truncate(content_length);
    Ok(Request {
        method,
        path,
        query,
        headers,
        body,
    })
}

fn split_target(target: &str) -> (String, HashMap<String, String>) {
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let mut map = HashMap::new();
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            map.insert(url_decode(k), url_decode(v));
        } else if !pair.is_empty() {
            map.insert(url_decode(pair), String::new());
        }
    }
    (url_decode(path), map)
}

fn url_decode(s: &str) -> String {
    let mut out = Vec::new();
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hi = hexval(bytes[i + 1]);
            let lo = hexval(bytes[i + 2]);
            if let (Some(hi), Some(lo)) = (hi, lo) {
                out.push(hi * 16 + lo);
                i += 3;
                continue;
            }
        }
        if bytes[i] == b'+' {
            out.push(b' ');
        } else {
            out.push(bytes[i]);
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hexval(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn respond_text(
    stream: &mut TcpStream,
    status: u16,
    content_type: &str,
    body: &str,
) -> Result<(), StudioError> {
    respond(stream, status, content_type, body.as_bytes())
}

fn respond_json(stream: &mut TcpStream, status: u16, value: &Value) -> Result<(), StudioError> {
    respond(
        stream,
        status,
        "application/json; charset=utf-8",
        value.to_string().as_bytes(),
    )
}

fn respond(
    stream: &mut TcpStream,
    status: u16,
    content_type: &str,
    body: &[u8],
) -> Result<(), StudioError> {
    let reason = match status {
        200 => "OK",
        204 => "No Content",
        400 => "Bad Request",
        401 => "Unauthorized",
        404 => "Not Found",
        500 => "Internal Server Error",
        _ => "Error",
    };
    let head = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\nX-Content-Type-Options: nosniff\r\n\r\n",
        body.len()
    );
    stream
        .write_all(head.as_bytes())
        .and_then(|_| stream.write_all(body))
        .and_then(|_| stream.flush())
        .map_err(|e| StudioError::Io(e.to_string()))
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn random_token() -> String {
    let mut bytes = [0u8; 24];
    let ok = std::fs::File::open(Path::new("/dev/urandom"))
        .and_then(|mut f| f.read_exact(&mut bytes))
        .is_ok();
    if !ok {
        let mut state = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9e37_79b9_7f4a_7c15)
            ^ (std::process::id() as u64) << 32;
        for b in &mut bytes {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            *b = state as u8;
        }
    }
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constant_time_comparison() {
        assert!(constant_time_eq(b"abc", b"abc"));
        assert!(!constant_time_eq(b"abc", b"abd"));
        assert!(!constant_time_eq(b"abc", b"ab"));
    }

    #[test]
    fn url_decoding() {
        assert_eq!(url_decode("a%20b+c"), "a b c");
        let (path, query) = split_target("/x?a=1&b=two");
        assert_eq!(path, "/x");
        assert_eq!(query.get("a"), Some(&"1".to_string()));
        assert_eq!(query.get("b"), Some(&"two".to_string()));
    }

    #[test]
    fn mesh_json_has_expected_arrays() {
        let m = part_mesh("plate_hole").unwrap();
        let v = mesh_json(&m, None);
        assert!(v.get("positions").unwrap().as_array().unwrap().len() >= 9);
        assert!(v.get("indices").unwrap().as_array().unwrap().len() >= 3);
    }
}
