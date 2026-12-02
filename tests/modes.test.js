// Modes de jeu (app/fonctionnalites/modes/) : calculs purs du Mode réaliste, de l'éco-conduite, du confort,
// de l'économie et de la carrière, et suivi en direct (modesTick) sans interface.
const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

const DOSSIER = path.join(__dirname, '..', 'app', 'fonctionnalites', 'modes');
const FICHIERS = ['modes.js', 'chrono.js', 'regles.js', 'conduite.js', 'economie.js'];
const NOMS = ['chronoAvancer', 'chronoNeuf', 'batterieAvancer', 'vitesseAvancer', 'vitesseLimite', 'permisAvancer', 'permisAmende', 'amendesNouvelles',
  'surchargeEtat', 'surchargeAvancer', 'entretienAvancer', 'entretienReste', 'entretienFait', 'pneusAvancer', 'carburantAvancer',
  'ecoAvancer', 'ecoScore', 'confortAvancer', 'confortScore', 'noteRealiste', 'noteLettre', 'economieReglages', 'coutsAvancer', 'coutsTotal',
  'bilanMois', 'chargesTotal', 'modesTick', 'modesMission', 'changerModes', 'modesDe', 'pageMasqueeRealiste', 'majMenuRealiste', 'modesDire', 'modesSignaler',
  'verrouRealiste', 'annonceArret', 'CHRONO', 'ECONOMIE', 'SURCHARGE'];

function charger(extra = {}) {
  const memoire = {};
  const ctx = Object.assign({
    store: { get: (k, d) => (k in memoire ? JSON.parse(memoire[k]) : d), set: (k, v) => { memoire[k] = JSON.stringify(v); } },
    activeGame: 'ets2', announce: () => {}, state: { view: 'accueil' }, Date, Math, Number, JSON, Object, Array, String
  }, extra);
  const src = FICHIERS.map(f => fs.readFileSync(path.join(DOSSIER, f), 'utf8')).join('\n');
  vm.runInNewContext(src + `\nthis.api = { ${NOMS.join(', ')} };`, ctx);
  return { A: ctx.api, memoire, ctx };
}
const { A } = charger();
const plain = x => JSON.parse(JSON.stringify(x));

/* ---------- Chronotachygraphe complet ---------- */
function rouleur() {
  let e = null; const evs = []; let t = 10080 * 3; // lundi de la semaine 3, 0 h
  const pas = (dt, kmh) => { t += dt; const r = A.chronoAvancer(e, { gameTime: t, speed: kmh / 3.6 }); e = r.e; evs.push(...r.evenements); };
  pas(0, 0);
  const conduire = min => { for (let i = 0; i < min; i += 10) pas(Math.min(10, min - i), 80); };
  return { pas, conduire, get e() { return e; }, evs, get t() { return t; } };
}
test('chrono : pause fractionnée 15 + 30 min remet la conduite continue à zéro', () => {
  const r = rouleur();
  r.conduire(120); r.pas(15, 0); r.conduire(60);
  assert.equal(r.e.continu, 180); assert.equal(r.e.fraction, true);
  r.pas(30, 0);
  assert.equal(r.e.continu, 0, '30 min après une pause de 15 min : pause complète');
  assert.ok(r.evs.some(x => /fractionnée/.test(x.texte)));
});
test('chrono : alerte 15 min avant 4 h 30 puis infraction', () => {
  const r = rouleur();
  r.conduire(260);
  assert.ok(r.evs.some(x => x.niveau === 'alerte' && /Pause obligatoire/.test(x.texte) && x.notif.cat === 'pause'));
  assert.equal(r.e.infractions.length, 0);
  r.conduire(20);
  assert.deepEqual(plain(r.e.infractions.map(x => x.type)), ['continu']);
});
test('chrono : journée de 9 h, 10 h deux fois par semaine, puis infraction', () => {
  const r = rouleur();
  const journee = min => { for (let fait = 0; fait < min; fait += 240) { r.conduire(Math.min(240, min - fait)); r.pas(45, 0); } r.pas(660, 0); };
  journee(570); journee(570);
  assert.equal(r.e.longs, 2); assert.equal(r.e.infractions.length, 0, 'deux journées de 9 h 30 : permises');
  journee(570);
  assert.deepEqual(plain(r.e.infractions.map(x => x.type)), ['jour'], 'troisième journée longue de la semaine');
  assert.ok(r.evs.some(x => /Journée prolongée à 10 h \(2 sur 2/.test(x.texte)));
});
test('chrono : repos journalier réduit (9 h), normal (11 h), plus de 3 réduits = infraction', () => {
  const r = rouleur();
  r.conduire(200); r.pas(540, 0);
  assert.equal(r.e.jour, 0); assert.equal(r.e.reduits, 1);
  r.pas(120, 0);
  assert.equal(r.e.reduits, 0, '11 h de repos : repos normal');
  for (let i = 0; i < 4; i++) { r.conduire(200); r.pas(540, 0); }
  assert.equal(r.e.reduits, 4);
  assert.ok(r.e.infractions.some(x => x.type === 'reduits'));
});
test('chrono : repos journalier à commencer dans les 15 h (13 h après 3 réduits)', () => {
  const r = rouleur();
  for (let i = 0; i < 4; i++) { r.conduire(240); r.pas(60, 0); }   // 4 × (4 h + 1 h de pause) = 20 h sans repos
  assert.ok(r.evs.some(x => /Repos journalier à commencer dans 15 min/.test(x.texte)));
  assert.ok(r.e.infractions.some(x => x.type === 'reposJour'));
});
test('chrono : 56 h par semaine et 90 h sur deux semaines', () => {
  const r = rouleur();
  const jour = () => { r.conduire(240); r.pas(45, 0); r.conduire(240); r.pas(660, 0); };   // 8 h de conduite
  for (let i = 0; i < 6; i++) jour();
  assert.equal(r.e.semaine, 2880);
  r.conduire(240); r.pas(45, 0); r.conduire(240);                 // 7e jour : 56 h tout juste
  assert.ok(r.evs.some(x => /56 h/.test(x.texte)));
  assert.ok(!r.e.infractions.some(x => x.type === 'semaine'));
  r.conduire(60);                                                  // 57 h
  assert.ok(r.e.infractions.some(x => x.type === 'semaine'));
  r.pas(720, 0); r.conduire(240);                                  // plus de 144 h sans repos de 45 h
  assert.ok(r.evs.some(x => /Repos hebdomadaire de 45 h à commencer dans 15 min/.test(x.texte)));
  assert.ok(r.e.infractions.some(x => x.type === 'reposHebdo'), '6 jours sans repos de 45 h');
  // Semaine suivante : la précédente compte pour les 90 h
  r.pas(10080 * 4 - r.t + 1, 0);
  assert.equal(r.e.semaine, 0); assert.equal(r.e.semainePrec, 3660);
  r.pas(2700, 0);
  assert.ok(r.evs.some(x => /Repos hebdomadaire de 45 h fait/.test(x.texte)));
  for (let i = 0; i < 4; i++) { r.conduire(240); r.pas(45, 0); r.conduire(120); r.pas(660, 0); }   // 24 h de plus : 85 h
  r.conduire(240); r.pas(45, 0);
  assert.ok(!r.e.infractions.some(x => x.type === 'deuxSemaines'));
  r.conduire(120);                                                 // 91 h sur deux semaines
  assert.ok(r.e.infractions.some(x => x.type === 'deuxSemaines'));
});

/* ---------- Vitesse, permis ---------- */
test('vitesse poids lourd : 90 km/h (ETS2), 105 km/h (ATS), limitation affichée, gros excès', () => {
  const pas = (v, kmh, lim, jeu = 'ets2') => A.vitesseAvancer(v, { speed: kmh / 3.6, speedLimit: lim / 3.6, odometer: 100 }, jeu);
  let r = pas(null, 92, 130); assert.equal(r.evenements.length, 0, 'tolérance de 3 km/h');
  r = pas(null, 95, 130); assert.equal(r.v.n, 1); assert.match(r.evenements[0].texte, /limite poids lourd/);
  r = pas(r.v, 94, 130); assert.equal(r.v.n, 1, 'même excès');
  r = pas(r.v, 80, 130); r = pas(r.v, 95, 130); assert.equal(r.v.n, 2, 'nouvel excès après être repassé sous la limite');
  assert.equal(pas(null, 100, 0, 'ats').evenements.length, 0);
  assert.equal(pas(null, 110, 0, 'ats').v.n, 1);
  r = pas(null, 75, 50); assert.equal(r.v.n, 1); assert.equal(r.v.nGros, 1); assert.deepEqual(plain(r.evenements.map(x => x.type)), ['exces', 'grosExces']);
  assert.equal(A.vitesseLimite({ speedLimit: 0 }, 'ets2').kmh, 90);
});
test('permis à points : retraits, un point tous les 1 000 km, suspension à 0', () => {
  let r = A.permisAvancer(null, [{ points: 4, raison: 'feu rouge' }], 1000);
  assert.equal(r.p.points, 8); assert.match(r.evenements[0].texte, /4 points en moins/);
  for (let km = 1010; km <= 2010; km += 10) r = A.permisAvancer(r.p, [], km);
  assert.equal(r.p.points, 9);
  r = A.permisAvancer(r.p, [{ points: 4, raison: 'a' }, { points: 4, raison: 'b' }, { points: 2, raison: 'c' }], 2020);
  assert.equal(r.p.points, 0); assert.equal(r.p.suspendu, true);
  assert.ok(r.evenements.some(x => x.notif && x.notif.titre === 'Permis suspendu' && x.notif.cat === 'alerte'));
  assert.equal(A.permisAmende('red_signal'), 4); assert.equal(A.permisAmende('speeding'), 1); assert.equal(A.permisAmende('inconnu'), 1);
  // Amendes de la mission en cours : seules les nouvelles comptent
  const job = { started: 5, expenseItems: [{ type: 'péage', amount: 10 }, { type: 'amende', offence: 'speeding', amount: 300 }] };
  let a = A.amendesNouvelles(null, job); assert.equal(a.nouvelles.length, 1);
  a = A.amendesNouvelles(a.a, job); assert.equal(a.nouvelles.length, 0);
  job.expenseItems.push({ type: 'amende', offence: 'red_signal', amount: 500 });
  assert.equal(A.amendesNouvelles(a.a, job).nouvelles[0].offence, 'red_signal');
});

/* ---------- Surcharge, entretien, pneus, carburant ---------- */
test('surcharge : cargaison + masse à vide estimée, 40 t (ETS2), 80 000 lb (ATS), convoi exceptionnel autorisé', () => {
  const L = (m, extra) => ({ trailerConnected: true, job: Object.assign({ 'cargo.mass': m, 'source.city': 'A', 'destination.city': 'B', cargo: 'x' }, extra) });
  assert.equal(A.surchargeEtat(L(25000), 'ets2').surcharge, false);
  assert.equal(A.surchargeEtat(L(26000), 'ets2').total, 40500);
  assert.equal(A.surchargeEtat(L(26000), 'ets2').surcharge, true);
  assert.equal(A.surchargeEtat(L(60000, { 'is.special.job': true }), 'ets2').surcharge, false);
  assert.equal(A.surchargeEtat(L(21000), 'ats').surcharge, false);
  assert.equal(A.surchargeEtat(L(22000), 'ats').surcharge, true);
  assert.equal(A.surchargeEtat({ trailerConnected: false, job: { 'cargo.mass': 30000 } }, 'ets2'), null);
  let r = A.surchargeAvancer(null, L(30000), 'ets2'); assert.equal(r.evenements.length, 1); assert.match(r.evenements[0].texte, /estimé/);
  r = A.surchargeAvancer(r.s, L(30000), 'ets2'); assert.equal(r.evenements.length, 0, 'une alerte par mission');
});
test('entretien : rappel, retard, remise à zéro par réparation ou bouton', () => {
  const regl = { vidangeKm: 10000, controleJours: 30 };
  let r = A.entretienAvancer(null, { odometer: 1000, gameTime: 0, wear: { engine: 0.2 } }, regl);
  r = A.entretienAvancer(r.e, { odometer: 10200, gameTime: 100, wear: { engine: 0.2 } }, regl);
  assert.ok(r.evenements.some(x => /Vidange à faire dans 800 km/.test(x.texte)));
  r = A.entretienAvancer(r.e, { odometer: 11500, gameTime: 31 * 1440, wear: { engine: 0.2 } }, regl);
  assert.deepEqual(plain(r.evenements.map(x => x.niveau)), ['infraction', 'infraction']);
  assert.equal(A.entretienReste(r.e, regl).retard, true);
  const v = A.entretienFait(r.e, 'vidange'); assert.equal(A.entretienReste(v, regl).km, 10000); assert.ok(A.entretienReste(v, regl).jours < 0);
  r = A.entretienAvancer(r.e, { odometer: 11510, gameTime: 31 * 1440 + 5, wear: { engine: 0.05 } }, regl);
  assert.ok(r.evenements.some(x => /réparé au garage/.test(x.texte)));
  assert.equal(A.entretienReste(r.e, regl).retard, false);
});
test('pneus : usure au km et des roues, neufs à la réparation', () => {
  let r = A.pneusAvancer(null, { odometer: 0, wear: { wheels: 0 } });
  for (let km = 10; km <= 1500; km += 10) r = A.pneusAvancer(r.p, { odometer: km, wear: { wheels: 0 } });
  assert.ok(Math.abs(r.p.sante - 99) < 1e-9, String(r.p.sante));
  r = A.pneusAvancer(r.p, { odometer: 1510, wear: { wheels: 0.85 } });
  assert.equal(Math.round(r.p.sante), 15); assert.ok(r.evenements.some(x => /Pneus usés/.test(x.texte)));
  r = A.pneusAvancer(r.p, { odometer: 1520, wear: { wheels: 0 } });
  assert.ok(r.p.sante > 99.9); assert.ok(r.evenements.some(x => /pneus neufs/.test(x.texte)));
});
test('carburant : réserve, litres ajoutés, panne sèche', () => {
  const L = (fuel, kmh = 50, warn = false) => ({ fuel, speed: kmh / 3.6, fuelWarning: warn, truck: { 'fuel.capacity': 400 } });
  let r = A.carburantAvancer(null, L(100));
  r = A.carburantAvancer(r.c, L(39));
  assert.equal(r.evenements[0].notif.cat, 'carburant');
  r = A.carburantAvancer(r.c, L(38)); assert.equal(r.evenements.length, 0, 'une seule alerte');
  r = A.carburantAvancer(r.c, L(138, 0)); assert.equal(r.ajoutes, 100); assert.equal(r.c.reserve, false);
  r = A.carburantAvancer(r.c, L(0.2, 0));
  assert.ok(r.evenements.some(x => x.type === 'panne'));
  r = A.carburantAvancer(r.c, L(0.2, 0)); assert.ok(!r.evenements.some(x => x.type === 'panne'));
});

/* ---------- Éco-conduite, confort, note ---------- */
test('éco-conduite : régime, freinage brusque, régulateur', () => {
  let r = A.ecoAvancer(null, { speed: 80 / 3.6, rpm: 1200, accel: [0, 0, 0], cruise: 80 / 3.6 });
  assert.equal(r.note, 100);
  r = A.ecoAvancer(r.e, { speed: 80 / 3.6, rpm: 1900, accel: [0, 0, 0], cruise: 0 });
  assert.equal(r.note, 70); assert.equal(r.souci, 'regime');
  r = A.ecoAvancer(r.e, { speed: 79.8 / 3.6, rpm: 1200, accel: [0, 0, 0] }, { lat: 0, lon: -0.5 });
  assert.equal(r.note, 60); assert.equal(r.e.freinages, 1);
  r = A.ecoAvancer(r.e, { speed: 79.8 / 3.6, rpm: 1200, accel: [0, 0, 0] }, { lat: 0, lon: -0.5 });
  assert.equal(r.e.freinages, 1, 'même freinage');
  assert.equal(A.ecoScore(r.e), Math.round((100 + 70 + 60 + 60) / 4));
  assert.equal(A.ecoAvancer(r.e, { speed: 1, rpm: 3000 }).note, null, 'à l’arrêt : pas noté');
});
test('confort des passagers : freinages et virages brusques', () => {
  let r = A.confortAvancer(null, { speed: 50 / 3.6 }, { lat: 0, lon: -0.4 });
  assert.equal(r.c.freinages, 1);
  r = A.confortAvancer(r.c, { speed: 50 / 3.6 }, { lat: 0.3, lon: -0.4 });
  assert.equal(r.c.freinages, 1); assert.equal(r.c.virages, 1);
  r = A.confortAvancer(r.c, { speed: 50 / 3.6 }, { lat: 0, lon: 0 });
  r = A.confortAvancer(r.c, { speed: 50 / 3.6, accel: [0, 0, 0.4 * 9.81] });
  assert.equal(r.c.freinages, 2, 'tiré de accel sans gforce');
  assert.equal(A.confortScore(r.c), 100 - 3 * 3);
});
test('note du Mode réaliste', () => {
  assert.equal(A.noteRealiste({}).note, 'A');
  const n = A.noteRealiste({ exces: 2, grosExces: 1, chrono: 1, entretien: true, panne: true });
  assert.equal(n.points, 100 - 10 - 5 - 10 - 10 - 15); assert.equal(n.note, 'D');
});

/* ---------- Économie et carrière ---------- */
test('économie réaliste : défauts par jeu, coûts estimés', () => {
  assert.equal(A.economieReglages({}, 'ets2').prixLitre, 1.65);
  assert.equal(A.economieReglages({ prixLitre: 2 }, 'ats').prixLitre, 2);
  assert.equal(A.economieReglages({ prixLitre: null }, 'ats').monnaie, '$');
  const reg = A.economieReglages({}, 'ets2');
  let r = A.coutsAvancer(null, { gameTime: 600, odometer: 1000, rpm: 1200, speed: 20 }, 0, reg);
  r = A.coutsAvancer(r.s, { gameTime: 630, odometer: 1040, rpm: 1200, speed: 20 }, 100, reg);
  assert.ok(Math.abs(r.d.carburant - 165) < 1e-9); assert.ok(Math.abs(r.d.salaire - 9) < 1e-9); assert.ok(Math.abs(r.d.assurance - 4.8) < 1e-9);
  r = A.coutsAvancer(r.s, { gameTime: 640, odometer: 1040, rpm: 0, speed: 0 }, 0, reg);
  assert.equal(A.coutsTotal(r.d), 0, 'moteur éteint : pas de salaire');
});
test('carrière : bilan du mois (réel − charges − estimé), euros et dollars séparés', () => {
  const jobs = [{ game: 'ets2', ended: 150, revenue: 10000, expenses: 1500 }, { game: 'ets2', ended: 50, revenue: 999, expenses: 0 }, { game: 'ats', ended: 150, revenue: 5000, expenses: 0 }];
  const b = A.bilanMois(jobs, 'ets2', 100, 200, { credit: 2000, garages: 500, salaires: 'x' }, { carburant: 300, salaire: 200, assurance: 0 });
  assert.deepEqual(plain(b), { jeu: 'ets2', missions: 1, revenus: 10000, depenses: 1500, soldeReel: 8500, charges: 2500, estimes: 500, solde: 5500 });
  assert.equal(A.bilanMois(jobs, 'ats', 100, 200, {}, null).solde, 5000);
});

/* ---------- Suivi en direct (modesTick) ---------- */
test('modesTick : rien n’est calculé hors Mode réaliste ; règles, mission et annonces quand il est actif', () => {
  const dits = [], notifs = [];
  const { A: B, memoire } = charger({ tchDire: t => dits.push(t), tchNotifier: (a, b, c) => notifs.push([a, c]) });
  const L = (t, kmh, extra) => Object.assign({ game: 'ets2', gameTime: t, speed: kmh / 3.6, speedLimit: 0, rpm: 1200, odometer: 1000 + t, fuel: 300, truck: { brand: 'Volvo', name: 'FH', 'fuel.capacity': 400 }, wear: { engine: 0.1, wheels: 0.1 } }, extra);
  const sn = (t, kmh, extra, job, jobs) => ({ connected: true, live: L(t, kmh, extra), job, jobs: jobs || [] });
  B.modesTick(sn(600, 80)); B.modesTick(sn(610, 80));
  assert.deepEqual(Object.keys(memoire), [], 'Mode réaliste désactivé : aucun calcul, rien d’enregistré');
  B.changerModes({ realiste: true });
  memoire['audio.annonces'] = 'true';
  const job = { started: 777, missionType: 'truck', expenseItems: [] };
  for (let t = 600; t <= 880; t += 10) B.modesTick(sn(t, 80, {}, job));
  assert.ok(JSON.parse(memoire['chrono.ets2']).continu >= 270);
  assert.ok(dits.some(x => /Pause obligatoire/.test(x)), 'annonce vocale par tchDire');
  assert.ok(notifs.some(([titre, cat]) => titre === 'Pause obligatoire' && cat === 'pause'));
  B.modesTick(sn(890, 100, {}, job));   // excès : 100 km/h pour 90
  B.modesTick(sn(900, 0, {}, job, [{ started: 0, ended: 1 }]));
  B.modesTick(sn(910, 0, {}, null, [{ started: 777, ended: 2, status: 'livrée', from: 'Paris', to: 'Lyon' }]));
  const rec = B.modesMission({ started: 777 });
  assert.equal(rec.realiste, true); assert.equal(rec.exces, 1); assert.equal(rec.chrono, 1);
  assert.ok(rec.couts.salaire > 0, 'économie réaliste : salaire estimé');
  assert.ok(notifs.some(([titre, cat]) => titre === 'Mission livrée' && cat === 'livraison'));
  const suivi = JSON.parse(memoire['modes.suivi.ets2']);
  assert.equal(suivi.permis.points, 12 - 1, 'infraction de chrono : −1 point');
  assert.ok(JSON.parse(memoire['batterie.ets2'])['Volvo FH']); assert.ok(JSON.parse(memoire['pneus.ets2'])['Volvo FH']); assert.ok(JSON.parse(memoire['entretien.ets2'])['Volvo FH']);
});
test('annonces vocales : secours speechSynthesis, rien si désactivées', () => {
  const parle = [];
  const { A: B, memoire } = charger({ SpeechSynthesisUtterance: function (t) { this.text = t; }, speechSynthesis: { speak: u => parle.push(u.text) } });
  B.modesDire('Bonjour'); assert.equal(parle.length, 0);
  memoire['audio.annonces'] = 'true';
  B.modesDire('Bonjour'); assert.deepEqual(parle, ['Bonjour']);
});
const EDITEUR_VIEWS = JSON.parse(fs.readFileSync(path.join(__dirname, '..', 'app', 'commun', 'navigation.js'), 'utf8')
  .match(/const EDITEUR_VIEWS = (\[[^\]]+\]);/)[1].replace(/'/g, '"'));
test('Mode réaliste : tout l’espace Éditeur de partie masqué pour le jeu du profil, Santé de la partie reste', () => {
  const { A: B } = charger({ jeuAtelier: () => 'ats', EDITEUR_VIEWS });
  assert.deepEqual(EDITEUR_VIEWS, ['at-carriere', 'at-camion', 'at-remorque', 'at-coach']);
  assert.equal(B.pageMasqueeRealiste('at-camion'), false);
  B.changerModes({ realiste: true }, 'ets2');
  assert.equal(B.pageMasqueeRealiste('at-camion'), false, 'profil ATS : réglage d’ATS');
  B.changerModes({ realiste: true }, 'ats');
  for (const v of EDITEUR_VIEWS) assert.equal(B.pageMasqueeRealiste(v), true, v);
  for (const v of ['at-saves', 'at-mods', 'at-jeu', 'at-profil']) assert.equal(B.pageMasqueeRealiste(v), false, v + ' (Santé de la partie)');
  assert.equal(B.verrouRealiste('trailerRepair', 'ats'), 'Réparer', 'cadenas gardés en sécurité');
  assert.equal(B.verrouRealiste('money', 'ats'), 'Argent');
});
test('Mode réaliste : Éditeur de partie retiré de la liste des espaces et renvoi vers Santé de la partie → Sauvegardes', () => {
  const classes = new Set(), allers = [], annonces = [];
  const tuile = { classList: { toggle: (c, on) => { if (on) classes.add(c); else classes.delete(c); } } };
  const state = { side: 'editeur', view: 'at-carriere' };
  const { A: B } = charger({ EDITEUR_VIEWS, state, outilsAffiches: true, document: { getElementById: id => id === 'sideBtnEditeur' ? tuile : null },
    go: v => { allers.push(v); state.view = v; state.side = 'atelier'; }, announce: t => annonces.push(t) });
  assert.equal(B.majMenuRealiste(), false); assert.ok(!classes.has('hidden'), 'tuile visible sans Mode réaliste');
  B.changerModes({ realiste: true }, 'ets2');   // appelle majMenuRealiste
  assert.ok(classes.has('hidden'), 'tuile masquée');
  assert.deepEqual(allers, ['at-saves'], 'renvoyé vers Sauvegardes');
  assert.match(annonces.join(' '), /Éditeur de partie est masqué/);
  assert.equal(B.majMenuRealiste(), false, 'déjà dans Santé de la partie : pas de nouveau renvoi');
  B.changerModes({ realiste: false }, 'ets2');
  assert.ok(!classes.has('hidden'), 'tuile de retour');
});
test('carte Mode réaliste : « l’espace Éditeur de partie est masqué »', () => {
  const page = fs.readFileSync(path.join(DOSSIER, 'page.js'), 'utf8');
  assert.match(page, /L’espace Éditeur de partie est masqué/);
  assert.match(page, /l’espace Éditeur de partie est masqué \(Santé de la partie reste disponible\)/);
  assert.doesNotMatch(page, /pages Camions et|Pages Camions et/);
});
test('fichiers des Modes de jeu : moins de 300 lignes, inclus dans index.html, styles en tokens', () => {
  const html = fs.readFileSync(path.join(__dirname, '..', 'app', 'index.html'), 'utf8');
  for (const f of fs.readdirSync(DOSSIER)) {
    const n = fs.readFileSync(path.join(DOSSIER, f), 'utf8').split('\n').length;
    assert.ok(n < 300, `${f} : ${n} lignes`);
    if (f.endsWith('.js')) assert.ok(html.includes(`<script src="fonctionnalites/modes/${f}"></script>`), f);
  }
  const css = fs.readFileSync(path.join(DOSSIER, 'modes.css'), 'utf8');
  assert.doesNotMatch(css, /#[0-9a-f]{3,8}\b|rgba?\(/i, 'couleurs : tokens seulement');
  const hub = html.slice(html.indexOf('id="navHub"'), html.indexOf('id="navEntreprise"'));
  assert.doesNotMatch(hub, /data-view="hud"|hudOnNav/, 'HUD retiré du menu En jeu');
  const page = html.slice(html.indexOf('<section id="v-modes"'), html.indexOf('</section>', html.indexOf('<section id="v-modes"')));
  assert.match(page, /<input type="checkbox" data-module="hud" id="hudOnNav" role="switch"/, 'interrupteur du HUD dans la carte HUD');
  assert.match(page, /id="hudPersonnaliser"/);
});

test('annonces vocales du car : prochain arrêt, terminus, une seule fois par arrêt', () => {
  const { A } = charger();
  const car = (arret, cur, count) => ({ inService: true, lineNumber: '12', nextStop: arret, stage: { current: cur, count } });
  assert.equal(A.annonceArret(car('Madrid', 1, 3)), 'Prochain arrêt : Madrid.');
  assert.equal(A.annonceArret(car('Madrid', 1, 3)), null, 'pas répété');
  assert.equal(A.annonceArret(car('Lyon', 2, 3)), 'Prochain arrêt : Lyon.');
  assert.equal(A.annonceArret(car('Brest', 3, 3)), 'Terminus : Brest.');
  assert.equal(A.annonceArret({ inService: false }), null);
  assert.equal(A.annonceArret(car('Brest', 3, 3)), 'Terminus : Brest.', 'nouveau service : annoncé de nouveau');
});
