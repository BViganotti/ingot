/* Ingot Studio — original raw WebGL viewer and DFM client. */
(() => {
  'use strict';

  const $ = (id) => document.getElementById(id);
  const token = new URLSearchParams(location.search).get('token') || '';
  const state = {
    partId: 'bracket',
    mesh: null,
    analysis: null,
    pull: [0, 0, 1],
    highlightFaces: new Set(),
    highlightLabel: '',
    gcode: '',
    cam: null,
    heatmap: true,
    clip: false,
    clipT: 1,
  };
  const cam = { yaw: 0.7, pitch: 0.38, dist: 100, target: [0, 0, 0], pan: [0, 0, 0] };
  const glState = {
    gl: null,
    meshProgram: null,
    lineProgram: null,
    mesh: { pos: null, nrm: null, col: null, hl: null, count: 0 },
    lines: { buf: null, verts: 0 },
    path: { buf: null, verts: 0 },
    mvp: new Float32Array(16),
    uMvp: null,
    uClip: null,
    uClipZ: null,
    lineMvp: null,
    dpr: 1,
  };

  const statusEl = $('status');
  const glCanvas = $('gl');

  function setStatus(text, kind) {
    statusEl.textContent = text;
    statusEl.style.color = kind === 'error' ? '#ff8f8f' : kind === 'ok' ? '#7ddf9a' : '';
  }

  async function api(path, options = {}) {
    if (!token) throw new Error('Missing auth token. Open the tokenized URL printed by the launcher.');
    const url = new URL(path, location.origin);
    url.searchParams.set('token', token);
    const opts = Object.assign({ cache: 'no-store' }, options);
    if (opts.body && !opts.headers) opts.headers = { 'Content-Type': 'application/json' };
    const res = await fetch(url.toString(), opts);
    let data = null;
    try { data = await res.json(); } catch (_) { /* no body */ }
    if (!res.ok) {
      const msg = data && data.error ? data.error : `HTTP ${res.status}`;
      throw new Error(msg);
    }
    return data;
  }

  // ---------- WebGL ----------

  function compile(gl, type, source) {
    const sh = gl.createShader(type);
    gl.shaderSource(sh, source);
    gl.compileShader(sh);
    if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) {
      throw new Error(gl.getShaderInfoLog(sh) || 'shader compile failed');
    }
    return sh;
  }

  function program(gl, vsSource, fsSource) {
    const p = gl.createProgram();
    gl.attachShader(p, compile(gl, gl.VERTEX_SHADER, vsSource));
    gl.attachShader(p, compile(gl, gl.FRAGMENT_SHADER, fsSource));
    gl.linkProgram(p);
    if (!gl.getProgramParameter(p, gl.LINK_STATUS)) {
      throw new Error(gl.getProgramInfoLog(p) || 'program link failed');
    }
    return p;
  }

  const MESH_VS = `
    attribute vec3 aPosition;
    attribute vec3 aNormal;
    attribute vec3 aColor;
    attribute float aHighlight;
    uniform mat4 uMvp;
    varying vec3 vNormal;
    varying vec3 vColor;
    varying vec3 vPos;
    varying float vHighlight;
    void main() {
      vNormal = aNormal;
      vColor = aColor;
      vPos = aPosition;
      vHighlight = aHighlight;
      gl_Position = uMvp * vec4(aPosition, 1.0);
    }
  `;
  const MESH_FS = `
    precision mediump float;
    uniform bool uClip;
    uniform float uClipZ;
    varying vec3 vNormal;
    varying vec3 vColor;
    varying vec3 vPos;
    varying float vHighlight;
    void main() {
      if (uClip && vPos.z > uClipZ) discard;
      vec3 n = normalize(vNormal);
      if (!gl_FrontFacing) n = -n;
      vec3 lightDir = normalize(vec3(0.38, 0.72, 0.58));
      float d = max(dot(n, lightDir), 0.0);
      float rim = pow(1.0 - max(abs(n.z), 0.0), 2.0) * 0.10;
      vec3 base = mix(vColor, vec3(1.0, 0.25, 0.78), vHighlight);
      vec3 c = base * (0.36 + 0.64 * d) + rim;
      gl_FragColor = vec4(c, 1.0);
    }
  `;
  const LINE_VS = `
    attribute vec3 aPosition;
    attribute vec3 aColor;
    uniform mat4 uMvp;
    varying vec3 vColor;
    void main() {
      vColor = aColor;
      gl_Position = uMvp * vec4(aPosition, 1.0);
    }
  `;
  const LINE_FS = `
    precision mediump float;
    varying vec3 vColor;
    void main() { gl_FragColor = vec4(vColor, 1.0); }
  `;

  function initGL() {
    const gl = glCanvas.getContext('webgl', { antialias: true, alpha: false });
    if (!gl) {
      $('glError').classList.remove('hidden');
      return;
    }
    glState.gl = gl;
    gl.enable(gl.DEPTH_TEST);
    gl.disable(gl.CULL_FACE);
    gl.clearColor(0.043, 0.055, 0.070, 1.0);
    glState.meshProgram = program(gl, MESH_VS, MESH_FS);
    glState.lineProgram = program(gl, LINE_VS, LINE_FS);
    glState.uMvp = gl.getUniformLocation(glState.meshProgram, 'uMvp');
    glState.uClip = gl.getUniformLocation(glState.meshProgram, 'uClip');
    glState.uClipZ = gl.getUniformLocation(glState.meshProgram, 'uClipZ');
    glState.lineMvp = gl.getUniformLocation(glState.lineProgram, 'uMvp');
    const m = glState.mesh;
    m.pos = gl.createBuffer();
    m.nrm = gl.createBuffer();
    m.col = gl.createBuffer();
    m.hl = gl.createBuffer();
    glState.lines.buf = gl.createBuffer();
    glState.path.buf = gl.createBuffer();

    glCanvas.addEventListener('pointerdown', onPointerDown);
    glCanvas.addEventListener('pointermove', onPointerMove);
    glCanvas.addEventListener('pointerup', onPointerUp);
    glCanvas.addEventListener('pointercancel', onPointerUp);
    glCanvas.addEventListener('wheel', onWheel, { passive: false });
    window.addEventListener('resize', resize);
    resize();
    requestAnimationFrame(draw);
  }

  function resize() {
    const gl = glState.gl;
    if (!gl) return;
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    glState.dpr = dpr;
    const w = Math.max(1, Math.floor(glCanvas.clientWidth * dpr));
    const h = Math.max(1, Math.floor(glCanvas.clientHeight * dpr));
    if (glCanvas.width !== w || glCanvas.height !== h) {
      glCanvas.width = w;
      glCanvas.height = h;
    }
    gl.viewport(0, 0, w, h);
  }

  let drag = null;
  function onPointerDown(e) {
    drag = { x: e.clientX, y: e.clientY, pan: e.shiftKey || e.button === 2 };
    glCanvas.setPointerCapture(e.pointerId);
  }
  function onPointerMove(e) {
    if (!drag) return;
    const dx = e.clientX - drag.x;
    const dy = e.clientY - drag.y;
    drag.x = e.clientX;
    drag.y = e.clientY;
    if (drag.pan) {
      const s = cam.dist * 0.0016;
      const yaw = cam.yaw;
      const right = [Math.cos(yaw), 0, -Math.sin(yaw)];
      const up = [0, 1, 0];
      cam.pan[0] -= (right[0] * dx + up[0] * dy) * s;
      cam.pan[1] -= (right[1] * dx + up[1] * dy) * s;
      cam.pan[2] -= (right[2] * dx + up[2] * dy) * s;
    } else {
      cam.yaw += dx * 0.008;
      cam.pitch = Math.max(-1.45, Math.min(1.45, cam.pitch + dy * 0.008));
    }
  }
  function onPointerUp() { drag = null; }
  function onWheel(e) {
    e.preventDefault();
    cam.dist *= Math.exp(e.deltaY * 0.0012);
    cam.dist = Math.max(0.2, Math.min(100000, cam.dist));
  }

  function perspective(out, fovy, aspect, near, far) {
    const f = 1 / Math.tan(fovy / 2);
    out.fill(0);
    out[0] = f / aspect; out[5] = f;
    out[10] = (far + near) / (near - far);
    out[11] = -1;
    out[14] = (2 * far * near) / (near - far);
  }
  function lookAt(out, eye, target, up) {
    const z = norm(sub(eye, target));
    const x = norm(cross(up, z));
    const y = cross(z, x);
    out[0] = x[0]; out[1] = y[0]; out[2] = z[0]; out[3] = 0;
    out[4] = x[1]; out[5] = y[1]; out[6] = z[1]; out[7] = 0;
    out[8] = x[2]; out[9] = y[2]; out[10] = z[2]; out[11] = 0;
    out[12] = -dot(x, eye); out[13] = -dot(y, eye); out[14] = -dot(z, eye); out[15] = 1;
  }
  function mul(out, a, b) {
    for (let c = 0; c < 4; c++) {
      for (let r = 0; r < 4; r++) {
        out[c * 4 + r] =
          a[0 * 4 + r] * b[c * 4 + 0] +
          a[1 * 4 + r] * b[c * 4 + 1] +
          a[2 * 4 + r] * b[c * 4 + 2] +
          a[3 * 4 + r] * b[c * 4 + 3];
      }
    }
  }
  function sub(a, b) { return [a[0] - b[0], a[1] - b[1], a[2] - b[2]]; }
  function dot(a, b) { return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]; }
  function cross(a, b) {
    return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
  }
  function norm(a) {
    const l = Math.hypot(a[0], a[1], a[2]) || 1;
    return [a[0] / l, a[1] / l, a[2] / l];
  }

  function updateMvp() {
    const center = state.mesh ? centerOf(state.mesh.bounds) : [0, 0, 0];
    const target = [center[0] + cam.pan[0], center[1] + cam.pan[1], center[2] + cam.pan[2]];
    const cp = Math.cos(cam.pitch), sp = Math.sin(cam.pitch);
    const eye = [
      target[0] + cam.dist * cp * Math.sin(cam.yaw),
      target[1] + cam.dist * sp,
      target[2] + cam.dist * cp * Math.cos(cam.yaw),
    ];
    const view = new Float32Array(16);
    lookAt(view, eye, target, [0, 1, 0]);
    const aspect = glCanvas.width / Math.max(1, glCanvas.height);
    const proj = new Float32Array(16);
    perspective(proj, Math.PI / 4, aspect, Math.max(0.01, cam.dist * 0.005), cam.dist * 20 + 10000);
    mul(glState.mvp, proj, view);
  }

  function draw() {
    const gl = glState.gl;
    if (!gl) return;
    resize();
    updateMvp();
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    const mesh = glState.mesh;
    if (mesh.count > 0) {
      gl.useProgram(glState.meshProgram);
      gl.uniformMatrix4fv(glState.uMvp, false, glState.mvp);
      gl.uniform1i(glState.uClip, state.clip ? 1 : 0);
      gl.uniform1f(glState.uClipZ, clipZ());
      bindAttr(gl, glState.meshProgram, 'aPosition', mesh.pos, 3);
      bindAttr(gl, glState.meshProgram, 'aNormal', mesh.nrm, 3);
      bindAttr(gl, glState.meshProgram, 'aColor', mesh.col, 3);
      bindAttr(gl, glState.meshProgram, 'aHighlight', mesh.hl, 1);
      gl.drawArrays(gl.TRIANGLES, 0, mesh.count);
    }
    // Lines: toolpath and pull gizmo.
    const lp = glState.lineProgram;
    gl.useProgram(lp);
    gl.uniformMatrix4fv(glState.lineMvp, false, glState.mvp);
    gl.disable(gl.DEPTH_TEST);
    if (state.pathVisible && glState.path.verts > 0) {
      bindAttr(gl, lp, 'aPosition', glState.path.pos, 3);
      bindAttr(gl, lp, 'aColor', glState.path.col, 3);
      gl.drawArrays(gl.LINES, 0, glState.path.verts);
    }
    if (glState.lines.verts > 0) {
      bindAttr(gl, lp, 'aPosition', glState.lines.pos, 3);
      bindAttr(gl, lp, 'aColor', glState.lines.col, 3);
      gl.drawArrays(gl.LINES, 0, glState.lines.verts);
    }
    gl.enable(gl.DEPTH_TEST);
    requestAnimationFrame(draw);
  }

  function bindAttr(gl, prog, name, buf, size) {
    const loc = gl.getAttribLocation(prog, name);
    if (loc < 0) return;
    gl.bindBuffer(gl.ARRAY_BUFFER, buf);
    gl.enableVertexAttribArray(loc);
    gl.vertexAttribPointer(loc, size, gl.FLOAT, false, 0, 0);
  }

  function centerOf(b) {
    return [(b[0] + b[3]) / 2, (b[1] + b[4]) / 2, (b[2] + b[5]) / 2];
  }
  function diagOf(b) {
    return Math.hypot(b[3] - b[0], b[4] - b[1], b[5] - b[2]);
  }
  function clipZ() {
    if (!state.mesh) return 0;
    const b = state.mesh.bounds;
    return b[2] + (b[5] - b[2]) * state.clipT;
  }

  // ---------- geometry ----------

  function heatColor(t) {
    const stops = [
      [0.13, 0.35, 0.91],
      [0.17, 0.77, 0.66],
      [0.95, 0.82, 0.29],
      [0.91, 0.26, 0.18],
    ];
    t = Math.max(0, Math.min(1, t));
    const s = t * (stops.length - 1);
    const i = Math.min(stops.length - 2, Math.floor(s));
    const f = s - i;
    return [
      stops[i][0] + (stops[i + 1][0] - stops[i][0]) * f,
      stops[i][1] + (stops[i + 1][1] - stops[i][1]) * f,
      stops[i][2] + (stops[i + 1][2] - stops[i][2]) * f,
    ];
  }

  function rebuildGeometry() {
    const gl = glState.gl;
    if (!gl || !state.mesh) return;
    const mesh = state.mesh;
    const pos = mesh.positions;
    const nrm = mesh.normals;
    const idx = mesh.indices;
    const faceTh = mesh.face_thickness || null;
    const count = idx.length;
    const positions = new Float32Array(count * 3);
    const normals = new Float32Array(count * 3);
    const colors = new Float32Array(count * 3);
    const highlights = new Float32Array(count);
    let low = 0, high = 1;
    if (state.analysis) {
      low = state.analysis.thickness.p05;
      high = state.analysis.thickness.p95;
      if (!(high > low)) { low = state.analysis.thickness.min; high = state.analysis.thickness.max; }
      if (!(high > low)) high = low + 1;
    }
    const base = [0.58, 0.66, 0.76];
    for (let k = 0; k < count; k++) {
      const vi = idx[k];
      positions[k * 3] = pos[vi * 3];
      positions[k * 3 + 1] = pos[vi * 3 + 1];
      positions[k * 3 + 2] = pos[vi * 3 + 2];
      normals[k * 3] = nrm[vi * 3];
      normals[k * 3 + 1] = nrm[vi * 3 + 1];
      normals[k * 3 + 2] = nrm[vi * 3 + 2];
      const face = Math.floor(k / 3);
      let c = base;
      if (state.heatmap && faceTh && Number.isFinite(faceTh[face])) {
        c = heatColor((faceTh[face] - low) / (high - low));
      }
      colors[k * 3] = c[0]; colors[k * 3 + 1] = c[1]; colors[k * 3 + 2] = c[2];
      highlights[k] = state.highlightFaces.has(face) ? 1.0 : 0.0;
    }
    upload(gl, glState.mesh.pos, positions);
    upload(gl, glState.mesh.nrm, normals);
    upload(gl, glState.mesh.col, colors);
    upload(gl, glState.mesh.hl, highlights);
    glState.mesh.count = count;
  }

  function upload(gl, buf, data) {
    gl.bindBuffer(gl.ARRAY_BUFFER, buf);
    gl.bufferData(gl.ARRAY_BUFFER, data, gl.DYNAMIC_DRAW);
  }

  function rebuildGizmo() {
    const gl = glState.gl;
    if (!gl || !state.mesh) return;
    const b = state.mesh.bounds;
    const c = centerOf(b);
    const d = diagOf(b);
    const p = norm(state.pull);
    const s = d * 0.42;
    const start = [c[0] - p[0] * s * 0.35, c[1] - p[1] * s * 0.35, c[2] - p[2] * s * 0.35];
    const tip = [c[0] + p[0] * s, c[1] + p[1] * s, c[2] + p[2] * s];
    const perp = norm(cross(p, [0, 1, 0.001]));
    const back = [tip[0] - p[0] * s * 0.22, tip[1] - p[1] * s * 0.22, tip[2] - p[2] * s * 0.22];
    const color = [0.36, 0.88, 1.0];
    const verts = [];
    const cols = [];
    const line = (a, b) => {
      verts.push(a[0], a[1], a[2], b[0], b[1], b[2]);
      cols.push(color[0], color[1], color[2], color[0], color[1], color[2]);
    };
    line(start, tip);
    const w = s * 0.10;
    line(tip, [back[0] + perp[0] * w, back[1] + perp[1] * w, back[2] + perp[2] * w]);
    line(tip, [back[0] - perp[0] * w, back[1] - perp[1] * w, back[2] - perp[2] * w]);
    glState.lines.verts = verts.length / 3;
    if (!glState.lines.pos) glState.lines.pos = gl.createBuffer();
    if (!glState.lines.col) glState.lines.col = gl.createBuffer();
    upload(gl, glState.lines.pos, new Float32Array(verts));
    upload(gl, glState.lines.col, new Float32Array(cols));
  }

  function rebuildToolpathLines(camResult) {
    const gl = glState.gl;
    if (!gl) return;
    if (!camResult) {
      glState.path.verts = 0;
      return;
    }
    const colors = {
      cut: [0.20, 0.95, 0.80],
      plunge: [1.0, 0.62, 0.22],
      rapid: [0.48, 0.55, 0.68],
    };
    const verts = [];
    const cols = [];
    for (const seg of camResult.segments) {
      const c = colors[seg.kind] || [1, 1, 1];
      const pts = seg.points;
      for (let i = 0; i + 5 < pts.length; i += 6) {
        verts.push(pts[i], pts[i + 1], pts[i + 2], pts[i + 3], pts[i + 4], pts[i + 5]);
        cols.push(c[0], c[1], c[2], c[0], c[1], c[2]);
      }
    }
    glState.path.verts = verts.length / 3;
    if (!glState.path.pos) glState.path.pos = gl.createBuffer();
    if (!glState.path.col) glState.path.col = gl.createBuffer();
    upload(gl, glState.path.pos, new Float32Array(verts));
    upload(gl, glState.path.col, new Float32Array(cols));
  }

  // ---------- application ----------

  function setMesh(mesh, analysis, resetView) {
    state.mesh = mesh;
    state.analysis = analysis || null;
    if (resetView) {
      const b = mesh.bounds;
      cam.target = centerOf(b);
      cam.pan = [0, 0, 0];
      cam.dist = diagOf(b) * 1.9;
      cam.yaw = 0.72;
      cam.pitch = 0.35;
      $('clipSlider').value = '1';
      state.clipT = 1;
    }
    state.highlightFaces = new Set();
    state.highlightLabel = '';
    rebuildGeometry();
    rebuildGizmo();
    if (analysis) renderReport(analysis);
    else clearReport();
  }

  function clearReport() {
    $('stats').replaceChildren();
    $('issues').replaceChildren();
    $('features').replaceChildren(el('span', 'hint', 'Run an analysis.'));
    $('passBadge').className = 'badge muted';
    $('passBadge').textContent = '–';
    $('saveReport').disabled = true;
    $('legendLow').textContent = '–';
    $('legendHigh').textContent = '–';
  }

  function el(tag, cls, text) {
    const node = document.createElement(tag);
    if (cls) node.className = cls;
    if (text !== undefined) node.textContent = text;
    return node;
  }

  function stat(label, value, unit) {
    const box = el('div', 'stat');
    box.appendChild(el('div', 'k', label));
    box.appendChild(el('div', 'v', unit ? `${value} ${unit}` : value));
    return box;
  }

  function renderReport(analysis) {
    const badge = $('passBadge');
    badge.className = analysis.pass ? 'badge ok' : 'badge bad';
    badge.textContent = analysis.pass ? 'PASS' : 'ISSUES';
    const stats = $('stats');
    stats.replaceChildren();
    const t = analysis.thickness;
    stats.appendChild(stat('Min wall', t.min.toFixed(3), 'mm'));
    stats.appendChild(stat('P05 wall', t.p05.toFixed(3), 'mm'));
    stats.appendChild(stat('Min draft', analysis.draft.min_deg.toFixed(2), '°'));
    stats.appendChild(stat('Undercut', analysis.undercut.area.toFixed(1), 'mm²'));
    stats.appendChild(stat('Min feature', analysis.summary.min_feature_size.toFixed(2), 'mm'));
    stats.appendChild(stat('Features', String(analysis.summary.feature_count)));
    const issues = $('issues');
    issues.replaceChildren();
    if (!analysis.issues.length) {
      issues.appendChild(el('div', 'issue', 'No rule violations at the current thresholds.'));
    } else {
      for (const issue of analysis.issues) {
        issues.appendChild(el('div', `issue ${issue.severity}`, issue.message));
      }
    }
    renderFeatures(analysis);
    $('saveReport').disabled = false;
    $('legendLow').textContent = `${analysis.thickness.p05.toFixed(2)} mm`;
    $('legendHigh').textContent = `${analysis.thickness.p95.toFixed(2)} mm`;
  }

  function renderFeatures(analysis) {
    const box = $('features');
    box.replaceChildren();
    if (!analysis.features.length) {
      box.appendChild(el('span', 'hint', 'No features recognized.'));
      return;
    }
    analysis.features.forEach((f, index) => {
      const row = el('div', 'feature');
      row.title = 'Click to highlight this feature';
      row.appendChild(el('span', 'kind', f.kind));
      const detail = f.kind === 'hole'
        ? `⌀${f.diameter.toFixed(2)} × ${f.depth.toFixed(2)}`
        : `${f.length.toFixed(1)} × ${f.width.toFixed(1)}`;
      row.appendChild(el('span', 'meta', detail));
      row.appendChild(el('span', 'meta', `#${index + 1}`));
      row.addEventListener('click', () => {
        state.highlightFaces = new Set(f.faces);
        state.highlightLabel = `${f.kind} ${index + 1}`;
        rebuildGeometry();
        setStatus(`Highlighting ${state.highlightLabel}`, 'ok');
      });
      box.appendChild(row);
    });
  }

  async function loadParts() {
    const data = await api('/api/parts');
    const sel = $('partSelect');
    sel.replaceChildren();
    for (const p of data.parts) {
      const o = document.createElement('option');
      o.value = p.id;
      o.textContent = p.name;
      o.title = p.description;
      sel.appendChild(o);
    }
    sel.value = state.partId;
  }

  async function loadPart(id, autoAnalyze) {
    state.partId = id;
    setStatus('Loading part…');
    const mesh = await api(`/api/part?id=${encodeURIComponent(id)}`);
    setMesh(mesh, null, true);
    const option = $('partSelect').selectedOptions[0];
    $('modelSteps').textContent = option
      ? `${option.textContent}: ${mesh.triangle_count} triangles, ${mesh.vertex_count} vertices`
      : `${mesh.triangle_count} triangles`;
    state.cam = null;
    state.gcode = '';
    state.pathVisible = false;
    glState.path.verts = 0;
    $('gcode').textContent = 'No toolpath yet.';
    $('camStats').replaceChildren();
    $('camIssues').replaceChildren();
    $('saveGcode').disabled = true;
    $('modelSteps').textContent = '';
    if (autoAnalyze) {
      await analyze();
    } else {
      setStatus('Part loaded');
    }
  }

  function pullVector() {
    const p = [
      parseFloat($('pullX').value) || 0,
      parseFloat($('pullY').value) || 0,
      parseFloat($('pullZ').value) || 1,
    ];
    if (Math.hypot(p[0], p[1], p[2]) < 1e-9) return [0, 0, 1];
    return p;
  }

  async function analyze() {
    if (!state.mesh) return;
    const pull = pullVector();
    state.pull = pull;
    rebuildGizmo();
    const body = {
      part: state.partId,
      pull,
      min_wall: parseFloat($('minWall').value),
      min_draft_deg: parseFloat($('minDraft').value),
      min_feature: 0.5,
      tool_radius: parseFloat($('toolRadius').value),
      max_samples: 20000,
    };
    setStatus('Analyzing…');
    $('analyzeBtn').disabled = true;
    try {
      const res = await api('/api/analyze', { method: 'POST', body: JSON.stringify(body) });
      setMesh(res.mesh, res.analysis, false);
      setStatus(`Analyzed ${res.analysis.summary.feature_count} feature(s)`, 'ok');
    } catch (e) {
      setStatus(e.message, 'error');
    } finally {
      $('analyzeBtn').disabled = false;
    }
  }

  async function runCam() {
    if (!state.mesh) return;
    const b = state.mesh.bounds;
    const body = {
      part: state.partId,
      operation: $('camOp').value,
      tool_radius: parseFloat($('toolRadius').value),
      stepdown: Math.max(0.1, parseFloat($('camStep').value) || 1),
      stepover: Math.max(0.1, parseFloat($('camStep').value) || 1),
      safe_z: b[5] + 5,
    };
    setStatus('Generating toolpath…');
    $('camBtn').disabled = true;
    try {
      const res = await api('/api/cam', { method: 'POST', body: JSON.stringify(body) });
      state.cam = res;
      state.gcode = res.gcode;
      rebuildToolpathLines(res);
      state.pathVisible = true;
      $('pathToggle').checked = true;
      $('gcode').textContent = res.gcode;
      const stats = $('camStats');
      stats.replaceChildren();
      stats.appendChild(stat('Cut length', res.cutting_length.toFixed(1), 'mm'));
      stats.appendChild(stat('Rapid', res.rapid_length.toFixed(1), 'mm'));
      stats.appendChild(stat('Levels', String(res.levels.length)));
      stats.appendChild(stat('Gouges', String(res.interference.gouges)));
      const issues = $('camIssues');
      issues.replaceChildren();
      const cls = res.interference.pass ? 'issue' : 'issue error';
      issues.appendChild(el('div', cls,
        res.interference.pass
          ? `Clearance check passed (min ${res.interference.min_clearance.toFixed(3)} mm).`
          : `${res.interference.gouges} gouge samples detected.`));
      $('saveGcode').disabled = false;
      setStatus('Toolpath generated', 'ok');
    } catch (e) {
      $('camIssues').replaceChildren(el('div', 'issue error', e.message));
      setStatus(e.message, 'error');
    } finally {
      $('camBtn').disabled = false;
    }
  }

  function download(name, text, type) {
    const blob = new Blob([text], { type: type || 'text/plain' });
    const a = document.createElement('a');
    a.href = URL.createObjectURL(blob);
    a.download = name;
    document.body.appendChild(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(a.href), 2000);
  }

  function wiring() {
    $('partSelect').addEventListener('change', (e) => {
      loadPart(e.target.value, true).catch((err) => setStatus(err.message, 'error'));
    });
    $('analyzeBtn').addEventListener('click', analyze);
    $('camBtn').addEventListener('click', runCam);
    $('heatmapToggle').addEventListener('change', (e) => {
      state.heatmap = e.target.checked;
      rebuildGeometry();
    });
    $('clipToggle').addEventListener('change', (e) => {
      state.clip = e.target.checked;
      if (state.clip && state.clipT >= 0.999) {
        state.clipT = 0.55;
        $('clipSlider').value = '0.55';
      }
    });
    $('clipSlider').addEventListener('input', (e) => {
      state.clipT = parseFloat(e.target.value);
      if (state.clipT < 0.999) state.clip = true;
      $('clipToggle').checked = state.clip;
    });
    $('pathToggle').addEventListener('change', (e) => { state.pathVisible = e.target.checked; });
    $('resetView').addEventListener('click', () => {
      if (!state.mesh) return;
      const b = state.mesh.bounds;
      cam.pan = [0, 0, 0];
      cam.dist = diagOf(b) * 1.9;
      cam.yaw = 0.72;
      cam.pitch = 0.35;
    });
    $('clearHighlight').addEventListener('click', () => {
      state.highlightFaces = new Set();
      state.highlightLabel = '';
      rebuildGeometry();
      setStatus('Highlight cleared');
    });
    $('highlightUndercut').addEventListener('click', () => {
      if (!state.analysis) return;
      state.highlightFaces = new Set(state.analysis.undercut.faces);
      state.highlightLabel = 'undercut faces';
      rebuildGeometry();
      setStatus(`Highlighting ${state.analysis.undercut.faces.length} undercut faces`, 'ok');
    });
    $('highlightDraft').addEventListener('click', () => {
      if (!state.analysis) return;
      state.highlightFaces = new Set(state.analysis.draft.offending_faces);
      state.highlightLabel = 'low-draft faces';
      rebuildGeometry();
      setStatus(`Highlighting ${state.analysis.draft.offending_faces.length} low-draft faces`, 'ok');
    });
    $('saveGcode').addEventListener('click', () => download(`${state.partId}.nc`, state.gcode));
    $('saveReport').addEventListener('click', () => {
      if (!state.analysis) return;
      download(`${state.partId}-dfm.json`, JSON.stringify(state.analysis, null, 2), 'application/json');
    });
    for (const axis of document.querySelectorAll('[data-axis]')) {
      axis.addEventListener('click', () => {
        const [x, y, z] = axis.dataset.axis.split(',').map(Number);
        $('pullX').value = x; $('pullY').value = y; $('pullZ').value = z;
        state.pull = [x, y, z];
        rebuildGizmo();
      });
    }
    for (const id of ['pullX', 'pullY', 'pullZ']) {
      $(id).addEventListener('input', () => { state.pull = pullVector(); rebuildGizmo(); });
    }
    for (const [id, out] of [['minWall', 'minWallOut'], ['minDraft', 'minDraftOut'], ['toolRadius', 'toolOut']]) {
      const update = () => { $(out).textContent = parseFloat($(id).value).toFixed(id === 'minDraft' ? 1 : 2); };
      $(id).addEventListener('input', update);
      update();
    }
    $('camOp').addEventListener('change', () => { $('saveGcode').disabled = true; });
  }

  function shortcuts() {
    window.addEventListener('keydown', (e) => {
      const tag = (e.target && e.target.tagName) || '';
      if (tag === 'INPUT' || tag === 'SELECT' || tag === 'TEXTAREA') return;
      switch (e.key.toLowerCase()) {
        case 'h':
          $('heatmapToggle').checked = !$('heatmapToggle').checked;
          state.heatmap = $('heatmapToggle').checked;
          rebuildGeometry();
          break;
        case 'c':
          $('clipToggle').checked = !$('clipToggle').checked;
          state.clip = $('clipToggle').checked;
          break;
        case 'r':
          $('resetView').click();
          break;
        case 'a':
          analyze();
          break;
        case 'escape':
          $('clearHighlight').click();
          break;
        default:
          return;
      }
      e.preventDefault();
    });
  }

  async function main() {
    wiring();
    shortcuts();
    initGL();
    if (!token) {
      setStatus('Open the tokenized launcher URL', 'error');
      return;
    }
    try {
      await loadParts();
      await loadPart(state.partId, true);
    } catch (e) {
      setStatus(e.message, 'error');
    }
  }

  main();
})();
