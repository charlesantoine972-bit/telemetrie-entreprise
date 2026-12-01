/* Règles du Mode réaliste suivies pendant que l'on roule : batterie, vitesse poids lourd, permis à points,
   surcharge, entretien périodique, pneus, panne sèche. Fonctions pures (état d'avant + relevé → état d'après
   + évènements), testées dans tests/modes.test.js. Le jeu n'a ni batterie, ni pneus, ni permis : ce sont des
   modèles de l'appli, réglés sur des ordres de grandeur réels. */

const kmhDe = L => Math.abs(Number(L && L.speed) || 0) * 3.6;
/** Kilomètres roulés depuis le relevé précédent (saut de compteur : téléportation, autre camion → 0). */
const kmDepuis = (avant, odo) => (avant == null || !Number.isFinite(odo)) ? 0 : (odo - avant > 0 && odo - avant < 50 ? odo - avant : 0);

/* ---------- Batterie (modèle de l'appli) ---------- */
// Une batterie de camion dure environ 200 000 km : 0,0005 % par km ; chaque démarrage du moteur l'use un peu
// (0,01 %). Une réparation du moteur (usure qui baisse nettement, au garage ou avec un outil) la remet à neuf.
const BATTERIE = { parKm: 0.0005, parDemarrage: 0.01, faible: 30 };
function batterieNeuve(){ return { sante: 100, odo: null, tourne: null, usure: null, demarrages: 0 }; }
function batterieAvancer(b, L){
  b = Object.assign(batterieNeuve(), b || {});
  const ev = [];
  if (!L || L.paused) return { b, evenements: ev };
  const odo = Number(L.odometer), rpm = Number(L.rpm), usure = L.wear && Number(L.wear.engine);
  if (Number.isFinite(usure)) {
    if (b.usure != null && usure < b.usure - 0.01) { b.sante = 100; ev.push({ niveau: 'info', texte: 'Moteur réparé : batterie neuve.' }); }
    b.usure = usure;
  }
  if (Number.isFinite(odo)) { b.sante -= kmDepuis(b.odo, odo) * BATTERIE.parKm; b.odo = odo; }
  if (Number.isFinite(rpm)) {
    const tourne = rpm > 100;
    if (b.tourne === false && tourne) { b.sante -= BATTERIE.parDemarrage; b.demarrages++; }
    b.tourne = tourne;
  }
  const avant = b.sante;
  b.sante = Math.max(0, Math.min(100, b.sante));
  if (avant >= BATTERIE.faible && b.sante < BATTERIE.faible) ev.push({ niveau: 'alerte', texte: 'Batterie usée (moins de 30 %) : fais réparer le camion au garage.' });
  return { b, evenements: ev };
}

/* ---------- Vitesse poids lourd ---------- */
// Limite des poids lourds : 90 km/h en Europe (ETS2), 65 mph ≈ 105 km/h aux États-Unis (ATS).
// Excès : plus de 3 km/h au-dessus de la limite qui s'applique (la plus basse entre la limite poids lourd et
// la limitation affichée). Gros excès : plus de 20 km/h au-dessus. Fin de l'excès : 2 km/h sous la limite.
const VITESSE = { ets2: 90, ats: 105, tolerance: 3, gros: 20, sortie: 2 };
function vitesseLimite(L, jeu){
  const pl = VITESSE[jeu === 'ats' ? 'ats' : 'ets2'], aff = Number(L && L.speedLimit) * 3.6;
  return aff > 1 && aff < pl ? { kmh: aff, cause: 'limitation' } : { kmh: pl, cause: 'poids lourd' };
}
function vitesseAvancer(v, L, jeu){
  v = Object.assign({ exces: false, gros: false, n: 0, nGros: 0, odo: null, kmExces: 0 }, v || {});
  const ev = [];
  if (!L || L.paused) return { v, evenements: ev };
  const kmh = kmhDe(L), lim = vitesseLimite(L, jeu), odo = Number(L.odometer);
  if (v.exces) v.kmExces += kmDepuis(v.odo, odo);
  if (Number.isFinite(odo)) v.odo = odo;
  const r = Math.round(lim.kmh);
  if (!v.exces && kmh > lim.kmh + VITESSE.tolerance) {
    v.exces = true; v.n++;
    ev.push({ niveau: 'infraction', type: 'exces', texte: `Excès de vitesse : ${Math.round(kmh)} km/h pour ${r} km/h${lim.cause === 'poids lourd' ? ' (limite poids lourd)' : ''}.` });
  } else if (v.exces && kmh < lim.kmh - VITESSE.sortie) { v.exces = false; v.gros = false; }
  if (v.exces && !v.gros && kmh > lim.kmh + VITESSE.gros) {
    v.gros = true; v.nGros++;
    ev.push({ niveau: 'infraction', type: 'grosExces', texte: `Gros excès de vitesse : plus de 20 km/h au-dessus de ${r} km/h.` });
  }
  return { v, evenements: ev };
}

/* ---------- Permis à points ---------- */
// 12 points. Amende du jeu : 1 à 4 points selon l'infraction ; gros excès de vitesse : 2 ; infraction de
// chronotachygraphe : 1. Un point rendu tous les 1 000 km sans infraction. À 0 : permis suspendu (affiché et
// signalé dans le débrief ; le jeu n'est jamais bloqué).
const PERMIS = { max: 12, kmRendu: 1000, grosExces: 2, chrono: 1 };
const PERMIS_AMENDES = { crash: 2, avoid_sleeping: 1, wrong_way: 4, speeding_camera: 1, no_lights: 1, red_signal: 4, speeding: 1,
  avoid_weighing: 2, illegal_trailer: 1, avoid_inspection: 2, illegal_border_crossing: 3, hard_shoulder_violation: 3,
  damaged_vehicle_usage: 1, generic: 1 };
const permisAmende = offence => PERMIS_AMENDES[offence] || 1;
function permisNeuf(){ return { points: PERMIS.max, kmSans: 0, odo: null, suspendu: false, retraits: [] }; }
/** retraits : [{ points, raison }] arrivés depuis le relevé précédent. */
function permisAvancer(p, retraits, odo){
  p = Object.assign(permisNeuf(), p || {}); p.retraits = (p.retraits || []).slice(-29);
  const ev = [];
  if (Number.isFinite(odo)) { p.kmSans += kmDepuis(p.odo, odo); p.odo = odo; }
  for (const r of retraits || []) {
    if (!(r && r.points > 0)) continue;
    p.points = Math.max(0, p.points - r.points); p.kmSans = 0; p.retraits.push({ points: r.points, raison: r.raison });
    ev.push({ niveau: 'infraction', texte: `Permis : ${r.points} point${r.points > 1 ? 's' : ''} en moins (${r.raison}). Il en reste ${p.points}.` });
  }
  if (p.kmSans >= PERMIS.kmRendu) {
    if (p.points < PERMIS.max) { p.points++; ev.push({ niveau: 'info', texte: `1 000 km sans infraction : un point rendu (${p.points} sur 12).` }); }
    p.kmSans = p.points < PERMIS.max ? p.kmSans - PERMIS.kmRendu : 0;
  }
  if (p.points === 0 && !p.suspendu) { p.suspendu = true; ev.push({ niveau: 'alerte', texte: 'Permis suspendu : il ne reste plus aucun point.', notif: { titre: 'Permis suspendu', cat: 'alerte' } }); }
  else if (p.points > 0 && p.suspendu) { p.suspendu = false; ev.push({ niveau: 'info', texte: 'Permis à nouveau valide.' }); }
  return { p, evenements: ev };
}
/** Amendes reçues depuis le relevé précédent, pour la mission en cours (sn.job, avec sa date de départ). */
function amendesNouvelles(a, job){
  a = Object.assign({ cle: null, n: 0 }, a || {});
  const items = job && Array.isArray(job.expenseItems) ? job.expenseItems.filter(i => i && i.type === 'amende') : [];
  const cle = job && job.started != null ? String(job.started) : null;
  if (cle !== a.cle) { a = { cle, n: 0 }; }
  const nouvelles = items.slice(a.n); a.n = items.length;
  return { a, nouvelles };
}

/* ---------- Surcharge ---------- */
// Masse totale estimée = cargaison (donnée par le jeu) + masse à vide estimée de l'ensemble.
// Masses à vide (constantes de l'appli, le jeu ne les donne pas) : ETS2 tracteur 7,5 t + semi-remorque 7 t ;
// ATS tracteur 18 000 lb + remorque 15 000 lb (≈ 15 t). Limites : 40 t (ETS2), 80 000 lb ≈ 36,3 t (ATS).
// Convoi exceptionnel (is.special.job) : autorisé, pas d'alerte.
const SURCHARGE = { ets2: { limite: 40000, vide: 14500 }, ats: { limite: 36287, vide: 14969 } };
function surchargeEtat(L, jeu){
  const j = L && L.job, masse = j && Number(j['cargo.mass']);
  if (!j || !(masse > 0) || L.trailerConnected === false) return null;
  const c = SURCHARGE[jeu === 'ats' ? 'ats' : 'ets2'], total = masse + c.vide, special = j['is.special.job'] === true;
  return { cargaison: masse, vide: c.vide, total, limite: c.limite, surcharge: total > c.limite && !special, special };
}
function surchargeAvancer(s, L, jeu){
  s = Object.assign({ cle: null }, s || {});
  const ev = [], e = surchargeEtat(L, jeu);
  const j = L && L.job, cle = j ? [j['source.city'], j['destination.city'], j.cargo, j['cargo.mass']].join('|') : null;
  if (e && e.surcharge && cle !== s.cle) {
    s.cle = cle;
    ev.push({ niveau: 'infraction', type: 'surcharge', texte: `Surcharge : environ ${(e.total / 1000).toLocaleString('fr-FR', { maximumFractionDigits: 1 })} t (estimé) pour ${(e.limite / 1000).toLocaleString('fr-FR', { maximumFractionDigits: 1 })} t autorisées.` });
  }
  return { s, etat: e, evenements: ev };
}

/* ---------- Entretien périodique (par camion) ---------- */
// Vidange tous les N km (100 000 par défaut), contrôle technique tous les N jours de jeu (365). Rappel 1 000 km
// ou 7 jours avant. Remise à zéro quand l'usure du moteur baisse nettement (passage au garage) ou par bouton.
const ENTRETIEN = { vidangeKm: 100000, controleJours: 365, rappelKm: 1000, rappelJours: 7 };
function entretienAvancer(e, L, r){
  r = Object.assign({}, ENTRETIEN, r || {});
  e = Object.assign({ odoVidange: null, tControle: null, usure: null, odo: null, t: null, vu: {} }, e || {}); e.vu = Object.assign({}, e.vu);
  const ev = [];
  if (!L || L.paused) return { e, evenements: ev };
  const odo = Number(L.odometer), t = Number(L.gameTime), usure = L.wear && Number(L.wear.engine);
  if (Number.isFinite(odo)) { if (e.odoVidange == null || odo < e.odoVidange) e.odoVidange = odo; e.odo = odo; }
  if (Number.isFinite(t)) { if (e.tControle == null || t < e.tControle) e.tControle = t; e.t = t; }
  if (Number.isFinite(usure)) {
    if (e.usure != null && usure < e.usure - 0.01) { e = entretienFait(e, 'tout'); ev.push({ niveau: 'info', texte: 'Camion réparé au garage : vidange et contrôle technique faits.' }); }
    e.usure = usure;
  }
  const s = entretienReste(e, r);
  const rappel = (cle, reste, seuil, txtAvant, txtRetard) => {
    if (reste == null) return;
    if (reste <= seuil && reste >= 0 && !e.vu[cle + '1']) { e.vu[cle + '1'] = true; ev.push({ niveau: 'alerte', texte: txtAvant }); }
    if (reste < 0 && !e.vu[cle + '2']) { e.vu[cle + '2'] = true; ev.push({ niveau: 'infraction', type: 'entretien', texte: txtRetard }); }
  };
  rappel('v', s.km, r.rappelKm, `Vidange à faire dans ${Math.max(0, Math.round(s.km)).toLocaleString('fr-FR')} km.`, 'Vidange en retard : passe au garage.');
  rappel('c', s.jours, r.rappelJours, `Contrôle technique à faire dans ${Math.max(0, Math.ceil(s.jours))} jour(s).`, 'Contrôle technique en retard : passe au garage.');
  return { e, evenements: ev };
}
function entretienReste(e, r){
  r = Object.assign({}, ENTRETIEN, r || {});
  const km = e && e.odo != null && e.odoVidange != null ? r.vidangeKm - (e.odo - e.odoVidange) : null;
  const jours = e && e.t != null && e.tControle != null ? r.controleJours - (e.t - e.tControle) / 1440 : null;
  return { km, jours, retard: (km != null && km < 0) || (jours != null && jours < 0) };
}
/** Vidange et/ou contrôle notés comme faits maintenant (quoi : 'vidange', 'controle' ou 'tout'). */
function entretienFait(e, quoi){
  e = Object.assign({ vu: {} }, e || {}); e.vu = Object.assign({}, e.vu);
  if (quoi !== 'controle') { e.odoVidange = e.odo; e.vu.v1 = e.vu.v2 = false; }
  if (quoi !== 'vidange') { e.tControle = e.t; e.vu.c1 = e.vu.c2 = false; }
  return e;
}

/* ---------- Pneus (par camion) ---------- */
// Un train de pneus de camion dure environ 150 000 km. État = le plus bas entre ce modèle au km et l'usure
// des roues donnée par le jeu (wear.wheels). Pneus neufs quand l'usure des roues baisse (réparation).
const PNEUS = { dureeKm: 150000, faible: 20 };
function pneusAvancer(p, L){
  p = Object.assign({ km: 100, odo: null, roues: null, sante: 100 }, p || {});
  const ev = [];
  if (!L || L.paused) return { p, evenements: ev };
  const roues = L.wear && Number(L.wear.wheels), odo = Number(L.odometer), avant = p.sante;
  if (Number.isFinite(roues)) {
    if (p.roues != null && roues < p.roues - 0.01) { p.km = 100; ev.push({ niveau: 'info', texte: 'Roues réparées : pneus neufs.' }); }
    p.roues = roues;
  }
  if (Number.isFinite(odo)) { p.km = Math.max(0, p.km - kmDepuis(p.odo, odo) * 100 / PNEUS.dureeKm); p.odo = odo; }
  p.sante = Math.max(0, Math.min(p.km, (1 - (p.roues || 0)) * 100));
  if (avant >= PNEUS.faible && p.sante < PNEUS.faible) ev.push({ niveau: 'alerte', texte: 'Pneus usés (moins de 20 %) : fais-les changer au garage.' });
  return { p, evenements: ev };
}

/* ---------- Carburant : réserve, panne sèche, litres ajoutés ---------- */
// Réserve : témoin du jeu (fuelWarning) ou moins de 10 % du réservoir. Panne sèche : moins de 0,5 L, camion
// arrêté. Litres ajoutés : hausse du niveau entre deux relevés (plein à la pompe), utilisée par l'économie.
const CARBURANT = { reserve: 0.10, finReserve: 0.20, sec: 0.5, plein: 0.2 };
function carburantAvancer(c, L){
  c = Object.assign({ fuel: null, reserve: false, sec: false }, c || {});
  const ev = []; let ajoutes = 0;
  const fuel = Number(L && L.fuel);
  if (!L || L.paused || !Number.isFinite(fuel)) return { c, evenements: ev, ajoutes };
  const cap = Number(L.truck && L.truck['fuel.capacity']), ratio = cap > 0 ? fuel / cap : null;
  const enReserve = L.fuelWarning === true || (ratio != null && ratio < CARBURANT.reserve);
  if (enReserve && !c.reserve) { c.reserve = true; ev.push({ niveau: 'alerte', texte: 'Réserve de carburant : fais le plein bientôt.', notif: { titre: 'Réserve de carburant', cat: 'carburant' } }); }
  else if (!enReserve && c.reserve && (ratio == null || ratio > CARBURANT.finReserve)) c.reserve = false;
  if (c.fuel != null) { const d = fuel - c.fuel; if (d > CARBURANT.plein && (cap > 0 ? d <= cap * 1.05 : d < 2000)) ajoutes = d; }
  if (fuel <= CARBURANT.sec && kmhDe(L) < 1 && !c.sec) { c.sec = true; ev.push({ niveau: 'infraction', type: 'panne', texte: 'Panne sèche : le camion s’est arrêté sans carburant.' }); }
  if (fuel > 5) c.sec = false;
  c.fuel = fuel;
  return { c, evenements: ev, ajoutes };
}
