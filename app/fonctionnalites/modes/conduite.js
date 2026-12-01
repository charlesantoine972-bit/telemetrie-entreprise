/* Éco-conduite, confort des passagers (car) et note du Mode réaliste. Fonctions pures, testées dans
   tests/modes.test.js. Accélération longitudinale tirée de accel (z pointe vers l'arrière du véhicule),
   ou de la force G lissée (sn.gforce) quand elle existe. */

const G_TERRE = 9.81;
const noteLettre = p => p >= 90 ? 'A' : p >= 75 ? 'B' : p >= 60 ? 'C' : p >= 40 ? 'D' : 'E';
/** Force G horizontale { lat, lon } : sn.gforce si présent, sinon tirée de accel (non lissée). */
function forceG(L, g){
  if (g && Number.isFinite(g.lat) && Number.isFinite(g.lon)) return { lat: g.lat, lon: g.lon };
  const a = L && Array.isArray(L.accel) && L.accel.length === 3 && L.accel.every(Number.isFinite) ? L.accel : null;
  return a ? { lat: a[0] / G_TERRE, lon: -a[2] / G_TERRE } : null;
}

/* ---------- Éco-conduite ---------- */
// Chaque relevé en roulant (plus de 5 km/h) reçoit une note sur 100 :
// régime au-dessus de 1 600 tr/min −30 ; accélération ou freinage brusque (0,2 g / 0,3 g) −40 ;
// vitesse qui varie de plus de 1,5 km/h entre deux relevés sans régulateur −10 ; régulateur engagé +10.
// Score de la mission = moyenne des relevés ; score « en direct » = moyenne glissante (environ 15 s).
const ECO = { rpmHaut: 1600, accel: 0.20, frein: 0.30, sortie: 0.10, lissage: 0.3, ecart: 1.5, direct: 0.015 };
const ECO_CONSEILS = {
  regime: 'Passe le rapport supérieur : le moteur tourne trop vite.',
  frein: 'Anticipe : lève le pied plus tôt et freine en douceur.',
  accel: 'Accélère plus doucement.',
  vitesse: 'Garde une vitesse stable, ou mets le régulateur.'
};
function ecoNeuf(){ return { somme: 0, n: 0, direct: 100, lon: 0, vitesse: null, arme: true, freinages: 0, accelerations: 0, conseil: null }; }
function ecoAvancer(e, L, g){
  e = Object.assign(ecoNeuf(), e || {});
  if (!L || L.paused) return { e, note: null };
  const kmh = Math.abs(Number(L.speed) || 0) * 3.6;
  if (kmh < 5) { e.vitesse = kmh; return { e, note: null }; }
  const f = forceG(L, g);
  if (f) e.lon += (f.lon - e.lon) * (g ? 1 : ECO.lissage);
  let s = 100, souci = null;
  const rpm = Number(L.rpm), cruise = Number(L.cruise) > 0;
  if (rpm > ECO.rpmHaut) { s -= 30; souci = 'regime'; }
  if (e.lon <= -ECO.frein || e.lon >= ECO.accel) {
    s -= 40; souci = e.lon < 0 ? 'frein' : 'accel';
    if (e.arme) { e.arme = false; if (e.lon < 0) e.freinages++; else e.accelerations++; }
  } else if (Math.abs(e.lon) < ECO.sortie) e.arme = true;
  if (!cruise && e.vitesse != null && Math.abs(kmh - e.vitesse) > ECO.ecart) { s -= 10; souci = souci || 'vitesse'; }
  if (cruise) s += 10;
  s = Math.max(0, Math.min(100, s));
  e.vitesse = kmh; e.somme += s; e.n++;
  e.direct += (s - e.direct) * ECO.direct;
  if (souci) e.conseil = souci;
  else if (e.direct >= 85) e.conseil = null;
  return { e, note: s, souci };
}
const ecoScore = e => e && e.n ? Math.round(e.somme / e.n) : null;

/* ---------- Confort des passagers (services en car) ---------- */
// Freinage, accélération ou virage brusque (au-delà de 0,25 g) : −3 points chacun, sur 100.
const CONFORT = { lon: 0.25, lat: 0.25, sortie: 0.12, penalite: 3 };
function confortNeuf(){ return { freinages: 0, virages: 0, accelerations: 0, armeLon: true, armeLat: true }; }
function confortAvancer(c, L, g){
  c = Object.assign(confortNeuf(), c || {});
  const ev = [];
  if (!L || L.paused || Math.abs(Number(L.speed) || 0) * 3.6 < 3) return { c, evenements: ev };
  const f = forceG(L, g); if (!f) return { c, evenements: ev };
  if (c.armeLon && Math.abs(f.lon) >= CONFORT.lon) {
    c.armeLon = false;
    if (f.lon < 0) { c.freinages++; ev.push({ niveau: 'alerte', texte: 'Freinage brusque : les passagers sont secoués.' }); }
    else { c.accelerations++; ev.push({ niveau: 'alerte', texte: 'Démarrage brusque : accélère plus doucement.' }); }
  } else if (Math.abs(f.lon) < CONFORT.sortie) c.armeLon = true;
  if (c.armeLat && Math.abs(f.lat) >= CONFORT.lat) { c.armeLat = false; c.virages++; ev.push({ niveau: 'alerte', texte: 'Virage trop rapide : ralentis avant de tourner.' }); }
  else if (Math.abs(f.lat) < CONFORT.sortie) c.armeLat = true;
  return { c, evenements: ev };
}
function confortScore(c){
  if (!c) return null;
  const n = (c.freinages || 0) + (c.virages || 0) + (c.accelerations || 0);
  return Math.max(0, 100 - n * CONFORT.penalite);
}

/* ---------- Note du Mode réaliste d'une mission ---------- */
// Excès de vitesse −5 (gros excès −10), infraction de chronotachygraphe −10, surcharge −10, entretien en
// retard −10, panne sèche −15 ; sur 100, lettre de A à E comme la note de conduite.
function noteRealiste(r){
  if (!r) return null;
  let points = 100; const raisons = [];
  const retire = (n, max, unite, texte) => { if (n > 0) { const p = Math.min(max, n * unite); points -= p; raisons.push(`${texte} (−${p})`); } };
  retire(r.exces || 0, 30, 5, `${r.exces || 0} excès de vitesse`);
  retire(r.grosExces || 0, 20, 5, `dont ${r.grosExces || 0} gros excès`);
  retire(r.chrono || 0, 30, 10, `${r.chrono || 0} infraction${r.chrono > 1 ? 's' : ''} au chronotachygraphe`);
  if (r.surcharge) { points -= 10; raisons.push('Surcharge (−10)'); }
  if (r.entretien) { points -= 10; raisons.push('Entretien en retard (−10)'); }
  if (r.panne) { points -= 15; raisons.push('Panne sèche (−15)'); }
  points = Math.max(0, points);
  if (!raisons.length) raisons.push('Règles respectées : aucun excès, aucune infraction.');
  return { points, note: noteLettre(points), raisons };
}
