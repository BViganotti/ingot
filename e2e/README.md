# Studio end-to-end

The Playwright scenario drives the real release binary and browser:

```sh
cargo build --release
cd e2e
npm install
npx playwright test
```

The test launches `target/release/ingot studio --no-open`, parses the tokenized
URL from stdout, and uses the locally installed Chrome channel. It verifies:

1. the part selector and automatic analysis;
2. heatmap legend, DFM stats, and recognized features;
3. a live WebGL canvas;
4. the cross-section slider;
5. the DFM pass/issues badge and report download;
6. feature and undercut highlighting;
7. pocket CAM generation, interference result, and G-code;
8. switching parts and analyzing a second part;
9. no uncaught page errors.

No TypeScript, bundler, CDN, or external asset is required beyond Playwright
itself. If the browser channel is unavailable, install Playwright's Chromium or
remove `channel: 'chrome'` from `playwright.config.js`.
