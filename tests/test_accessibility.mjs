// Headless Chrome accessibility audit. Usage:
//   node tests/test_accessibility.mjs [--screenshots DIR] [--quick]
// Requires playwright-core or playwright (set PLAYWRIGHT_MODULE to an explicit path)
// and Chrome (set CHROME to its executable). No network access is needed.
import fs from "node:fs";
import http from "node:http";
import path from "node:path";
import assert from "node:assert/strict";
import { fileURLToPath } from "node:url";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(here, "..", "ui");
let pw;
for (const name of [process.env.PLAYWRIGHT_MODULE, "playwright-core", "playwright", "/node_modules/playwright-core"].filter(Boolean)) {
  try { pw = require(name); break; } catch { /* Try the next location. */ }
}
if (!pw) {
  console.error("playwright-core or playwright is required. Set PLAYWRIGHT_MODULE to its path.");
  process.exit(2);
}
const args = process.argv.slice(2);
const quick = args.includes("--quick");
const shotDir = args.includes("--screenshots") ? path.resolve(args[args.indexOf("--screenshots") + 1]) : null;
if (shotDir) fs.mkdirSync(shotDir, { recursive: true });
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".svg": "image/svg+xml", ".png": "image/png", ".json": "application/json", ".webp": "image/webp" };
const server = http.createServer((req, res) => {
  const p = path.resolve(root, "." + decodeURIComponent(new URL(req.url, "http://localhost").pathname));
  const file = p === root || p === root + path.sep ? path.join(root, "index.html") : p;
  if (!file.startsWith(root + path.sep) || !fs.existsSync(file) || !fs.statSync(file).isFile()) {
    res.writeHead(404); res.end(); return;
  }
  res.writeHead(200, { "Content-Type": types[path.extname(file)] || "application/octet-stream" });
  fs.createReadStream(file).pipe(res);
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const url = "http://127.0.0.1:" + server.address().port + "/index.html";
const executablePath = process.env.CHROME || ["/usr/bin/google-chrome", "/usr/bin/chromium", "/usr/bin/chromium-browser"].find((p) => fs.existsSync(p));
const browser = await pw.chromium.launch({ executablePath, headless: true, args: process.getuid?.() === 0 || process.env.CI ? ["--no-sandbox"] : [] });
const auditSource = fs.readFileSync(path.join(here, "accessibility_audit.js"), "utf8");
const failures = new Map();
const unnamed = new Map();
const problems = [];
const errors = [];
let totalChecked = 0;
const minima = { default: 21, high: 21 };

const artwork = '<svg xmlns="http://www.w3.org/2000/svg" width="600" height="400"><defs><linearGradient id="g"><stop offset="0" stop-color="#ffffff"/><stop offset="1" stop-color="#e8b86d"/></linearGradient></defs><rect width="600" height="400" fill="url(#g)"/></svg>';

async function newPage() {
  const context = await browser.newContext({ viewport: { width: 1280, height: 800 }, reducedMotion: "reduce" });
  const page = await context.newPage();
  page.on("pageerror", (e) => errors.push(e.message));
  await page.route(/^https?:\/\/(?!127\.0\.0\.1)/, (route) => {
    if (route.request().resourceType() === "image") return route.fulfill({ status: 200, contentType: "image/svg+xml", body: artwork });
    return route.abort();
  });
  await page.goto(url);
  await page.waitForTimeout(1000);
  await page.evaluate(() => document.getElementById("firstrun-skip")?.click());
  await page.waitForTimeout(600);
  await page.addScriptTag({ content: auditSource });
  return { context, page };
}

async function settle(page, ms = 60) {
  await page.waitForTimeout(ms);
  await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
}

async function setMode(page, mode, size) {
  await page.setViewportSize(mode === "big-picture" ? { width: 1280, height: 800 } : { width: 1920, height: 1080 });
  await page.evaluate(({ mode, size }) => {
    toggleBigPicture(mode === "big-picture");
    applyHandheldLayout();
    const el = document.getElementById("set-text-size");
    el.value = String(size);
    el.dispatchEvent(new Event("change", { bubbles: true }));
    document.body.classList.add("no-anim");
  }, { mode, size });
  await settle(page);
}

async function showView(page, view) {
  await page.evaluate(async (view) => {
    const $ = (id) => document.getElementById(id);
    closeOsk(false);
    if ($("collections-overlay")) $("collections-overlay").hidden = true;
    $("quick-panel").hidden = true;
    if (view === "home") $("guide-home").click();
    else if (view === "library") $("guide-library").click();
    else if (view.startsWith("settings:")) {
      openSettings();
      document.querySelector('#settings-nav [data-cat="' + view.split(":")[1] + '"]').click();
    } else if (view === "game-detail") await openGameDetail(games.find((g) => !g.isStoreTile));
    else if (view === "game-settings") await openGameSettings();
    else if (view === "stats-panel") $("guide-stats").click();
    else if (view === "tools-panel") await openToolsPanel("emulators");
    else if (view === "quick") { $("guide-home").click(); await openQuickPanel(); }
    else if (view === "osk") { $("guide-home").click(); openOsk(); }
    else if (view === "collections") { $("guide-home").click(); window.OmniPlayCollections.open(); }
    else showOnlyPanel(view);
    window.scrollTo(0, 0);
  }, view);
  await settle(page);
}

async function audit(page, label) {
  const result = await page.evaluate(() => auditAccessibility(document.documentElement.dataset.contrast === "high"));
  const mode = await page.evaluate(() => document.documentElement.dataset.contrast === "high" ? "high" : "default");
  totalChecked += result.checked;
  minima[mode] = Math.min(minima[mode], result.minimum);
  for (const f of result.failures) {
    const key = [mode, f.path, f.fg, f.bg].join("|");
    if (!failures.has(key)) failures.set(key, { ...f, mode, view: label });
  }
  for (const u of result.unnamed) unnamed.set(JSON.stringify(u), { ...u, view: label });
}

async function layout(page, label) {
  const found = await page.evaluate(() => {
    const out = [];
    const width = window.innerWidth;
    if (document.documentElement.scrollWidth > width + 1) out.push("horizontal page overflow: " + document.documentElement.scrollWidth + "px");
    const header = document.querySelector("body > header");
    const controls = [...header.querySelectorAll("button, input, nav, #clock, .hdr-status")]
      .filter((el) => el.getClientRects().length && getComputedStyle(el).visibility !== "hidden" && !el.closest("[hidden]"));
    const clip = (el) => {
      const r = el.getBoundingClientRect();
      let left = r.left, right = r.right, top = r.top, bottom = r.bottom;
      const scroller = el.parentElement?.closest("#sections");
      if (scroller) {
        const s = scroller.getBoundingClientRect();
        left = Math.max(left, s.left); right = Math.min(right, s.right);
        top = Math.max(top, s.top); bottom = Math.min(bottom, s.bottom);
      }
      return { left, right, top, bottom };
    };
    const name = (el) => el.id || (el.textContent || "").trim().slice(0, 24) || el.className;
    for (const el of controls) {
      const r = clip(el);
      if (r.right - r.left <= 1) continue;
      if (r.left < -1 || r.right > width + 1) out.push("header control outside viewport: " + name(el));
    }
    for (let i = 0; i < controls.length; i++) {
      for (let j = i + 1; j < controls.length; j++) {
        const a = controls[i], b = controls[j];
        if (a.contains(b) || b.contains(a)) continue;
        const x = clip(a), y = clip(b);
        const w = Math.min(x.right, y.right) - Math.max(x.left, y.left);
        const h = Math.min(x.bottom, y.bottom) - Math.max(x.top, y.top);
        if (w > 2 && h > 2) out.push("overlapping header controls: " + name(a) + " / " + name(b));
      }
    }
    for (const panel of document.querySelectorAll(".panel:not([hidden])")) {
      if (panel.scrollWidth > panel.clientWidth + 2) out.push("horizontal overflow in #" + panel.id + ": " + panel.scrollWidth + " > " + panel.clientWidth);
    }
    return out;
  });
  for (const f of [...new Set(found)]) problems.push(label + ": " + f);
}

async function screenshot(page, name) {
  if (shotDir) await page.screenshot({ path: path.join(shotDir, name + ".png") });
}

try {
  const { page, context } = await newPage();
  const panels = await page.evaluate(() => [...document.querySelectorAll(".panel")].map((p) => p.id));
  const categories = await page.evaluate(() => [...document.querySelectorAll("#settings-nav button")].map((b) => "settings:" + b.dataset.cat));
  const common = ["home", "library", "settings:appearance", "quick", "osk", "collections"];
  const extended = [...new Set([
    ...common,
    ...panels.filter((p) => p !== "settings"),
    ...categories,
  ])];

  for (const contrast of [false, true]) {
    await page.evaluate((c) => {
      for (const id of ["set-high-contrast", "set-strong-focus"]) {
        const el = document.getElementById(id);
        el.checked = c;
        el.dispatchEvent(new Event("change", { bubbles: true }));
      }
    }, contrast);
    for (const mode of ["big-picture", "desktop"]) {
      for (const size of [0, 1, 2]) {
        await setMode(page, mode, size);
        const prefix = ["aa", "aaa"][Number(contrast)] + "-" + mode + "-" + ["100", "125", "150"][size];
        // Use the full panel set for the default size; check the main views
        // for every enlarged size and both contrast modes.
        const views = size === 0 && !quick ? extended : common;
        for (const view of views) {
          await showView(page, view);
          const label = prefix + "-" + view.replace(":", "-");
          await audit(page, label);
          await layout(page, label);
          if (["home", "settings:appearance"].includes(view)) {
            if (view === "settings:appearance" && shotDir) {
              await page.evaluate(() => document.querySelector(".a11y-settings").scrollIntoView({ block: "center", behavior: "instant" }));
              await settle(page);
            } else if (view === "home") {
              await page.evaluate(() => document.querySelector(".card")?.focus({ preventScroll: true }));
            }
            await screenshot(page, label);
          }
        }
        const sizes = await page.evaluate(() => ({
          root: parseFloat(getComputedStyle(document.documentElement).fontSize),
          body: parseFloat(getComputedStyle(document.body).fontSize),
        }));
        await showView(page, "home");
        const targets = await page.evaluate(() => ["hero-play", "hero-details", "search", "search-osk-btn"].map((id) => {
          const r = document.getElementById(id).getBoundingClientRect();
          return { id, width: r.width, height: r.height };
        }));
        if (size > 0) {
          const minimum = size === 1 ? 48 : 54;
          for (const t of targets) {
            if (t.height + 0.5 < minimum || t.width + 0.5 < minimum) problems.push(prefix + ": small touch target " + JSON.stringify(t));
          }
        }
        if (!sizes.root || !sizes.body) problems.push(prefix + ": missing font size");
        page.__sizes = page.__sizes || {};
        page.__sizes[prefix] = sizes;
      }
      const tag = contrast ? "aaa-" : "aa-";
      const base = page.__sizes[tag + mode + "-100"];
      for (const [size, factor] of [["125", 1.25], ["150", 1.5]]) {
        const current = page.__sizes[tag + mode + "-" + size];
        if (Math.abs(current.root / base.root - factor) > 0.02 || Math.abs(current.body / base.body - factor) > 0.02) {
          problems.push(tag + mode + ": text size " + size + " did not scale as expected: " + JSON.stringify({ base, current }));
        }
      }
    }

    // All accent themes in both layouts.
    for (const theme of quick ? [] : ["green", "violet", "cyan", "amber", "mono"]) {
      for (const mode of ["big-picture", "desktop"]) {
        await setMode(page, mode, 0);
        await page.evaluate((theme) => { settings.theme = theme; applySettings(); document.body.classList.add("no-anim"); }, theme);
        for (const view of ["home", "library"]) {
          await showView(page, view);
          await audit(page, (contrast ? "aaa" : "aa") + "-" + mode + "-" + theme + "-" + view);
        }
      }
    }
  }

  // Strong focus is independent of high contrast.
  await page.evaluate(() => {
    window.OmniPlayAccessibility.set({ highContrast: false, strongFocus: true });
  });
  await showView(page, "settings:appearance");
  await page.focus("#set-strong-focus");
  const outline = await page.evaluate(() => {
    const cs = getComputedStyle(document.activeElement);
    return { width: parseFloat(cs.outlineWidth), style: cs.outlineStyle, color: cs.color, outline: cs.outlineColor };
  });
  assert.equal(outline.style, "solid");
  assert.ok(outline.width >= 4, "strong focus outline must be at least 4px");

  // Translation and persistence across reloads.
  await page.evaluate(() => {
    settings.language = "fr";
    applySettings();
  });
  await settle(page);
  assert.equal(await page.textContent("#a11y-settings-title"), "Lisibilité et accessibilité");
  assert.equal(await page.getAttribute("#guide-settings", "aria-label"), await page.evaluate(() => t("nav_settings")));
  const missing = await page.evaluate(() => {
    const expected = Object.keys(I18N_EXTRA.en).filter((k) => k.startsWith("a11y_"));
    return ["en", "fr", "es", "de", "it", "pt", "nl", "pl", "ru", "ja", "ko", "zh", "tr", "ar"]
      .flatMap((lang) => expected.filter((k) => !I18N_EXTRA[lang]?.[k]).map((k) => lang + ":" + k));
  });
  assert.deepEqual(missing, []);

  await page.evaluate(() => {
    settings.language = "en";
    applySettings();
    window.OmniPlayAccessibility.set({ highContrast: true, strongFocus: true });
    textScaleIndex = 2;
    applyTextScale();
  });
  await page.reload();
  await page.waitForTimeout(1000);
  assert.deepEqual(await page.evaluate(() => ({
    contrast: document.documentElement.dataset.contrast,
    focus: document.documentElement.dataset.focus,
    size: document.documentElement.dataset.textSize,
    checked: document.getElementById("set-high-contrast").checked,
  })), { contrast: "high", focus: "strong", size: "xlarge", checked: true });
  await context.close();
} catch (e) {
  errors.push(e.stack || String(e));
} finally {
  await browser.close();
  server.close();
}

console.log("Checked text elements: " + totalChecked);
console.log("Minimum contrast: default " + minima.default + ":1, high contrast " + minima.high + ":1");
for (const f of failures.values()) console.error("Contrast " + f.mode + " " + f.ratio + ":1 (need " + f.required + ") " + f.fg + " on " + f.bg + " " + f.path + " [" + f.text + "] in " + f.view);
for (const u of unnamed.values()) console.error("Unnamed control: " + JSON.stringify(u));
for (const p of [...new Set(problems)]) console.error("Layout: " + p);
for (const e of errors) console.error("Error: " + e);
const bad = failures.size + unnamed.size + problems.length + errors.length;
if (bad) {
  console.error("Accessibility audit failed with " + bad + " issue(s).");
  process.exit(1);
}
console.log("Accessibility audit passed.");
