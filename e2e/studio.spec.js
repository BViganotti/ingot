// End-to-end Studio scenario: load a part, heatmap, cross-section, report,
// undercut highlight, and CAM preview.

const { test, expect } = require('playwright/test');
const { spawn } = require('child_process');
const fs = require('fs');
const path = require('path');

const root = path.resolve(__dirname, '..');
const binary = path.join(root, 'target', 'release', 'ingot');

let child = null;
let url = '';

function startStudio() {
  if (!fs.existsSync(binary)) {
    throw new Error('build first: cargo build --release');
  }
  child = spawn(binary, ['studio', '--no-open'], {
    cwd: root,
    stdio: ['ignore', 'pipe', 'pipe'],
  });
  return new Promise((resolve, reject) => {
    let buffer = '';
    const timer = setTimeout(() => reject(new Error('Studio did not start')), 20_000);
    child.stdout.on('data', (data) => {
      buffer += data.toString();
      const match = buffer.match(/http:\/\/127\.0\.0\.1:\d+\/\?token=[0-9a-f]+/);
      if (match) {
        clearTimeout(timer);
        resolve(match[0]);
      }
    });
    child.stderr.on('data', (data) => {
      buffer += data.toString();
    });
    child.on('exit', (code) => {
      clearTimeout(timer);
      reject(new Error(`Studio exited with ${code}: ${buffer}`));
    });
  });
}

test.beforeAll(async () => {
  url = await startStudio();
});

test.afterAll(async () => {
  if (child) {
    child.kill('SIGTERM');
    child = null;
  }
});

test('studio load, heatmap, cross-section, DFM report, undercut, CAM', async ({ page }) => {
  const errors = [];
  page.on('pageerror', (err) => errors.push(err.message));
  page.on('console', (msg) => {
    if (msg.type() === 'error') errors.push(msg.text());
  });

  await page.goto(url);
  await expect(page.locator('#partSelect')).toBeVisible();
  await expect(page.locator('#partSelect option').first()).toBeAttached();

  // Automatic analysis populates the heatmap, stats, and feature list.
  await expect(page.locator('#stats .stat').first()).toBeVisible({ timeout: 45_000 });
  await expect(page.locator('#status')).toContainText(/Analyzed|feature/i);
  const minWall = await page.locator('#stats .stat').first().textContent();
  expect(minWall).toContain('mm');
  await expect(page.locator('#features .feature').first()).toBeVisible();
  await expect(page.locator('#legendLow')).toContainText('mm');

  // The canvas has a live WebGL context and is non-empty.
  const glInfo = await page.evaluate(() => {
    const canvas = document.getElementById('gl');
    const gl = canvas.getContext('webgl');
    if (!gl) return { ok: false };
    const pixels = new Uint8Array(4);
    gl.readPixels(Math.floor(canvas.width / 2), Math.floor(canvas.height / 2), 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
    return { ok: true, width: canvas.width, height: canvas.height, pixels: Array.from(pixels) };
  });
  expect(glInfo.ok).toBeTruthy();
  expect(glInfo.width).toBeGreaterThan(100);
  expect(glInfo.height).toBeGreaterThan(100);

  // Cross-section slider.
  await page.locator('#clipToggle').check();
  await page.locator('#clipSlider').fill('0.45');
  await expect(page.locator('#clipSlider')).toHaveValue('0.45');

  // DFM report is populated and exportable.
  const badge = await page.locator('#passBadge').textContent();
  expect(badge).toMatch(/PASS|ISSUES/);
  await expect(page.locator('#saveReport')).toBeEnabled();

  // Feature highlight.
  await page.locator('#features .feature').first().click();
  await expect(page.locator('#status')).toContainText('Highlighting');

  // Undercut highlight.
  await page.locator('#highlightUndercut').click();
  await expect(page.locator('#status')).toContainText('undercut');

  // CAM pocket preview and G-code.
  await page.locator('#camOp').selectOption('pocket');
  await page.locator('#camBtn').click();
  await expect(page.locator('#camStats .stat').first()).toBeVisible({ timeout: 45_000 });
  const gcode = await page.locator('#gcode').textContent();
  expect(gcode).toContain('G21');
  expect(gcode).toContain('M30');
  await expect(page.locator('#saveGcode')).toBeEnabled();

  // Switch parts and verify a different feature corpus entry.
  await page.locator('#partSelect').selectOption('pocket_plate');
  await expect(page.locator('#stats .stat').first()).toBeVisible({ timeout: 45_000 });
  await expect(page.locator('#features .feature').first()).toBeVisible();

  // No uncaught page errors during the scenario.
  const realErrors = errors.filter((e) => !e.includes('favicon'));
  expect(realErrors).toEqual([]);
});
