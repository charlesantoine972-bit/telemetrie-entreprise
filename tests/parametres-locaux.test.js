// Paramètres « locaux » (app/fonctionnalites/parametres/locaux/) : options des pages « Bientôt disponible »
// rendues fonctionnelles sur ce PC. Fonctions pures chargées avec vm, et vérifications de structure
// (chargement, appels au pont protégés, clés de stockage partagées, accroches Rust de Diamond).
const test = require('node:test');
const assert = require('node:assert');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

const racine = path.resolve(__dirname, '..');
const dossier = path.join(racine, 'app', 'fonctionnalites', 'parametres', 'locaux');
const FICHIERS = ['locaux.js', 'langue.js', 'audio.js', 'notifications.js', 'raccourcis.js', 'gestion.js', 'donnees.js', 'avance.js', 'mises-a-jour.js'];
const lire = (f) => fs.readFileSync(path.join(dossier, f), 'utf8');

function charger(memoire = {}) {
  const store = { get: (k, d) => (k in memoire ? memoire[k] : d), set: (k, v) => { memoire[k] = v; } };
  const ctx = { store, HORS_APPLI: 'Disponible dans l’appli installée.', HAS_APP: false, console, setTimeout, setInterval, URLSearchParams };
  vm.createContext(ctx);
  const exporter = ['plGet', 'plTaille', 'plRoule', 'nfDecision', 'nfSeuilsFranchis', 'nfAvance', 'nfCarburantPct', 'auVolume', 'rcDepuisEvenement', 'rcTexte',
    'rcEgal', 'rcConflit', 'RC_DEFAUTS', 'lrDateParts', 'lrNombreLocale', 'lrFr', 'geCopiesEnTrop', 'avTestConnexion', 'doResume', 'PL_PAGES', 'PL_DEFAUTS',
    'tchNotifier', 'tchSon', 'tchDire', 'tchJournal'];
  vm.runInContext(FICHIERS.map(lire).join('\n;\n') + '\n' + exporter.map(n => `this.${n} = ${n};`).join('\n'), ctx);
  return ctx;
}

test('paramètres locaux : chargés juste après bientot.js, un fichier par page, fonctions globales exposées', () => {
  const html = fs.readFileSync(path.join(racine, 'app', 'index.html'), 'utf8');
  const apres = html.indexOf('<script src="fonctionnalites/parametres/bientot/bientot.js"></script>');
  assert.ok(apres > 0);
  let pos = apres;
  for (const f of FICHIERS) {
    const i = html.indexOf(`<script src="fonctionnalites/parametres/locaux/${f}"></script>`);
    assert.ok(i > pos, f + ' chargé dans l’ordre, après bientot.js');
    pos = i;
  }
  assert.ok(pos < html.indexOf('<script src="demarrage.js"></script>'));
  assert.match(html, /<link rel="stylesheet" href="fonctionnalites\/parametres\/locaux\/locaux\.css">/);
  const c = charger();
  assert.deepEqual(Object.keys(c.PL_PAGES).sort(), ['audio', 'avance', 'donnees', 'gestion', 'langue', 'maj', 'notifs', 'raccourcis']);
  for (const f of ['tchNotifier', 'tchSon', 'tchDire', 'tchJournal']) assert.equal(typeof c[f], 'function', f);
  // Le groupe ajouté à la page Compte reste « Bientôt » : aucune page locale ne le touche.
  for (const f of FICHIERS) assert.doesNotMatch(lire(f), /oc-compte|PB_AJOUT_COMPTE|activer\w*\('compte'\)/, f);
});

test('paramètres locaux : sécurité et règles (pont protégé, pas d’innerHTML, styles en tokens)', () => {
  for (const f of FICHIERS) {
    const s = lire(f).replace(/\/\*[\s\S]*?\*\/|\/\/.*$/gm, '');
    assert.doesNotMatch(s, /innerHTML|insertAdjacentHTML|onclick\s*=/, f + ' : construit avec createElement / textContent');
    assert.doesNotMatch(s, /window\.tel\.locaux\./, f + ' : les fonctions propres à Diamond passent par plTel (protégées)');
    assert.doesNotMatch(s, /\beval\(|new Function/, f);
  }
  const css = lire('locaux.css').replace(/\/\*[\s\S]*?\*\//g, '');
  assert.doesNotMatch(css, /#[0-9a-f]{3,8}\b|rgba?\(|\b\d+px\b/i, 'tokens seulement, aucune couleur ni taille en dur');
  // le poll de demarrage.js n'est pas touché : les relevés passent par un setInterval à part
  assert.match(lire('locaux.js'), /setInterval\(plTick, 1000\)/);
});

test('paramètres locaux : clés de stockage partagées avec les autres parties de l’appli', () => {
  const c = charger();
  assert.equal(c.PL_DEFAUTS['audio.annonces'], false);
  assert.equal(c.PL_DEFAUTS['audio.voix'], '');
  assert.equal(c.PL_DEFAUTS['audio.volume'], 80);
  assert.equal(c.PL_DEFAUTS['audio.sons'], true);
  const m = { 'audio.volume': 30 };
  assert.equal(charger(m).plGet('audio.volume'), 30, 'lu par store, clé « audio.volume »');
  // tchDire ne parle pas tant que « Lire les alertes à voix haute » est coupé
  assert.equal(charger({ 'audio.annonces': false }).tchDire('Bonjour'), false);
});

test('notifications : décision, seuils de pause, carburant', () => {
  const c = charger();
  const r = { actif: true, maj: true, pause: false, carburant: true, livraison: false, dnd: true, hud: false };
  assert.equal(c.nfDecision(r, 'maj', false), 'systeme');
  assert.equal(c.nfDecision(r, 'pause', false), 'non', 'catégorie coupée');
  assert.equal(c.nfDecision(r, 'carburant', true), 'attente', 'ne pas déranger : gardée pendant la conduite');
  assert.equal(c.nfDecision({ ...r, dnd: false }, 'carburant', true), 'systeme');
  assert.equal(c.nfDecision({ ...r, hud: true }, 'carburant', true), 'bandeau');
  assert.equal(c.nfDecision({ ...r, actif: false }, 'alerte', false), 'non', 'interrupteur général');
  assert.equal(c.nfDecision(r, 'inconnue', false), 'systeme', 'catégorie inconnue = alerte');
  assert.deepEqual([...c.nfSeuilsFranchis(31, 29, [30, 10])], [30]);
  assert.deepEqual([...c.nfSeuilsFranchis(40, 5, [30, 10])], [30, 10]);
  assert.deepEqual([...c.nfSeuilsFranchis(29, 29, [30, 10])], []);
  assert.deepEqual([...c.nfSeuilsFranchis(5, 600, [30, 10])], [], 'après le repos : rien');
  assert.deepEqual([...c.nfSeuilsFranchis(null, 5, [30])], []);
  assert.deepEqual([...c.nfAvance('5')], [5]);
  assert.equal(c.nfCarburantPct({ fuel: 80, truck: { 'fuel.capacity': 800 } }), 10);
  assert.equal(c.nfCarburantPct({ fuel: 80 }), null, 'sans capacité connue');
  assert.equal(c.plRoule({ connected: true, live: { speed: 12 } }), true);
  assert.equal(c.plRoule({ connected: true, live: { speed: 0 } }), false);
  assert.equal(c.plRoule({ connected: false, live: { speed: 12 } }), false);
});

test('audio : volume final (général × type × baisse quand le jeu est devant)', () => {
  const c = charger();
  assert.equal(c.auVolume(80, 100, false, true), 0.8);
  assert.equal(c.auVolume(80, 50, false, true), 0.4);
  assert.equal(c.auVolume(100, 100, true, true), 0.4);
  assert.equal(c.auVolume(100, 100, true, false), 1);
  assert.equal(c.auVolume(-5, 100, false, false), 0);
  assert.equal(c.auVolume(500, 100, false, false), 1);
});

test('raccourcis : touches acceptées, texte, conflits', () => {
  const c = charger();
  assert.equal(c.rcDepuisEvenement({ code: 'KeyH', ctrlKey: true, altKey: true }).code, 'KeyH');
  assert.equal(c.rcDepuisEvenement({ code: 'KeyH' }), null, 'une touche seule gênerait la saisie et le jeu');
  assert.equal(c.rcDepuisEvenement({ code: 'Escape', ctrlKey: true }), null);
  assert.equal(c.rcDepuisEvenement({ code: 'F13', ctrlKey: true }), null);
  assert.equal(c.rcTexte({ ctrl: true, alt: true, shift: true, code: 'Digit7' }), 'Ctrl + Alt + Maj + 7');
  assert.equal(c.rcTexte(c.RC_DEFAUTS.chercher), 'Ctrl + F');
  assert.equal(c.rcConflit(c.RC_DEFAUTS, { ctrl: true, alt: false, shift: false, code: 'KeyM' }, 'jeu'), 'carte');
  assert.equal(c.rcConflit(c.RC_DEFAUTS, { ctrl: true, alt: false, shift: false, code: 'KeyM' }, 'carte'), null);
  // mêmes touches par défaut en jeu que dans le cœur Rust (fonctionnalites/parametres-locaux/src/preferences.rs)
  const rs = fs.readFileSync(path.join(racine, 'diamond', 'fonctionnalites', 'parametres-locaux', 'src', 'preferences.rs'), 'utf8');
  assert.match(rs, /"toucheHud": \{ "ctrl": true, "alt": true, "shift": false, "code": "KeyH" \}/);
  assert.match(rs, /"toucheBandeau": \{ "ctrl": true, "alt": true, "shift": false, "code": "KeyB" \}/);
});

test('langue & région : formats de date, d’heure et de nombres', () => {
  const c = charger();
  const R = (o) => Object.assign({ date: 'jma', nombres: 'fr', heure: '24' }, o);
  assert.equal(c.lrNombreLocale('fr-FR', R({ nombres: 'en' })), 'en-US');
  assert.equal(c.lrNombreLocale(undefined, R({ nombres: 'de' })), 'de-DE');
  assert.equal(c.lrNombreLocale('en-GB', R({ nombres: 'de' })), 'en-GB', 'une autre langue demandée exprès ne change pas');
  const d = new Date(2026, 10, 27, 15, 5, 9);
  const formater = (kind, opts, r) => c.lrDateParts(kind, opts, r).filter(Boolean).map(p => kind === 'heure' || p.opts.hour ? d.toLocaleTimeString(p.loc, p.opts) : d.toLocaleDateString(p.loc, p.opts)).join(' ');
  assert.equal(formater('date', undefined, R({ date: 'iso' })), '2026-11-27');
  assert.equal(formater('date', undefined, R({ date: 'us' })), '11/27/2026');
  assert.match(formater('date', undefined, R({ date: 'texte' })), /^27 nov\.? 2026$/);
  assert.equal(formater('date', { weekday: 'long', day: 'numeric', month: 'long' }, R({ date: 'iso' })), 'vendredi 27 novembre', 'date en toutes lettres : inchangée');
  assert.match(formater('heure', { hour: '2-digit', minute: '2-digit' }, R({ heure: '12' })), /^0?3:05\s?PM$/);
  assert.equal(formater('heure', { hour: '2-digit', minute: '2-digit' }, R()), '15:05');
  const [pd, ph] = c.lrDateParts('tout', { dateStyle: 'short', timeStyle: 'short' }, R({ date: 'iso' }));
  assert.equal(pd.loc, 'sv-SE');
  assert.ok(ph && ph.opts.hour && !pd.opts.hour, 'date et heure séparées');
});

test('gestion, données, avancé : copies en trop, résumé d’import, test de connexion', () => {
  const c = charger();
  const b = [{ name: '2026-11-01_10-00-00' }, { name: '2026-11-03_10-00-00' }, { name: '2026-11-02_10-00-00' }];
  assert.deepEqual(c.geCopiesEnTrop(b, 2).map(x => x.name), ['2026-11-01_10-00-00'], 'la plus ancienne');
  assert.deepEqual([...c.geCopiesEnTrop(b, 0)], [], '« Toutes » : rien n’est effacé');
  assert.equal(c.doResume({ reglages: true, historique: true, trajets: 3, interface: false }), 'tes réglages, ton historique (3 trajets)');
  assert.equal(c.avTestConnexion({ connected: true, live: { game: 'ats' } }, []).ok, true);
  assert.match(c.avTestConnexion({ connected: false }, []).texte, /n’est installé pour aucun jeu/);
  assert.match(c.avTestConnexion({ connected: false }, [{ name: 'ETS2', status: 'ok' }]).texte, /Lance le jeu/);
  assert.match(c.avTestConnexion({ socketError: 'EADDRINUSE' }, []).texte, /port/);
  assert.equal(c.plTaille(5 * 1048576), '5 Mo');
});

test('Diamond : commandes locaux_* déclarées partout (main.rs, build.rs, principale.json, pont.js), jamais pour le HUD', () => {
  const lireD = (f) => fs.readFileSync(path.join(racine, 'diamond', 'coquille', f), 'utf8');
  const cmds = [...lireD('src/commandes/parametres_locaux.rs').matchAll(/pub (?:async )?fn (locaux_\w+)/g)].map(m => m[1]);
  assert.ok(cmds.length >= 14);
  const caps = JSON.parse(lireD('capabilities/principale.json')).permissions;
  const hud = JSON.parse(lireD('capabilities/hud.json')).permissions;
  for (const c of cmds) {
    assert.match(lireD('src/main.rs'), new RegExp('parametres_locaux::' + c + '\\b'), c + ' dans main.rs');
    assert.match(lireD('build.rs'), new RegExp('"' + c + '"'), c + ' dans build.rs');
    assert.ok(caps.includes('allow-' + c.replace(/_/g, '-')), c + ' dans principale.json');
    assert.ok(!hud.some(p => p.includes(c.replace(/_/g, '-'))), c + ' jamais dans hud.json');
    assert.match(lireD('src/pont.js'), new RegExp("\\['" + c + "'"), c + ' dans pont.js');
  }
  // Aucune commande ne reçoit de chemin : les dossiers sont fixés côté Rust, les fichiers passent par la boîte de dialogue.
  assert.doesNotMatch(lireD('src/commandes/parametres_locaux.rs'), /PathBuf::from\(\s*texte|Path::new\(\s*&?texte/);
});
