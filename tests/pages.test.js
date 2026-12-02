// Parcours de toutes les pages de l'appli (app/index.html) dans un vrai navigateur (Chromium de Playwright) :
// chaque page s'ouvre sans erreur JavaScript, et chaque texte visible a un contraste WCAG 2.2 AA réel
// (couleur calculée, transparences et opacités comprises, sur le vrai fond), en thème sombre et clair ;
// textes indicatifs des champs et taille des cibles (24 px) compris.
// Sans Playwright (poste sans navigateur), le test est sauté.
const test = require('node:test');
const assert = require('node:assert');
const path = require('node:path');

let chromium = null;
try { ({ chromium } = require('playwright')); } catch { /* pas de navigateur : test sauté */ }

const PAGE = 'file://' + path.join(__dirname, '..', 'app', 'index.html');

// Exécuté dans la page : textes visibles de la section ouverte dont le contraste est sous le seuil.
function mesurer() {
  const parse = (c) => {
    let m = c.match(/rgba?\(([^)]+)\)/);
    if (m) { const p = m[1].split(/[ ,/]+/).filter(Boolean).map(Number); return { r: p[0], g: p[1], b: p[2], a: p.length > 3 ? p[3] : 1 }; }
    m = c.match(/color\(srgb ([^)]+)\)/);   // couleurs mélangées (color-mix) et transparences rendues en color(srgb …)
    if (m) { const p = m[1].split(/[ /]+/).filter(Boolean).map(Number); return { r: p[0] * 255, g: p[1] * 255, b: p[2] * 255, a: p.length > 3 ? p[3] : 1 }; }
    return null;
  };
  const over = (f, b) => ({ r: f.r * f.a + b.r * (1 - f.a), g: f.g * f.a + b.g * (1 - f.a), b: f.b * f.a + b.b * (1 - f.a), a: 1 });
  const lin = (v) => { v /= 255; return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; };
  const L = (c) => 0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b);
  const ratio = (a, b) => { const [x, y] = [L(a), L(b)].sort((p, q) => q - p); return (x + 0.05) / (y + 0.05); };
  const fondDe = (el) => {
    const couches = []; let e = el;
    for (; e; e = e.parentElement) {
      const s = getComputedStyle(e);
      if (s.backgroundImage !== 'none' && !/^url/.test(s.backgroundImage)) return null; // dégradé : non mesurable ici
      const c = parse(s.backgroundColor); if (c && c.a > 0) { couches.push(c); if (c.a >= 1) break; }
    }
    let b = e ? couches.pop() : parse(getComputedStyle(document.documentElement).backgroundColor) || { r: 255, g: 255, b: 255, a: 1 };
    if (!e && couches.length === 0) b = parse(getComputedStyle(document.body).backgroundColor);
    while (couches.length) b = over(couches.pop(), b);
    return b;
  };
  const sec = document.querySelector('main > section:not(.hidden)');
  const out = [];
  if (!sec) return out;
  const w = document.createTreeWalker(sec, NodeFilter.SHOW_TEXT);
  const vus = new Set();
  for (let n = w.nextNode(); n; n = w.nextNode()) {
    const el = n.parentElement; if (!el || vus.has(el) || !n.textContent.trim()) continue; vus.add(el);
    if (el.closest('.sr-only, [aria-hidden="true"], svg, canvas, iframe, .hidden, [hidden]')) continue;
    // Commande désactivée : exemptée par WCAG 1.4.3 (composant inactif)
    if (el.closest(':disabled, [aria-disabled="true"]')) continue;
    const r = el.getBoundingClientRect(); if (!r.width || !r.height) continue;
    const s = getComputedStyle(el); if (s.visibility === 'hidden') continue;
    let op = 1; for (let e = el; e; e = e.parentElement) op *= Number(getComputedStyle(e).opacity);
    if (op === 0) continue;
    const fond = fondDe(el); if (!fond) continue;
    const f = parse(s.color); if (!f) continue;
    const fg = over({ ...f, a: f.a * op }, fond);
    const taille = parseFloat(s.fontSize), gras = Number(s.fontWeight) >= 700;
    const seuil = taille >= 24 || (gras && taille >= 18.66) ? 3 : 4.5;
    const v = ratio(fg, fond);
    if (v < seuil - 0.005) out.push(`${v.toFixed(2)}:1 < ${seuil} « ${n.textContent.trim().slice(0, 40)} » (${el.tagName.toLowerCase()}${el.id ? '#' + el.id : ''}${el.className && typeof el.className === 'string' ? '.' + el.className.trim().split(/\s+/).join('.') : ''})`);
  }
  // Texte indicatif des champs (placeholder) : même seuil que le texte
  for (const el of sec.querySelectorAll('input[placeholder], textarea[placeholder]')) {
    if (el.value || el.disabled || !el.getBoundingClientRect().width || el.closest('.hidden, [hidden]')) continue;
    const fond = fondDe(el); const f = parse(getComputedStyle(el, '::placeholder').color); if (!fond || !f) continue;
    const v = ratio(over(f, fond), fond);
    if (v < 4.5 - 0.005) out.push(`${v.toFixed(2)}:1 < 4.5 texte indicatif « ${el.placeholder.slice(0, 40)} » (${el.id ? '#' + el.id : el.tagName.toLowerCase()})`);
  }
  // Taille des cibles (WCAG 2.5.8) : 24 × 24 px au moins, hors liens dans le texte et poignée de largeur du menu
  for (const el of document.querySelectorAll('button, a[href], input, select, [role="button"]')) {
    const r = el.getBoundingClientRect(); if (!r.width || !r.height || el.closest('.hidden, [hidden]')) continue;
    if (el.id === 'sideResize' || (el.tagName === 'A' && getComputedStyle(el).display === 'inline')) continue;
    if (el.matches('input[type=checkbox], input[type=radio]') && el.closest('label')) continue;
    if (r.width < 24 || r.height < 24) out.push(`cible ${Math.round(r.width)}×${Math.round(r.height)} px < 24 « ${(el.textContent || el.getAttribute('aria-label') || '').trim().slice(0, 30)} » (${el.id ? '#' + el.id : el.tagName.toLowerCase()})`);
  }
  return out;
}

test('pages : chaque page s\'ouvre sans erreur, contrastes réels AA en thème sombre et clair', { skip: !chromium && 'Playwright absent' }, async (t) => {
  let navigateur;
  try { navigateur = await chromium.launch(); } catch (e) { t.skip('navigateur de Playwright non installé'); return; }
  try {
    const page = await navigateur.newPage({ viewport: { width: 1366, height: 860 }, reducedMotion: 'reduce' });
    const erreurs = [];
    page.on('pageerror', (e) => erreurs.push(e.message));
    await page.goto(PAGE);
    await page.waitForTimeout(500);
    const vues = await page.evaluate(() => [...document.querySelectorAll('main > section[id^="v-"]')].map((s) => s.id.slice(2)).filter((v) => !['mk-cat', 'mk-item'].includes(v)));
    assert.ok(vues.length > 10, 'pages trouvées : ' + vues.length);
    const contrastes = [];
    for (const theme of ['sombre', 'clair']) {
      await page.emulateMedia({ colorScheme: theme === 'clair' ? 'light' : 'dark' });
      await page.evaluate((t) => { document.documentElement.dataset.theme = t; }, theme);
      for (const v of vues) {
        const avant = erreurs.length;
        await page.evaluate((x) => { showLauncher(false); go(x); }, v);
        await page.evaluate(() => Promise.all(document.getAnimations().map((a) => a.finished.catch(() => {}))));
        await page.waitForTimeout(30);
        for (const e of erreurs.slice(avant)) erreurs[erreurs.indexOf(e)] = `${v} : ${e}`;
        for (const c of await page.evaluate(mesurer)) contrastes.push(`${theme} · ${v} · ${c}`);
      }
    }
    assert.deepStrictEqual(erreurs, [], 'erreurs JavaScript');
    assert.deepStrictEqual([...new Set(contrastes)], [], 'contrastes insuffisants');
  } finally { await navigateur.close(); }
});

test('espaces : Santé de la partie et Éditeur de partie dans le menu ☰, Éditeur masqué par le Mode réaliste', { skip: !chromium && 'Playwright absent' }, async (t) => {
  let navigateur;
  try { navigateur = await chromium.launch(); } catch (e) { t.skip('navigateur de Playwright non installé'); return; }
  try {
    const page = await navigateur.newPage({ viewport: { width: 1366, height: 860 }, reducedMotion: 'reduce' });
    const erreurs = [];
    page.on('pageerror', (e) => erreurs.push(e.message));
    await page.goto(PAGE);
    await page.waitForTimeout(300);
    const tuiles = () => page.evaluate(() => { openSpaces(); const r = [...document.querySelectorAll('#spacePanel .spacetile')].filter((x) => getComputedStyle(x).display !== 'none').map((x) => x.dataset.sideBtn); closeSpaces(); return r; });
    await page.evaluate(() => { showLauncher(false); applyAtelier(true); });
    assert.deepStrictEqual(await tuiles(), ['hub', 'atelier', 'editeur'], 'trois tuiles');
    for (const [side, vues, titre] of [['atelier', ['at-saves', 'at-mods', 'at-jeu', 'at-profil'], 'SANTÉ DE LA PARTIE'], ['editeur', ['at-carriere', 'at-camion', 'at-remorque', 'at-coach'], 'ÉDITEUR DE PARTIE']]) {
      for (const v of vues) {
        const r = await page.evaluate((x) => { go(x); return { side: state.side, titre: document.getElementById('spaceTitle').textContent, ariane: document.getElementById('pbCrumb').textContent }; }, v);
        assert.deepStrictEqual(r, { side, titre, ariane: side === 'atelier' ? 'Santé de la partie' : 'Éditeur de partie' }, v);
      }
    }
    await page.evaluate(() => { go('at-camion'); changerModes({ realiste: true }, 'ets2'); });
    assert.deepStrictEqual(await page.evaluate(() => [state.side, state.view]), ['atelier', 'at-saves'], 'renvoi vers Santé de la partie → Sauvegardes');
    assert.deepStrictEqual(await tuiles(), ['hub', 'atelier'], 'Éditeur de partie masqué');
    assert.strictEqual(await page.evaluate(() => { go('at-coach'); return state.view; }), 'at-saves');
    await page.evaluate(() => changerModes({ realiste: false }, 'ets2'));
    assert.deepStrictEqual(await tuiles(), ['hub', 'atelier', 'editeur']);
    await page.evaluate(() => { go('at-carriere'); applyAtelier(false); });
    assert.deepStrictEqual(await tuiles(), ['hub'], 'réglage Truck & Coach Tools éteint : les deux espaces disparaissent');
    assert.strictEqual(await page.evaluate(() => state.side), 'hub');
    assert.deepStrictEqual(erreurs, [], 'erreurs JavaScript');
  } finally { await navigateur.close(); }
});
