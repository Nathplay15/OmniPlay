// Browser-side contrast and accessibility audit. Injected by tests/test_accessibility.mjs.
window.auditAccessibility = function (highContrast) {
  const ctx = document.createElement("canvas").getContext("2d", { willReadFrequently: true });
  const cache = new Map();
  function parse(color) {
    if (cache.has(color)) return cache.get(color).slice();
    ctx.clearRect(0, 0, 1, 1);
    ctx.fillStyle = "rgba(0,0,0,0)";
    ctx.fillStyle = color;
    ctx.fillRect(0, 0, 1, 1);
    const d = ctx.getImageData(0, 0, 1, 1).data;
    let out = [d[0], d[1], d[2], d[3] / 255];
    // Keep precision for standard rgb()/rgba() strings.
    const m = /^rgba?\(\s*([\d.]+)[,\s]+([\d.]+)[,\s]+([\d.]+)(?:\s*[,/]\s*([\d.]+)(%?))?\s*\)$/.exec(color);
    if (m) out = [+m[1], +m[2], +m[3], m[4] === undefined ? 1 : +m[4] / (m[5] ? 100 : 1)];
    cache.set(color, out);
    return out.slice();
  }
  function over(fg, bg) {
    const a = fg[3] + bg[3] * (1 - fg[3]);
    if (!a) return [0, 0, 0, 0];
    return [
      (fg[0] * fg[3] + bg[0] * bg[3] * (1 - fg[3])) / a,
      (fg[1] * fg[3] + bg[1] * bg[3] * (1 - fg[3])) / a,
      (fg[2] * fg[3] + bg[2] * bg[3] * (1 - fg[3])) / a,
      a,
    ];
  }
  function lum(c) {
    const v = c.slice(0, 3).map((x) => {
      x /= 255;
      return x <= 0.04045 ? x / 12.92 : Math.pow((x + 0.055) / 1.055, 2.4);
    });
    return 0.2126 * v[0] + 0.7152 * v[1] + 0.0722 * v[2];
  }
  function ratio(a, b) {
    const x = lum(a), y = lum(b);
    return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
  }
  function splitTop(s) {
    const out = []; let depth = 0, cur = "";
    for (const ch of s) {
      if (ch === "(") depth++;
      if (ch === ")") depth--;
      if (ch === "," && depth === 0) { out.push(cur.trim()); cur = ""; }
      else cur += ch;
    }
    if (cur.trim()) out.push(cur.trim());
    return out;
  }
  function parseGradient(g) {
    const colors = [];
    const re = /(?:rgba?|hsla?|color|oklab|oklch|lab|lch)\((?:[^()]|\([^()]*\))*\)|#[0-9a-fA-F]+|\btransparent\b/g;
    let m;
    while ((m = re.exec(g))) colors.push(parse(m[0]));
    return colors;
  }
  function describe(el) {
    let s = el.tagName.toLowerCase();
    if (el.id) s += "#" + el.id;
    if (typeof el.className === "string" && el.className.trim()) s += "." + el.className.trim().split(/\s+/).join(".");
    return s;
  }
  const rootBg = parse(getComputedStyle(document.body).backgroundColor);
  let base = rootBg[3] ? rootBg : parse(getComputedStyle(document.documentElement).backgroundColor);
  if (base[3] < 1) base = over(base, [21, 24, 28, 1]);

  function backgrounds(el) {
    const chain = [];
    for (let n = el; n; n = n.parentElement) chain.unshift(n);
    let bgs = [base];
    let image = false;
    // Sibling artwork is not an ancestor. Insert a worst-case white image
    // and the shade that sits above it before checking the text.
    for (let i = 0; i < chain.length; i++) {
      const n = chain[i];
      let shade = null, artwork = false;
      if (n.id === "hero" && !n.hidden && el.id !== "hero-bg" && el.id !== "hero-art") {
        artwork = true; shade = document.getElementById("hero-shade");
      } else if (n.classList.contains("gd-hero")) {
        artwork = true; shade = n.querySelector(".gd-shade");
      } else if (n.classList.contains("card-art") && n.querySelector("img")) {
        artwork = true;
      }
      if (artwork) {
        chain.splice(i + 1, 0, { artwork: true, white: true });
        i++;
        if (shade && getComputedStyle(shade).display !== "none") {
          chain.splice(i + 1, 0, { artwork: true, shade });
          i++;
        }
      }
    }
    for (const n of chain) {
      if (n.white) { bgs = [[255, 255, 255, 1]]; image = true; continue; }
      const cs = getComputedStyle(n.shade || n);
      const bg = parse(cs.backgroundColor);
      if (bg[3] > 0) {
        bgs = bgs.map((b) => over(bg, b));
        if (bg[3] === 1) image = false;
      }
      if (cs.backgroundImage && cs.backgroundImage !== "none") {
        const layers = splitTop(cs.backgroundImage).reverse();
        for (const layer of layers) {
          if (layer.includes("gradient(")) {
            const stops = parseGradient(layer);
            if (!stops.length) continue;
            const samples = [];
            for (let i = 0; i < stops.length; i++) {
              samples.push(stops[i]);
              if (i + 1 < stops.length) {
                const a = stops[i], b = stops[i + 1];
                const alpha = (a[3] + b[3]) / 2;
                if (alpha > 0) {
                  samples.push([
                    (a[0] * a[3] + b[0] * b[3]) / 2 / alpha,
                    (a[1] * a[3] + b[1] * b[3]) / 2 / alpha,
                    (a[2] * a[3] + b[2] * b[3]) / 2 / alpha,
                    alpha,
                  ]);
                } else samples.push([0, 0, 0, 0]);
              }
            }
            // Radial gradients fade across the element; retain the outer
            // extremes as well as the declared stops.
            const next = [];
            for (const b of bgs) for (const s of samples) next.push(over(s, b));
            bgs = reduce(next);
            if (stops.every((s) => s[3] >= 1)) image = false;
          } else if (layer.includes("url(")) {
            image = true;
          }
        }
      }      const target = n;
      if (target.id === "hero-content") {
        const pseudo = getComputedStyle(target, "::before");
        if (pseudo.content !== "none" && pseudo.display !== "none") {
          const pc = parse(pseudo.backgroundColor);
          if (pc[3] > 0) bgs = bgs.map((c) => over(pc, c));
        }
      }
    }
    return { bgs, image };
  }
  function reduce(list) {
    const seen = new Map();
    for (const c of list) seen.set(c.map((x) => Math.round(x * 100)).join(","), c);
    const arr = [...seen.values()];
    if (arr.length <= 24) return arr;
    // Preserve lightest and darkest candidates for each channel extreme.
    const keep = new Set();
    arr.sort((a, b) => lum(a) - lum(b));
    for (let i = 0; i < 12; i++) { keep.add(arr[i]); keep.add(arr[arr.length - 1 - i]); }
    return [...keep];
  }
  function visible(el) {
    if (!el.getClientRects().length) return false;
    if (el.checkVisibility && !el.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true, opacityProperty: true, visibilityProperty: true })) return false;
    return !el.closest("[hidden]");
  }
  function opacity(el) {
    let o = 1;
    for (let n = el; n; n = n.parentElement) o *= parseFloat(getComputedStyle(n).opacity);
    return o;
  }
  const hex = (c) => "#" + c.slice(0, 3).map((x) => Math.round(x).toString(16).padStart(2, "0")).join("");
  const failures = [];
  let checked = 0;
  let minimum = 21;
  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  const items = [];
  while (walker.nextNode()) {
    const t = walker.currentNode;
    if (t.textContent.trim() && t.parentElement) items.push({ el: t.parentElement, node: t, text: t.textContent.trim() });
  }
  for (const el of document.querySelectorAll("input, textarea, select")) {
    if (["hidden", "checkbox", "radio", "range", "file", "color"].includes(el.type)) continue;
    if (el.tagName === "SELECT") {
      const opt = el.selectedOptions && el.selectedOptions[0];
      if (opt) items.push({ el, text: opt.textContent.trim() });
    } else if (el.value) items.push({ el, text: el.value });
    else if (el.placeholder) items.push({ el, text: el.placeholder, placeholder: true });
  }
  const done = new Set();
  for (const item of items) {
    const { el } = item;
    if (["SCRIPT", "STYLE", "OPTION", "NOSCRIPT"].includes(el.tagName.toUpperCase())) continue;
    const key = el;
    if (!item.placeholder && done.has(key)) continue;
    if (!visible(el)) continue;
    done.add(key);
    const cs = getComputedStyle(el, item.placeholder ? "::placeholder" : null);
    const ecs = getComputedStyle(el);
    let color = parse(cs.color);
    if (el.namespaceURI === "http://www.w3.org/2000/svg" && ecs.fill && ecs.fill !== "none") color = parse(ecs.fill);
    const size = parseFloat(ecs.fontSize);
    const weight = parseInt(ecs.fontWeight, 10) || 400;
    const large = size >= 24 || (size >= 18.666 && weight >= 700);
    // Require AA for normal text everywhere; AAA normal-text contrast in high contrast.
    const required = highContrast ? 7 : 4.5;
    const { bgs, image } = backgrounds(el);
    const op = opacity(el);
    const alpha = color[3] * op;
    let worst = 21, worstBg = bgs[0], worstFg = color;
    for (const b of bgs) {
      const f = over([color[0], color[1], color[2], alpha], b);
      const r = ratio(f, b);
      if (r < worst) { worst = r; worstBg = b; worstFg = f; }
    }
    checked++;
    if (worst < minimum) minimum = worst;
    if (worst + 0.001 < required) {
      const path = [];
      for (let n = el; n && n !== document.body && path.length < 4; n = n.parentElement) path.unshift(describe(n));
      failures.push({
        path: path.join(" > "),
        text: item.text.slice(0, 60),
        ratio: +worst.toFixed(2),
        required,
        fg: hex(worstFg),
        bg: hex(worstBg),
        color: cs.color,
        size,
        large,
        opacity: +op.toFixed(2),
        image,
        disabled: !!el.closest(":disabled, [aria-disabled='true']"),
        placeholder: !!item.placeholder,
      });
    }
  }

  const unnamed = [];
  for (const el of document.querySelectorAll("button, a[href], input, select, textarea, [role='button'], [role='tab'], [tabindex='0']")) {
    if (!visible(el) || el.type === "hidden" || el.closest("[aria-hidden='true']")) continue;
    let name = (el.getAttribute("aria-label") || "").trim();
    const by = el.getAttribute("aria-labelledby");
    if (by) name = by.split(/\s+/).map((id) => document.getElementById(id)?.textContent || "").join(" ").trim();
    if (!name && el.labels && el.labels.length) name = [...el.labels].map((l) => l.textContent).join(" ").trim();
    if (!name && !["INPUT", "SELECT", "TEXTAREA"].includes(el.tagName)) {
      name = (el.innerText || el.textContent || "").trim();
      if (!name) name = [...el.querySelectorAll("img[alt]")].map((i) => i.alt).join(" ").trim();
    }
    if ((!name || !/[\p{L}\p{N}]/u.test(name)) && !(el.classList.contains("osk-key") && /^[-'".,:;!?@#$%&*()+=_/<>[\]{}]$/.test(name))) {
      unnamed.push({ path: describe(el), text: name, title: el.getAttribute("title") || "", tag: el.tagName });
    }
  }
  return { checked, minimum: +minimum.toFixed(2), failures, unnamed };
};
