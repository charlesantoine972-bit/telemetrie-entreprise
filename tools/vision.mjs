#!/usr/bin/env node
// Modes « Vision des couleurs » : vérifie que les couleurs à distinguer (km chargés / à vide, réel / course,
// bon / alerte) restent bien différentes pour la vision concernée, simulée (Machado 2009, sévérité 1).
// Écart mesuré en CIEDE2000 ; seuil : 40 pour le mode adapté. Échoue (code 1) sous le seuil.
// Usage : node tools/vision.mjs
import { readFileSync } from 'node:fs';
import { fileURLToPath, pathToFileURL } from 'node:url';
import path from 'node:path';

const racine = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const css = readFileSync(path.join(racine, 'app/commun/tokens.css'), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');
const bloc = (sel) => {
  const i = css.indexOf(sel + ' {'); if (i < 0) throw new Error('Règle introuvable : ' + sel);
  const corps = css.slice(css.indexOf('{', i) + 1, css.indexOf('}', i));
  return Object.fromEntries([...corps.matchAll(/(--[\w-]+)\s*:\s*([^;]+);/g)].map((m) => [m[1], m[2].trim()]));
};
const base = bloc(':root'), clair = { ...base, ...bloc(':root[data-theme="clair"]') };
const resoudre = (t, n) => { let v = t[n]; while (/^var\(/.test(v)) v = t[v.slice(4, -1)]; return v; };

export const MACHADO = {
  rg: [[0.367322, 0.860646, -0.227968], [0.280085, 0.672501, 0.047413], [-0.011820, 0.042940, 0.968881]], // deutéranopie
  pr: [[0.152286, 1.052583, -0.204868], [0.114503, 0.786281, 0.099216], [-0.003882, -0.048116, 1.051998]], // protanopie
  by: [[1.255528, -0.076749, -0.178779], [-0.078411, 0.930809, 0.147602], [0.004733, 0.691367, 0.303900]], // tritanopie
};
export const lin = (c) => { c /= 255; return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4; };
export const rgb = (h) => { const n = parseInt(h.slice(1), 16); return [n >> 16, (n >> 8) & 255, n & 255].map(lin); };
export const simuler = (l, m) => m.map((r) => Math.min(1, Math.max(0, r[0] * l[0] + r[1] * l[1] + r[2] * l[2])));
export function lab([r, g, b]) {
  const f = (t) => (t > 216 / 24389 ? Math.cbrt(t) : (24389 / 27 * t + 16) / 116);
  const x = f((0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.95047), y = f(0.2126 * r + 0.7152 * g + 0.0722 * b), z = f((0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.08883);
  return [116 * y - 16, 500 * (x - y), 200 * (y - z)];
}
export function de2000(a, b) {
  const [L1, a1, b1] = a, [L2, a2, b2] = b, rad = Math.PI / 180;
  const C1 = Math.hypot(a1, b1), C2 = Math.hypot(a2, b2), Cm = (C1 + C2) / 2;
  const G = 0.5 * (1 - Math.sqrt(Cm ** 7 / (Cm ** 7 + 25 ** 7)));
  const ap1 = a1 * (1 + G), ap2 = a2 * (1 + G), Cp1 = Math.hypot(ap1, b1), Cp2 = Math.hypot(ap2, b2);
  const h = (x, y) => { const v = Math.atan2(y, x) / rad; return v < 0 ? v + 360 : v; };
  const hp1 = h(ap1, b1), hp2 = h(ap2, b2);
  const dL = L2 - L1, dC = Cp2 - Cp1;
  let dh = hp2 - hp1; if (Cp1 * Cp2 === 0) dh = 0; else if (dh > 180) dh -= 360; else if (dh < -180) dh += 360;
  const dH = 2 * Math.sqrt(Cp1 * Cp2) * Math.sin((dh / 2) * rad);
  const Lm = (L1 + L2) / 2, Cpm = (Cp1 + Cp2) / 2;
  let hm = hp1 + hp2; if (Cp1 * Cp2 !== 0) hm = Math.abs(hp1 - hp2) > 180 ? (hm + (hm < 360 ? 360 : -360)) / 2 : hm / 2;
  const T = 1 - 0.17 * Math.cos((hm - 30) * rad) + 0.24 * Math.cos(2 * hm * rad) + 0.32 * Math.cos((3 * hm + 6) * rad) - 0.2 * Math.cos((4 * hm - 63) * rad);
  const SL = 1 + (0.015 * (Lm - 50) ** 2) / Math.sqrt(20 + (Lm - 50) ** 2), SC = 1 + 0.045 * Cpm, SH = 1 + 0.015 * Cpm * T;
  const RT = -2 * Math.sqrt(Cpm ** 7 / (Cpm ** 7 + 25 ** 7)) * Math.sin(60 * Math.exp(-(((hm - 275) / 25) ** 2)) * rad);
  return Math.sqrt((dL / SL) ** 2 + (dC / SC) ** 2 + (dH / SH) ** 2 + RT * (dC / SC) * (dH / SH));
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
const PAIRES = [['--loaded', '--empty'], ['--ok', '--race'], ['--ok', '--danger']];
const SEUIL = 40;
const erreurs = [], lignes = [];
for (const [nomTheme, theme, suffixe] of [['Sombre', base, ''], ['Clair', clair, '[data-theme="clair"]']]) {
  for (const [mode, sims] of [['rg', ['rg', 'pr']], ['by', ['by']]]) {
    const t = { ...theme, ...bloc(':root' + '[data-vision="' + mode + '"]'), ...(suffixe ? bloc(':root' + suffixe + '[data-vision="' + mode + '"]') : {}) };
    for (const sim of sims) for (const [a, b] of PAIRES) {
      const d = de2000(lab(simuler(rgb(resoudre(t, a)), MACHADO[sim])), lab(simuler(rgb(resoudre(t, b)), MACHADO[sim])));
      lignes.push(d);
      if (d < SEUIL) erreurs.push(`${nomTheme} · mode ${mode} · vision ${sim} : ${a} ${resoudre(t, a)} / ${b} ${resoudre(t, b)} = ΔE ${d.toFixed(1)} < ${SEUIL}`);
    }
  }
}
console.log(`${lignes.length} paires vérifiées, écart le plus faible : ΔE ${Math.min(...lignes).toFixed(1)}`);
if (erreurs.length) { console.error(erreurs.map((e) => '✗ ' + e).join('\n')); process.exit(1); }
}
