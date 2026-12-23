#!/usr/bin/env node
// WCAG 2.x contrast check for the frosted-glass palette (Web Analytics Dev).
// Ported from appbuildtemplate/scripts/contrast-check.mjs idea: no deps, computes
// oklch -> sRGB, stacks the translucent glass surfaces over sampled mesh
// backdrops, then checks text pairs (4.5:1) and UI state marks (3:1).
// Run: node scripts/contrast-check.mjs

const srgbToLin = (c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
const linToSrgb = (c) => (c <= 0.0031308 ? 12.92 * c : 1.055 * c ** (1 / 2.4) - 0.055);

function oklchToRgb(L, C, hDeg) {
  const h = (hDeg * Math.PI) / 180;
  const a = C * Math.cos(h);
  const b = C * Math.sin(h);
  const l_ = L + 0.3963377774 * a + 0.2158037573 * b;
  const m_ = L - 0.1055613458 * a - 0.0638541728 * b;
  const s_ = L - 0.0894841775 * a - 1.291485548 * b;
  const l = l_ ** 3;
  const m = m_ ** 3;
  const s = s_ ** 3;
  const lr = +4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s;
  const lg = -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s;
  const lb = -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s;
  const clip = (v) => Math.min(1, Math.max(0, v));
  return [clip(linToSrgb(lr)), clip(linToSrgb(lg)), clip(linToSrgb(lb))].map((v) => v * 255);
}

function hex(h) {
  const s = h.replace('#', '');
  const n = s.length === 3 ? s.split('').map((x) => x + x).join('') : s;
  return [0, 2, 4].map((i) => parseInt(n.slice(i, i + 2), 16));
}

function over(bg, [r, g, b, a = 1]) {
  return [r * a + bg[0] * (1 - a), g * a + bg[1] * (1 - a), b * a + bg[2] * (1 - a)];
}

function lum([r, g, b]) {
  return 0.2126 * srgbToLin(r / 255) + 0.7152 * srgbToLin(g / 255) + 0.0722 * srgbToLin(b / 255);
}

function ratio(fg, bg) {
  const a = lum(fg);
  const b = lum(bg);
  return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
}

// Sampled mesh backdrops for the floatiing window's glass stack.
// Light: darkest and lightest mesh zones; dark: darkest and lightest zones.
const BACKDROPS = {
  light: [
    [150, 195, 250],
    [240, 232, 248],
  ],
  dark: [
    [35, 38, 52],
    [92, 72, 98],
  ],
};

const THEMES = {
  light: {
    surface: {
      panel: [242, 242, 245, 0.62],
      sidebar: [255, 255, 255, 0.45],
      card: [255, 255, 255, 0.58],
      sunken: [255, 255, 255, 0.38],
    },
    color: {
      text: hex('#1d1d1f'),
      secondary: hex('#55555c'),
      muted: hex('#6e6e73'),
      accent: oklchToRgb(0.82, 0.15, 88),
      accentDeep: oklchToRgb(0.48, 0.1, 72),
      accentFg: oklchToRgb(0.2, 0.03, 88),
      up: hex('#1a7f37'),
      down: hex('#b3261e'),
      warn: hex('#8a5a00'),
      dangerBg: hex('#b3261e'),
      dangerFg: hex('#ffffff'),
    },
  },
  dark: {
    surface: {
      panel: [46, 46, 58, 0.62],
      sidebar: [58, 58, 72, 0.58],
      card: [255, 255, 255, 0.15],
      sunken: [255, 255, 255, 0.1],
    },
    color: {
      text: hex('#f2f2f5'),
      secondary: hex('#d6d6de'),
      muted: hex('#bdbdc9'),
      accent: oklchToRgb(0.82, 0.15, 88),
      accentDeep: oklchToRgb(0.88, 0.13, 90),
      accentFg: oklchToRgb(0.2, 0.03, 88),
      up: hex('#7ff0ad'),
      down: hex('#ffc2bd'),
      warn: hex('#ffd166'),
      dangerBg: hex('#b3261e'),
      dangerFg: hex('#ffffff'),
    },
  },
};

// Dark text tokens are overridden by app CSS (tokens.css only ships light values).
const DARK_TEXT = { text: '#e8e8ed', secondary: '#b6b6bf', muted: '#a1a1aa' };

let failures = 0;

for (const [themeName, theme] of Object.entries(THEMES)) {
  console.log(`\n=== ${themeName} ===`);
  const c = theme.color;
  const s = theme.surface;

  // Surface stacks, worst case over all sampled backdrops.
  const stacks = BACKDROPS[themeName].map((mesh) => {
    const panel = over(mesh, s.panel);
    const sidebar = over(panel, s.sidebar);
    const card = over(panel, s.card);
    const sunken = over(card, s.sunken);
    const modalCard = over(mesh, s.card);
    return { mesh, panel, sidebar, card, sunken, modalCard };
  });

  const pairs = [
    // [label, fg, pick(bg), min]
    ['body text on panel', c.text, (x) => x.panel, 4.5],
    ['text on sidebar', c.text, (x) => x.sidebar, 4.5],
    ['text on card', c.text, (x) => x.card, 4.5],
    ['secondary on sidebar', c.secondary, (x) => x.sidebar, 4.5],
    ['secondary on card', c.secondary, (x) => x.card, 4.5],
    ['secondary on panel', c.secondary, (x) => x.panel, 4.5],
    // --mg-muted is copied-token tertiary/icon colour (not used for body copy)
    ['muted icon on card (UI)', c.muted, (x) => x.card, 3.0],
    ['muted icon on panel (UI)', c.muted, (x) => x.panel, 3.0],
    ['focus ring vs card (UI)', c.accentDeep, (x) => x.card, 3.0],
    ['focus ring vs panel (UI)', c.accentDeep, (x) => x.panel, 3.0],
    ['accent-deep text on card', c.accentDeep, (x) => x.card, 4.5],
    ['accent-deep text on sidebar', c.accentDeep, (x) => x.sidebar, 4.5],
    ['accent-fg on accent fill', c.accentFg, () => c.accent, 4.5],
    ['up state text on card', c.up, (x) => x.card, 4.5],
    ['down state text on card', c.down, (x) => x.card, 4.5],
    ['warn state text on card', c.warn, (x) => x.card, 4.5],
    ['danger button text', c.dangerFg, () => c.dangerBg, 4.5],
    ['text on modal/toast card', c.text, (x) => x.modalCard, 4.5],
    ['up dot vs card (UI)', c.up, (x) => x.card, 3.0],
    ['down dot vs card (UI)', c.down, (x) => x.card, 3.0],
  ];

  // Informational: data-viz fills (supplementary encoding; exact values in the
  // adjacent numeric columns / tooltips; plan prescribes accent mixes).
  for (const [label, fg, pick] of [
    ['accent gradient bar vs card (data-viz)', c.accent, (x) => x.card],
    ['heatmap top cell vs card (data-viz)', c.accent, (x) => x.card],
  ]) {
    let worst = Infinity;
    for (const st of stacks) worst = Math.min(worst, ratio(fg, pick(st)));
    console.log(`INFO  ${worst.toFixed(2).padStart(5)} : 1              ${label}`);
  }

  for (const [label, fg, pick, min] of pairs) {
    let worst = Infinity;
    for (const st of stacks) worst = Math.min(worst, ratio(fg, pick(st)));
    const ok = worst >= min;
    if (!ok) failures++;
    console.log(
      `${ok ? 'PASS' : 'FAIL'}  ${worst.toFixed(2).padStart(5)} : 1  (min ${min})  ${label}`,
    );
  }
}

if (failures > 0) {
  console.error(`\n${failures} contrast check(s) failed.`);
  process.exit(1);
}
console.log('\nAll contrast checks passed.');
