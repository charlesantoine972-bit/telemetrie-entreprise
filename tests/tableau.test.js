// Tableau de bord du développement dans Diamond (Paramètres → Avancé, mode développeur) :
// analyse du Markdown par tools/tableau-sync.mjs, identifiants identiques à ceux de diamond/coquille/build.rs,
// report d'un fichier de changements, conflits, et surcouche de l'appli (app/fonctionnalites/parametres/locaux/tableau.js).
const test = require('node:test');
const assert = require('node:assert');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

const racine = path.resolve(__dirname, '..');
const lire = (f) => fs.readFileSync(path.join(racine, f), 'utf8');
const sync = () => import('../tools/tableau-sync.mjs');

const EXEMPLE = [
  '# Titre',
  '- [x] Avant toute section',
  '## Première section',
  '- [x] **Q1** · Gênant — détail',
  '- [~] Élément à l’œuvre, ça marche (pas publié)',
  '- [ ] **Modes de jeu en tuiles.** Pourquoi : trop long.',
  '- [ ] Une ligne avec un id <!-- id:mon-id --> et la suite',
  '- simple puce ignorée',
  '### Sous-section',
  '- [ ] **Q1** · doublon',
  '- [ ] Texte très long qui dépasse largement les soixante caractères autorisés pour un identifiant',
  '## Sans éléments',
  'Rien ici.',
  '## Première section',
  '- [ ] **·** gras vide',
  '',
].join('\n');

test('tableau : analyse du Markdown (sections, cases, identifiants)', async () => {
  const { analyser, normaliser } = await sync();
  assert.equal(normaliser('Électricité & Œuvre — « ÇA »'), 'electricite-oeuvre-ca');
  const t = analyser(EXEMPLE);
  assert.match(t.empreinte, /^[0-9a-f]{16}$/);
  assert.deepEqual(t.sections.map(s => [s.id, s.niveau, s.parent]), [
    ['debut', 2, null], ['premiere-section', 2, null], ['sous-section', 3, 'Première section'], ['premiere-section-2', 2, null]]);
  const ids = t.sections.flatMap(s => s.elements.map(e => [e.id, e.etat]));
  assert.deepEqual(ids, [
    ['avant-toute-section', 'x'], ['q1', 'x'], ['element-a-l-oeuvre-ca-marche-pas-publie', '~'], ['modes-de-jeu-en-tuiles', ' '],
    ['mon-id', ' '], ['q1-2', ' '], ['texte-tres-long-qui-depasse-largement-les-soixante-caractere', ' '], ['gras-vide', ' ']]);
  const el = t.sections[1].elements[3];
  assert.equal(el.texte, 'Une ligne avec un id  et la suite', 'commentaire retiré du texte');
  assert.equal(el.ligne, 7);
  assert.ok(ids.every(([id]) => id.length <= 60));
});

test('tableau : mêmes identifiants que build.rs (règle écrite à l’identique des deux côtés)', async () => {
  const { analyser } = await sync();
  // 1. La règle est la même, mot pour mot, dans les deux fichiers.
  const regle = (src, prefixe) => {
    const a = src.indexOf('RÈGLE DES IDENTIFIANTS'), b = src.indexOf('(16 chiffres).', a);
    assert.ok(a > 0 && b > a, 'règle trouvée');
    return src.slice(a, b).split('\n').map(l => l.replace(prefixe, '').trim()).join(' ');
  };
  const rs = lire('diamond/coquille/build.rs'), js = lire('tools/tableau-sync.mjs');
  assert.equal(regle(rs, /^\s*/).replace(/ — écrite à l'identique dans tools\/tableau-sync\.mjs/, ''), regle(js, /^\/\/\s?/).replace(/ — écrite à l'identique dans diamond\/coquille\/build\.rs/, ''));
  assert.match(rs, /cargo:rerun-if-changed=\.\.\/TABLEAU-DE-BORD\.md/);
  // 2. Le JSON produit par la compilation (s'il existe) est identique à l'analyse du script.
  const md = fs.readFileSync(path.join(racine, 'diamond', 'TABLEAU-DE-BORD.md'));
  const js2 = analyser(md);
  const build = path.join(racine, 'diamond', 'target', 'debug', 'build');
  const sorties = fs.existsSync(build) ? fs.readdirSync(build).filter(d => d.startsWith('truck-coach-hub-diamond-'))
    .map(d => path.join(build, d, 'out', 'tableau-diamond.json')).filter(f => fs.existsSync(f))
    .sort((a, b) => fs.statSync(b).mtimeMs - fs.statSync(a).mtimeMs) : [];
  const recent = sorties.find(f => JSON.parse(fs.readFileSync(f, 'utf8')).empreinte === js2.empreinte);
  if (recent) assert.deepStrictEqual(JSON.parse(fs.readFileSync(recent, 'utf8')), js2, 'JSON de build.rs = analyse du script');
  // 3. Sinon (et en plus) : identifiants attendus du vrai tableau de bord.
  const ids = new Set(js2.sections.flatMap(s => s.elements.map(e => e.id)));
  for (const id of ['q1', 'q14', 'u2', 'n2', 'a4', 'f6', 't5', 'modes-de-jeu-en-tuiles', 'tableau-de-bord-dans-l-appli', 'serveur-api-du-hub', 'hud-par-dessus-le-jeu-reglages-et-apercu'])
    assert.ok(ids.has(id), id + ' manque');
  assert.equal(ids.size, js2.sections.reduce((n, s) => n + s.elements.length, 0), 'identifiants uniques');
});

const MODIFS = (base) => ({ version: 1, base, modifs: [
  { id: 'modes-de-jeu-en-tuiles', section: 'premiere-section', action: 'coche', valeur: true, avant: '**Modes de jeu en tuiles.** Pourquoi : trop long.', date: '2026-12-02' },
  { id: 'q1', section: 'premiere-section', action: 'decoche', valeur: false, avant: '**Q1** · Gênant — détail', date: '2026-12-02' },
  { id: 'texte-tres-long-qui-depasse-largement-les-soixante-caractere', section: 'sous-section', action: 'note', valeur: 'à voir avec Max', avant: 'Texte très long qui dépasse largement les soixante caractères autorisés pour un identifiant', date: '2026-12-01' },
  { id: 'avant-toute-section', section: 'debut', action: 'texte', valeur: 'Nouveau texte', avant: 'Avant toute section', date: '2026-12-02' },
  { id: 'avant-toute-section', section: 'debut', action: 'note', valeur: 'ok', avant: 'Avant toute section', date: '2026-12-02' },
  { id: 'q1-2', section: 'sous-section', action: 'retrait', valeur: null, avant: '**Q1** · doublon', date: '2026-12-02' },
  { id: 'ajout-abc', section: 'sous-section', action: 'ajout', valeur: 'Ligne **neuve**', avant: null, date: '2026-12-02' },
  { id: 'ajout-abc', section: 'sous-section', action: 'note', valeur: 'urgent', avant: null, date: '2026-12-02' },
  // conflits
  { id: 'mon-id', section: 'premiere-section', action: 'coche', valeur: true, avant: 'Ancien texte', date: '2026-12-02' },
  { id: 'disparu', section: 'premiere-section', action: 'coche', valeur: true, avant: 'x', date: '2026-12-02' },
  // déjà fait
  { id: 'gras-vide', section: 'premiere-section-2', action: 'decoche', valeur: false, avant: '**·** gras vide', date: '2026-12-02' },
] });

test('tableau : report d’un fichier de changements (aperçu, application, identifiants gardés)', async () => {
  const { analyser, preparer, appliquer, resumeTexte } = await sync();
  const t = analyser(EXEMPLE);
  const prep = preparer(EXEMPLE, MODIFS(t.empreinte));
  assert.equal(prep.baseChangee, false);
  assert.deepEqual(prep.resume.map(r => r.action + ':' + r.id), [
    'coche:modes-de-jeu-en-tuiles', 'decoche:q1', 'note:texte-tres-long-qui-depasse-largement-les-soixante-caractere',
    'texte:avant-toute-section', 'note:avant-toute-section', 'retrait:q1-2', 'ajout:ajout-abc']);
  assert.deepEqual(prep.conflits.map(c => c.id), ['mon-id', 'disparu']);
  assert.match(prep.conflits[0].raison, /texte changé/);
  assert.match(prep.conflits[1].raison, /introuvable/);
  assert.deepEqual(prep.deja.map(d => d.id), ['gras-vide']);
  const resume = resumeTexte(prep);
  for (const mot of [/À cocher \(1\)/, /À décocher \(1\)/, /Notes à ajouter \(2\)/, /Textes modifiés \(1\)/, /Lignes ajoutées \(1\)/, /À retirer \(barrées\) \(1\)/, /CONFLITS, laissés intacts \(2\)/]) assert.match(resume, mot);

  const sortie = appliquer(prep);
  const l = sortie.split('\n');
  assert.equal(l[1], '- [x] Nouveau texte — Note de Charles (2 décembre 2026) : ok <!-- id:avant-toute-section -->');
  assert.equal(l[3], '- [ ] **Q1** · Gênant — détail');
  assert.equal(l[5], '- [x] **Modes de jeu en tuiles.** Pourquoi : trop long.');
  assert.equal(l[6], '- [ ] Une ligne avec un id <!-- id:mon-id --> et la suite', 'conflit laissé intact');
  assert.equal(l[9], '- [ ] ~~**Q1** · doublon~~');
  assert.equal(l[10], '- [ ] Texte très long qui dépasse largement les soixante caractères autorisés pour un identifiant — Note de Charles (1er décembre 2026) : à voir avec Max');
  assert.equal(l[11], '- [ ] Ligne **neuve** — Note de Charles (2 décembre 2026) : urgent', 'ajout en fin de section');
  assert.equal(l[12], '## Sans éléments');
  // Les identifiants des éléments existants n'ont pas changé.
  const avant = analyser(EXEMPLE).sections.flatMap(s => s.elements.map(e => e.id));
  const apres = analyser(sortie).sections.flatMap(s => s.elements.map(e => e.id));
  for (const id of avant) assert.ok(apres.includes(id), id + ' perdu');
  // Une seconde passe ne trouve plus rien à faire (sauf les conflits).
  const p2 = preparer(sortie, MODIFS(t.empreinte));
  assert.deepEqual(p2.resume, []);
  assert.equal(p2.baseChangee, true);
  // Fins de ligne Windows gardées.
  assert.match(appliquer(preparer(EXEMPLE.replace(/\n/g, '\r\n'), MODIFS(t.empreinte))), /\r\n- \[x\] \*\*Modes/);
});

test('tableau : ligne de commande (aperçu sans écrire, puis --appliquer sur une copie)', async () => {
  const { execFileSync } = require('node:child_process');
  const os = require('node:os');
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'tableau-'));
  try {
    const md = path.join(dir, 'TABLEAU.md'), js = path.join(dir, 'modifs.json');
    fs.writeFileSync(md, EXEMPLE);
    const { analyser } = await sync();
    fs.writeFileSync(js, JSON.stringify(MODIFS(analyser(EXEMPLE).empreinte)));
    const script = path.join(racine, 'tools', 'tableau-sync.mjs');
    const apercu = execFileSync(process.execPath, [script, js, '--fichier', md], { encoding: 'utf8' });
    assert.match(apercu, /Aperçu seulement/);
    assert.equal(fs.readFileSync(md, 'utf8'), EXEMPLE, 'rien écrit sans --appliquer');
    const ecrit = execFileSync(process.execPath, [script, js, '--fichier', md, '--appliquer'], { encoding: 'utf8' });
    assert.match(ecrit, /7 changement\(s\) reporté\(s\), 2 conflit\(s\)/);
    assert.notEqual(fs.readFileSync(md, 'utf8'), EXEMPLE);
    fs.writeFileSync(js, '{"pas":"un export"}');
    assert.throws(() => execFileSync(process.execPath, [script, js, '--fichier', md], { stdio: 'pipe' }));
  } finally { fs.rmSync(dir, { recursive: true, force: true }); }
});

function chargerAppli(memoire = {}, tableau = null) {
  const store = { get: (k, d) => (k in memoire ? JSON.parse(JSON.stringify(memoire[k])) : d), set: (k, v) => { memoire[k] = JSON.parse(JSON.stringify(v)); } };
  const ctx = { store, window: { TCH_TABLEAU: tableau }, console, Date };
  vm.createContext(ctx);
  const noms = ['tdbTableau', 'tdbLire', 'tdbEcrire', 'tdbChanger', 'tdbExport', 'tdbDejaPris', 'tdbEffacerDeja', 'tdbCompter', 'tdbCompteurTexte', 'tdbEffectif', 'tdbNbChangements'];
  vm.runInContext(lire('app/fonctionnalites/parametres/locaux/tableau.js') + '\n' + noms.map(n => `this.${n} = ${n};`).join('\n'), ctx);
  return ctx;
}

test('tableau : surcouche de l’appli (jamais mélangée à l’origine), export, « déjà pris en compte »', async () => {
  const { analyser, preparer, appliquer } = await sync();
  const tab = analyser(EXEMPLE), memoire = {};
  const c = chargerAppli(memoire, tab);
  assert.equal(c.tdbCompteurTexte(c.tdbCompter(tab, c.tdbLire())), '2 faits · 1 pas publié · 5 à faire');
  let m = c.tdbLire();
  c.tdbChanger(tab, m, 'modes-de-jeu-en-tuiles', 'coche', true, '2026-12-02');
  c.tdbChanger(tab, m, 'q1', 'note', 'vu', '2026-12-02');
  c.tdbChanger(tab, m, 'q1-2', 'retrait', true, '2026-12-02');
  c.tdbChanger(tab, m, 'mon-id', 'coche', true);
  c.tdbChanger(tab, m, 'mon-id', 'coche', false);       // retour à l'origine : le changement disparaît
  m.ajouts.push({ id: 'ajout-1', section: 'sous-section', texte: 'Nouvelle', coche: false, date: '2026-12-02' });
  c.tdbEcrire(m);
  assert.deepEqual(Object.keys(memoire['tableau.modifs'].elements).sort(), ['modes-de-jeu-en-tuiles', 'q1', 'q1-2']);
  assert.equal(tab.sections[1].elements[3].etat, ' ', 'le tableau d’origine n’est pas touché');
  assert.equal(c.tdbCompteurTexte(c.tdbCompter(tab, c.tdbLire())), '3 faits · 1 pas publié · 4 à faire');
  assert.equal(c.tdbEffectif(tab.sections[1].elements[1], m.elements.q1).modifie, true);
  const exp = c.tdbExport(tab, c.tdbLire());
  assert.equal(exp.version, 1); assert.equal(exp.base, tab.empreinte);
  assert.deepEqual(exp.modifs.map(x => x.action + ':' + x.id), ['coche:modes-de-jeu-en-tuiles', 'note:q1', 'retrait:q1-2', 'ajout:ajout-1']);
  for (const x of exp.modifs) for (const k of ['id', 'section', 'action', 'valeur', 'avant', 'date']) assert.ok(k in x, k);
  assert.deepEqual(c.tdbDejaPris(tab, c.tdbLire()), []);
  // Charles reporte l'export, Diamond est recompilé : tout est « déjà pris en compte ».
  const neuf = analyser(appliquer(preparer(EXEMPLE, JSON.parse(JSON.stringify(exp)))));
  const deja = c.tdbDejaPris(neuf, c.tdbLire());
  assert.equal(deja.length, 4);
  const vide = c.tdbEffacerDeja(neuf, c.tdbLire());
  assert.equal(c.tdbNbChangements(vide), 0);
  // Élément disparu du tableau : aussi « déjà pris en compte » (la ligne ajoutée, elle, reste à reporter).
  const m2 = c.tdbLire();
  assert.deepEqual(c.tdbDejaPris({ sections: [] }, m2).map(d => d.id), ['modes-de-jeu-en-tuiles', 'q1', 'q1-2']);
});

test('tableau : branchements (Diamond seulement, mode développeur, sécurité, styles en tokens)', () => {
  const html = lire('app/index.html');
  assert.match(html, /<script src="fonctionnalites\/parametres\/locaux\/tableau\.js"><\/script>/);
  assert.match(html, /<link rel="stylesheet" href="fonctionnalites\/parametres\/locaux\/tableau\.css">/);
  const js = lire('app/fonctionnalites/parametres/locaux/tableau.js').replace(/\/\*[\s\S]*?\*\/|\/\/.*$/gm, '');
  assert.doesNotMatch(js, /innerHTML|insertAdjacentHTML|onclick\s*=|\beval\(|new Function/);
  assert.match(js, /store\.get\(TDB_CLE/); assert.match(lire('app/fonctionnalites/parametres/locaux/tableau.js'), /const TDB_CLE = 'tableau\.modifs'/);
  assert.match(js, /'Disponible dans Diamond\.'/);
  assert.match(js, /data-mode-dev/);
  assert.match(lire('app/fonctionnalites/parametres/bientot/bientot.js'), /\[data-mode-dev\]/);
  assert.match(lire('app/fonctionnalites/parametres/locaux/avance.js'), /'Mode développeur',\n\s*tdbGroupe\(\),/);
  const css = lire('app/fonctionnalites/parametres/locaux/tableau.css').replace(/\/\*[\s\S]*?\*\//g, '');
  assert.doesNotMatch(css, /#[0-9a-f]{3,8}\b|rgba?\(|hsla?\(|\b\d+px\b/i, 'tokens seulement');
  for (const m of css.matchAll(/font-(?:size|weight):\s*([^;}]+)/g)) assert.match(m[1].trim(), /^var\(--f[sw]-|^\.95em$/);
  // Diamond : injecté dans la fenêtre principale seulement, comme les notes de version.
  const main = lire('diamond/coquille/src/main.rs');
  assert.match(main, /include_str!\("\.\.\/\.\.\/fonctionnalites\/tableau-de-bord\/ecran\/tableau-diamond\.js"\)/);
  assert.match(main, /\.initialization_script\(ECRAN_TABLEAU\.replace\("__TABLEAU_DIAMOND__", TABLEAU_DIAMOND\)\)/);
  assert.match(lire('diamond/fonctionnalites/tableau-de-bord/ecran/tableau-diamond.js'), /window, 'TCH_TABLEAU'/);
  assert.doesNotMatch(lire('main.js') + lire('preload.js'), /TCH_TABLEAU/, 'rien dans la version classique');
  assert.match(require('../package.json').scripts.test, /tests\/tableau\.test\.js$/);
});
