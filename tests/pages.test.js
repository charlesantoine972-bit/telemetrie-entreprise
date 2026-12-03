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

test('espaces : liste sous le titre du menu, Santé de la partie toujours là, Éditeur selon le réglage et le Mode réaliste', { skip: !chromium && 'Playwright absent' }, async (t) => {
  let navigateur;
  try { navigateur = await chromium.launch(); } catch (e) { t.skip('navigateur de Playwright non installé'); return; }
  try {
    const page = await navigateur.newPage({ viewport: { width: 1366, height: 860 }, reducedMotion: 'reduce' });
    const erreurs = [];
    page.on('pageerror', (e) => erreurs.push(e.message));
    await page.goto(PAGE);
    await page.waitForTimeout(300);
    // Écran de choix du jeu : bouton profil masqué (revient avec le serveur)
    assert.strictEqual(await page.evaluate(() => { const b = document.getElementById('profileChip'); return !!b && getComputedStyle(b).display; }), 'none', 'bouton profil masqué');
    assert.strictEqual(await page.evaluate(() => !!document.getElementById('spaceBtn') || !!document.getElementById('spacePanel')), false, 'plus de ☰ ni de grande fenêtre');
    const ouverte = () => page.evaluate(() => !document.getElementById('spaceMenu').classList.contains('hidden'));
    const tuiles = () => page.evaluate(() => { openSpaces(); const r = [...document.querySelectorAll('#spaceMenu [data-side-btn]')].filter((x) => x.getClientRects().length).map((x) => x.dataset.sideBtn); closeSpaces(); return r; });
    // Réglage éteint (installation) : Santé de la partie visible, Éditeur absent
    await page.evaluate(() => { showLauncher(false); applyAtelier(false); go('accueil'); });
    assert.deepStrictEqual(await tuiles(), ['hub', 'atelier'], 'réglage éteint : Santé de la partie visible, Éditeur masqué');
    // Ouverture au clic : juste sous le titre, espace courant coché, liens du bas
    await page.click('#spaceTitleBtn');
    assert.ok(await ouverte(), 'ouverte au clic');
    const etat = await page.evaluate(() => {
      const b = document.getElementById('spaceTitleBtn').getBoundingClientRect(), m = document.getElementById('spaceMenu').getBoundingClientRect();
      return { expanded: document.getElementById('spaceTitleBtn').getAttribute('aria-expanded'), haspopup: document.getElementById('spaceTitleBtn').getAttribute('aria-haspopup'),
        sous: m.top >= b.bottom && m.top - b.bottom < 12 && Math.abs(m.left - b.left) < 2,
        coche: [...document.querySelectorAll('#spaceMenu [aria-checked="true"]')].map((x) => x.dataset.sideBtn), focus: document.activeElement.dataset.sideBtn,
        textes: [...document.querySelectorAll('#spaceMenu [role^="menuitem"]')].filter((x) => x.getClientRects().length).map((x) => x.textContent.replace('✓', '').trim()) };
    });
    assert.deepStrictEqual(etat, { expanded: 'true', haspopup: 'menu', sous: true, coche: ['hub'], focus: 'hub', textes: ['Espace ETS2', 'Santé de la partie', 'Changer de jeu', 'Paramètres du jeu'] });
    // Clavier : flèche bas puis Entrée → Santé de la partie
    await page.keyboard.press('ArrowDown');
    assert.strictEqual(await page.evaluate(() => document.activeElement.id), 'sideBtnAtelier');
    await page.keyboard.press('Enter');
    assert.deepStrictEqual(await page.evaluate(() => [state.side, state.view, document.getElementById('spaceTitle').textContent, document.activeElement.id]), ['atelier', 'at-saves', 'SANTÉ DE LA PARTIE', 'spaceTitleBtn'], 'changement d’espace, focus rendu au titre');
    assert.ok(!(await ouverte()));
    // Échap ferme et rend le focus ; clic dehors ferme
    await page.keyboard.press('ArrowDown');
    assert.ok(await ouverte(), 'ouverte à la flèche bas');
    await page.keyboard.press('Escape');
    assert.ok(!(await ouverte()), 'Échap ferme');
    assert.strictEqual(await page.evaluate(() => [document.activeElement.id, document.getElementById('spaceTitleBtn').getAttribute('aria-expanded')].join()), 'spaceTitleBtn,false');
    await page.keyboard.press('Enter'); assert.ok(await ouverte(), 'ouverte à Entrée');
    await page.mouse.click(900, 500); assert.ok(!(await ouverte()), 'clic dehors ferme');
    // Réglage allumé : les trois espaces, chaque page dans le bon espace
    await page.evaluate(() => applyAtelier(true));
    assert.deepStrictEqual(await tuiles(), ['hub', 'atelier', 'editeur'], 'trois espaces');
    for (const [side, vues, titre] of [['atelier', ['at-saves', 'at-mods', 'at-jeu', 'at-profil'], 'SANTÉ DE LA PARTIE'], ['editeur', ['at-carriere', 'at-camion', 'at-remorque', 'at-coach'], 'ÉDITEUR DE PARTIE']]) {
      for (const v of vues) {
        const r = await page.evaluate((x) => { go(x); return { side: state.side, titre: document.getElementById('spaceTitle').textContent, ariane: document.getElementById('pbCrumb').textContent }; }, v);
        assert.deepStrictEqual(r, { side, titre, ariane: side === 'atelier' ? 'Santé de la partie' : 'Éditeur de partie' }, v);
      }
    }
    await page.click('#spaceTitleBtn'); await page.click('#spaceMenu [data-side-btn="hub"]');
    assert.deepStrictEqual(await page.evaluate(() => [state.side, document.getElementById('spaceTitle').textContent]), ['hub', 'ESPACE ETS2'], 'retour à l’espace du jeu');
    // Mode réaliste : Éditeur masqué, renvoi vers Santé de la partie → Sauvegardes
    await page.evaluate(() => { go('at-camion'); changerModes({ realiste: true }, 'ets2'); });
    assert.deepStrictEqual(await page.evaluate(() => [state.side, state.view]), ['atelier', 'at-saves'], 'renvoi vers Santé de la partie → Sauvegardes');
    assert.deepStrictEqual(await tuiles(), ['hub', 'atelier'], 'Éditeur de partie masqué');
    assert.strictEqual(await page.evaluate(() => { go('at-coach'); return state.view; }), 'at-saves');
    await page.evaluate(() => changerModes({ realiste: false }, 'ets2'));
    assert.deepStrictEqual(await tuiles(), ['hub', 'atelier', 'editeur']);
    // Réglage éteint dans l'Éditeur : retour à Santé de la partie, qui reste
    await page.evaluate(() => { go('at-carriere'); applyAtelier(false); });
    assert.deepStrictEqual(await tuiles(), ['hub', 'atelier'], 'réglage éteint : seul l’Éditeur disparaît');
    assert.deepStrictEqual(await page.evaluate(() => [state.side, state.view]), ['atelier', 'at-saves']);
    // Menu réduit : le bouton reste utilisable, la liste s'ouvre à côté
    await page.evaluate(() => applyNavMini(true));
    await page.click('#spaceTitleBtn');
    const mini = await page.evaluate(() => { const b = document.getElementById('spaceTitleBtn').getBoundingClientRect(), m = document.getElementById('spaceMenu').getBoundingClientRect(); return { w: b.width >= 24 && b.height >= 24, cote: m.left >= b.right }; });
    assert.deepStrictEqual(mini, { w: true, cote: true }, 'menu réduit');
    await page.keyboard.press('Escape');
    await page.evaluate(() => applyNavMini(false));
    // Paramètres : le titre reste un simple titre (pas de liste, comme avant pas de ☰)
    assert.strictEqual(await page.evaluate(() => { ouvrirParametres('affichage', 'hub'); return document.getElementById('spaceTitleBtn').disabled; }), true);
    assert.strictEqual(await page.evaluate(() => { document.getElementById('optBack').click(); return document.getElementById('spaceTitleBtn').disabled; }), false);
    assert.deepStrictEqual(erreurs, [], 'erreurs JavaScript');
  } finally { await navigateur.close(); }
});

test('refonte 1.1 : pied du menu (seule la maison est cliquable), tuiles des Modes de jeu et fenêtre « Détails », barre d’état', { skip: !chromium && 'Playwright absent' }, async (t) => {
  let navigateur;
  try { navigateur = await chromium.launch(); } catch (e) { t.skip('navigateur de Playwright non installé'); return; }
  try {
    const page = await navigateur.newPage({ viewport: { width: 1366, height: 860 }, reducedMotion: 'reduce' });
    const erreurs = [];
    page.on('pageerror', (e) => erreurs.push(e.message));
    await page.goto(PAGE);
    await page.waitForTimeout(300);
    await page.evaluate(() => { showLauncher(false); go('accueil'); });
    // Pied du menu : logo, nom et version en texte ; seul le bouton maison (#brandBtn) ramène au choix du jeu
    const pied = await page.evaluate(() => { const b = document.getElementById('brandBtn'), r = b.getBoundingClientRect();
      return { tag: b.tagName, texte: b.textContent.trim(), cliquables: document.querySelectorAll('.brandfoot button, .brandfoot a').length, taille: r.width >= 24 && r.height >= 24, label: b.getAttribute('aria-label') }; });
    assert.deepStrictEqual(pied, { tag: 'BUTTON', texte: '', cliquables: 1, taille: true, label: 'Menu principal (choix du jeu)' });
    await page.click('.brandfoot .bf-txt');
    assert.strictEqual(await page.evaluate(() => document.getElementById('launcher').classList.contains('hidden')), true, 'clic sur le nom : rien');
    await page.click('#brandBtn');
    assert.strictEqual(await page.evaluate(() => document.getElementById('launcher').classList.contains('hidden')), false, 'maison : choix du jeu');
    // Modes de jeu : six tuiles, état écrit, interrupteur, Détails
    await page.evaluate(() => { showLauncher(false); changerModes({ realiste: true }, 'ets2'); go('modes'); });
    const tuiles = await page.evaluate(() => [...document.querySelectorAll('#v-modes .mode-tuile')].map((x) => x.id.replace('modeCarte-', '')));
    assert.deepStrictEqual(tuiles, ['realiste', 'hud', 'eco', 'confort', 'annonces', 'carriere']);
    assert.match(await page.evaluate(() => document.getElementById('modesBandeau').textContent), /Mode réaliste activé pour ETS2/);
    // Fenêtre : focus sur Fermer, reste de l'appli inactif, confirmation utilisable, Échap ferme et rend le focus
    await page.click('[data-details="realiste"]');
    assert.deepStrictEqual(await page.evaluate(() => [document.activeElement.id, document.querySelector('.app').inert, !!document.querySelector('#modeFenetreCorps #chronoRaz')]), ['modeFenetreFermer', true, true]);
    await page.click('#chronoRaz');
    assert.strictEqual(await page.evaluate(() => document.getElementById('modal').inert), false, 'confirmation active');
    await page.click('#modalNo');
    await page.keyboard.press('Escape');
    assert.deepStrictEqual(await page.evaluate(() => [document.getElementById('modeFenetre').classList.contains('hidden'), document.querySelector('.app').inert, document.activeElement.dataset.details, !!document.querySelector('#modeCarte-realiste > #modeDetail-realiste[hidden]')]), [true, false, 'realiste', true]);
    // Profil / Sauvegarde : une seule barre pour l'espace (détachée des pages), la même sur les quatre pages de l'Éditeur
    await page.evaluate(() => { changerModes({ realiste: false }, 'ets2'); applyAtelier(true); go('at-carriere'); const f = document.getElementById('atFloat'); f.innerHTML = '<label>Profil<select><option>P</option></select></label>'; atFloatShow(true); });
    for (const v of ['at-carriere', 'at-camion', 'at-remorque', 'at-coach']) {
      const r = await page.evaluate((x) => { go(x); const f = document.getElementById('atFloat'); f.innerHTML = f.innerHTML || 'x'; atFloatShow(true);
        return { parent: f.parentElement.id, visible: !f.classList.contains('hidden'), auDessus: f.getBoundingClientRect().bottom <= document.getElementById('barreEtat').getBoundingClientRect().top }; }, v);
      assert.deepStrictEqual(r, { parent: 'mainContent', visible: true, auDessus: true }, v);
    }
    await page.evaluate(() => { document.getElementById('atFloat').innerHTML = ''; atFloatShow(false); changerModes({ realiste: true }, 'ets2'); go('modes'); });
    // Barre d'état : jeu, plugin, HUD, Mode réaliste
    await page.waitForTimeout(1100);
    assert.match(await page.evaluate(() => document.getElementById('barreEtat').textContent), /Jeu : en attente.*Plugin.*HUD : désactivé.*Mode réaliste : activé/s);
    await page.evaluate(() => changerModes({ realiste: false }, 'ets2'));
    assert.deepStrictEqual(erreurs, [], 'erreurs JavaScript');
  } finally { await navigateur.close(); }
});

test('Market (Diamond 1.2) : vitrine sans menu de gauche, filtres en pastilles, la carte ouvre la fiche dans l’onglet Market', { skip: !chromium && 'Playwright absent' }, async (t) => {
  let navigateur;
  try { navigateur = await chromium.launch(); } catch (e) { t.skip('navigateur de Playwright non installé'); return; }
  try {
    const page = await navigateur.newPage({ viewport: { width: 1366, height: 860 }, reducedMotion: 'reduce' });
    const erreurs = [];
    page.on('pageerror', (e) => erreurs.push(e.message));
    await page.goto(PAGE);
    await page.waitForTimeout(300);
    await page.evaluate(() => { showLauncher(false); openMarketplace(); setRail('market'); });
    const cat = await page.evaluate(() => ({ menu: getComputedStyle(document.querySelector('.side')).display, cartes: document.querySelectorAll('#mkGrid .mk-carte').length,
      chips: [...document.querySelectorAll('#mkCats [data-cat]')].map((b) => b.dataset.cat) }));
    assert.deepStrictEqual(cat, { menu: 'none', cartes: 2, chips: ['all', 'modules', 'trucks', 'cars'] });
    await page.click('#mkCats [data-cat="trucks"]');
    assert.match(await page.evaluate(() => document.getElementById('mkGrid').textContent), /Aucun contenu dans cette catégorie/);
    await page.click('#mkCats [data-cat="all"]');
    await page.click('#mkGrid [data-mk-item="gps"]');
    assert.deepStrictEqual(await page.evaluate(() => [state.view, document.documentElement.dataset.rail, document.getElementById('mkItemName').textContent, getComputedStyle(document.querySelector('.side')).display]), ['mk-item:gps', 'market', 'Mini-GPS', 'none']);
    await page.click('#mkBack');
    assert.strictEqual(await page.evaluate(() => state.view), 'mk-discover');
    await page.click('#mkEtat [data-e="installes"]');
    assert.match(await page.evaluate(() => document.getElementById('mkGrid').textContent), /Aucun contenu installé/);
    assert.deepStrictEqual(erreurs, [], 'erreurs JavaScript');
  } finally { await navigateur.close(); }
});
