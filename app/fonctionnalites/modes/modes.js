/* Modes de jeu (menu, groupe « Général ») : réglages, blocages du Mode réaliste et suivi en direct.
   - Réglage par jeu (ETS2 / ATS), gardé dans l'appli (store « modes.<jeu> ») ; rien n'est écrit dans le jeu.
   - Mode réaliste : masque tout l'espace Éditeur de partie (Carrière, Camions, Remorques, Coach Tools) ; les cadenas
     (Réparer, Carburant, Argent, XP, Compétences : verrouRealiste, outils.js) restent en sécurité ; ajoute les règles de
     chrono.js, regles.js, economie.js.
     Rien de tout cela n'est calculé quand le Mode réaliste est désactivé.
   - Éco-conduite, confort des passagers, annonces vocales, carrière : cartes séparées (page.js).
   Calculs : fonctions pures (chrono.js, regles.js, conduite.js, economie.js), testées dans tests/modes.test.js. */

const MODES_DEFAUT = {
  realiste: false, chrono: true, batterie: true, vitesse: true, permis: true, surcharge: true, entretien: true, pneus: true, panne: true, economie: true,
  vidangeKm: 100000, controleJours: 365, prixLitre: null, salaireHeure: null, coutKm: null,
  eco: false, confort: false, carriere: false, charges: { credit: 0, garages: 0, salaires: 0 }
};
const jeuModes = g => (g || (typeof activeGame !== 'undefined' && activeGame) || 'ets2') === 'ats' ? 'ats' : 'ets2';
function modesDe(g){ return Object.assign({}, MODES_DEFAUT, store.get('modes.' + jeuModes(g), {})); }
function modeRealiste(g){ return !!modesDe(g).realiste; }
function changerModes(patch, g){ const m = Object.assign(modesDe(g), patch); store.set('modes.' + jeuModes(g), m); if (typeof majMenuRealiste === 'function' && typeof document !== 'undefined') majMenuRealiste(); return m; }

/* ---------- Ce que le Mode réaliste bloque dans l'Éditeur de partie (cadenas de sécurité, refus à l'envoi) ---------- */
const VERROUS_REALISTE = { truckRepair: 'Réparer', trailerRepair: 'Réparer', busRepair: 'Réparer', repairAll: 'Réparer',
  truckFuel: 'Carburant', busFuel: 'Carburant', refuelAll: 'Carburant', money: 'Argent', xp: 'XP', busXp: 'XP', coachXp: 'XP',
  skills: 'Compétences', coachSkills: 'Compétences' };
const MODE_REALISTE_BLOQUE = ['Réparer', 'Carburant', 'Argent', 'XP', 'Compétences'];
/** Nom de l'outil bloqué (« Réparer »…) si le Mode réaliste est actif pour ce jeu (par défaut : jeu actif), sinon null. */
function verrouRealiste(cle, g){ return modeRealiste(g) && VERROUS_REALISTE[cle] ? VERROUS_REALISTE[cle] : null; }
/** Clés d'une modification refusées par le Mode réaliste. */
function clesBloquees(e, g){ return Object.keys(e || {}).filter(k => verrouRealiste(k, g)); }
const RAISON_REALISTE = 'Bloqué par le Mode réaliste : en vrai, il faut passer au garage, à la pompe ou rouler pour gagner argent, XP et compétences.';
const lienModes = () => '<button type="button" class="linkbtn" data-gopage="modes">Modes de jeu</button>';

/* Espace Éditeur de partie (pages EDITEUR_VIEWS, commun/navigation.js) masqué en entier quand le Mode réaliste est actif
   pour le jeu du profil choisi (jeuAtelier, outils.js) : entrée retirée de la liste des espaces, et retour à Santé de la partie → Sauvegardes. */
const pagesEditeur = () => typeof EDITEUR_VIEWS !== 'undefined' ? EDITEUR_VIEWS : [];
const jeuOutils = () => typeof jeuAtelier === 'function' ? jeuAtelier() : undefined;
function editeurMasque(){ return modeRealiste(jeuOutils()); }
function pageMasqueeRealiste(view){ return pagesEditeur().includes(view) && editeurMasque(); }
/** Met l'entrée Éditeur de partie de la liste des espaces à jour ; renvoie true si la page ouverte a été remplacée par Sauvegardes. */
function majMenuRealiste(){
  const on = editeurMasque();
  const t = document.getElementById('sideBtnEditeur');
  if (t) t.classList.toggle('hidden', on || (typeof outilsAffiches !== 'undefined' && !outilsAffiches));
  if (on && typeof state !== 'undefined' && (state.side === 'editeur' || pagesEditeur().includes(state.view))) {
    go('at-saves');
    announce('Mode réaliste actif : l’espace Éditeur de partie est masqué. Retour à Santé de la partie, page Sauvegardes.');
    return true;
  }
  return false;
}

/* ---------- Annonces (lecteur d'écran, voix, notifications) ---------- */
// Voix : moteur des Paramètres → Audio (tchDire) ; sinon synthèse vocale du système. Interrupteur partagé : store « audio.annonces ».
const annoncesActives = () => !!store.get('audio.annonces', false);
function modesDire(texte){
  if (!annoncesActives() || !texte) return;
  if (typeof tchDire === 'function') { tchDire(texte); return; }
  try { if (typeof speechSynthesis !== 'undefined' && typeof SpeechSynthesisUtterance !== 'undefined') { const u = new SpeechSynthesisUtterance(texte); u.lang = 'fr-FR'; speechSynthesis.speak(u); } } catch { /* pas de voix */ }
}
const modesNotifier = (titre, texte, cat) => typeof tchNotifier === 'function' && tchNotifier(titre, texte, cat);
let modesDernierMsg = { texte: '', a: 0 };
function modesSignaler(evs){
  for (const x of evs) if (x.notif) modesNotifier(x.notif.titre, x.texte, x.notif.cat);
  const fort = evs.filter(x => x.niveau !== 'info').pop() || evs[evs.length - 1];
  if (!fort) return;
  const maintenant = Date.now();
  if (fort.texte === modesDernierMsg.texte && maintenant - modesDernierMsg.a < 30000) return;
  modesDernierMsg = { texte: fort.texte, a: maintenant };
  announce(fort.texte);
  if (fort.niveau !== 'info') modesDire(fort.texte);
}

/* ---------- Missions : ce que les modes ont noté pendant chaque mission (débrief, rentabilité) ---------- */
// Rangé par date de départ de la mission (sn.job.started, gardé dans la mission terminée : sn.jobs[].started).
let modesRec = null, modesRecSauve = 0;
function modesMission(j){ if (!j || j.started == null) return null; return (store.get('modes.missions', {}) || {})[String(j.started)] || null; }
function modesRecDe(job, g){
  const cle = String(job.started);
  if (!modesRec || modesRec.cle !== cle) modesRec = Object.assign({ cle, jeu: g, car: job.missionType === 'bus', realiste: false, exces: 0, grosExces: 0, chrono: 0,
    surcharge: false, entretien: false, panne: false, suspendu: false, eco: null, confort: null, couts: null }, modesMission(job) || {}, { cle });
  return modesRec;
}
function modesRecSauver(force){
  if (!modesRec || (!force && Date.now() - modesRecSauve < 2000)) return;
  modesRecSauve = Date.now();
  const tout = store.get('modes.missions', {}) || {};
  tout[modesRec.cle] = modesRec;
  const cles = Object.keys(tout).sort((a, b) => Number(a) - Number(b));
  for (const k of cles.slice(0, Math.max(0, cles.length - 100))) delete tout[k];
  store.set('modes.missions', tout);
}
const modesJobs = () => (typeof frJournalCache !== 'undefined' && frJournalCache && Array.isArray(frJournalCache.jobs) && frJournalCache.jobs.length ? frJournalCache.jobs : (modesDernierSn && modesDernierSn.jobs) || []);

/* ---------- Suivi en direct (appelé à chaque relevé, voir demarrage.js) ---------- */
const cleCamion = L => L && L.truck ? String((L.truck.brand || '') + ' ' + (L.truck.name || L.truck.id || '')).trim() : '';
let modesDernierSn = null, modesFinVue = null;
/* Annonces vocales des arrêts du car : « Prochain arrêt : Madrid », « Terminus : Brest » (carte Annonces vocales).
   Le nom vient du jeu (sn.coach.nextStop). Annoncé une seule fois à chaque changement d'arrêt. */
let modesArretAnnonce = null;
function annonceArret(coach){
  if (!coach || !coach.inService || !coach.nextStop) { if (!coach || !coach.inService) modesArretAnnonce = null; return null; }
  const cle = coach.lineNumber + '|' + coach.nextStop;
  if (cle === modesArretAnnonce) return null;
  modesArretAnnonce = cle;
  const st = coach.stage || {}, terminus = Number(st.count) > 0 && Number(st.current) >= Number(st.count);
  return (terminus ? 'Terminus : ' : 'Prochain arrêt : ') + coach.nextStop + '.';
}
function modesTick(sn){
  if (!sn || !sn.connected || !sn.live) return;
  const arret = annonceArret(sn.coach); if (arret) modesDire(arret);
  modesDernierSn = sn;
  const L = sn.live, g = jeuModes(L.game === 'ats' ? 'ats' : 'ets2'), m = modesDe(g);
  const actif = m.realiste || m.eco || m.confort || m.carriere;
  if (!actif) return;
  const job = sn.job && sn.job.started != null ? sn.job : null, rec = job ? modesRecDe(job, g) : null;
  const suivi = store.get('modes.suivi.' + g, {}) || {}, evs = [];
  if (m.realiste) evs.push(...realisteTick(sn, g, m, rec, suivi));
  if (m.eco) {
    const avant = Object.assign(ecoNeuf(), suivi.eco || {}), r = ecoAvancer(avant, L, sn.gforce); suivi.eco = r.e;
    if (rec && r.note != null) {
      const e = rec.eco || { somme: 0, n: 0, freinages: 0, accelerations: 0 };
      e.somme += r.note; e.n++; e.freinages += r.e.freinages - avant.freinages; e.accelerations += r.e.accelerations - avant.accelerations;
      rec.eco = e;
    }
  }
  const enCar = !!(L.busJob || (job && job.missionType === 'bus'));
  if (m.confort && enCar) {
    const cle = job ? String(job.started) : 'car';
    if (!suivi.confort || suivi.confort.cle !== cle) suivi.confort = Object.assign(confortNeuf(), { cle });
    const r = confortAvancer(suivi.confort, L, sn.gforce); suivi.confort = r.c; evs.push(...r.evenements);
    if (rec) rec.confort = { freinages: r.c.freinages, virages: r.c.virages, accelerations: r.c.accelerations };
  }
  store.set('modes.suivi.' + g, suivi);
  modesFinDeMission(sn, m);
  if (rec) modesRecSauver(evs.length > 0);
  modesSignaler(evs);
  if (typeof state !== 'undefined' && state.view === 'modes' && typeof renderModesSuivi === 'function') renderModesSuivi();
}
/** Règles du Mode réaliste pour un relevé (mises à jour du suivi et de la mission en cours). */
function realisteTick(sn, g, m, rec, suivi){
  const L = sn.live, evs = [], retraits = [], k = cleCamion(L);
  if (rec) rec.realiste = true;
  if (m.chrono) {
    const r = chronoAvancer(store.get('chrono.' + g, null), L); store.set('chrono.' + g, r.e); evs.push(...r.evenements);
    const n = r.evenements.filter(x => x.type === 'chrono').length;
    if (n) { if (rec) rec.chrono += n; for (let i = 0; i < n; i++) retraits.push({ points: PERMIS.chrono, raison: 'chronotachygraphe' }); }
  }
  const parCamion = (cle, fn) => { if (!k) return; const toutes = store.get(cle + '.' + g, {}) || {}; toutes[k] = fn(toutes[k]); store.set(cle + '.' + g, toutes); };
  if (m.batterie) parCamion('batterie', b => { const r = batterieAvancer(b, L); evs.push(...r.evenements); return r.b; });
  if (m.vitesse) {
    const r = vitesseAvancer(suivi.vitesse, L, g); suivi.vitesse = r.v; evs.push(...r.evenements);
    for (const x of r.evenements) {
      if (x.type === 'exces' && rec) rec.exces++;
      if (x.type === 'grosExces') { if (rec) rec.grosExces++; retraits.push({ points: PERMIS.grosExces, raison: 'gros excès de vitesse' }); }
    }
  }
  if (m.permis) {
    const a = amendesNouvelles(suivi.amendes, sn.job); suivi.amendes = a.a;
    for (const i of a.nouvelles) retraits.push({ points: permisAmende(i.offence), raison: 'amende : ' + ((typeof DEP_INFRACTIONS !== 'undefined' && DEP_INFRACTIONS[i.offence]) || 'infraction').toLowerCase() });
    const r = permisAvancer(suivi.permis, retraits, Number(L.odometer)); suivi.permis = r.p; evs.push(...r.evenements);
    if (r.p.suspendu && rec) rec.suspendu = true;
  }
  if (m.surcharge) { const r = surchargeAvancer(suivi.surcharge, L, g); suivi.surcharge = r.s; evs.push(...r.evenements); if (r.evenements.length && rec) rec.surcharge = true; }
  if (m.entretien) parCamion('entretien', e => {
    const r = entretienAvancer(e, L, { vidangeKm: Number(m.vidangeKm) || ENTRETIEN.vidangeKm, controleJours: Number(m.controleJours) || ENTRETIEN.controleJours });
    evs.push(...r.evenements);
    if (rec && entretienReste(r.e, { vidangeKm: Number(m.vidangeKm) || ENTRETIEN.vidangeKm, controleJours: Number(m.controleJours) || ENTRETIEN.controleJours }).retard) rec.entretien = true;
    return r.e;
  });
  if (m.pneus) parCamion('pneus', p => { const r = pneusAvancer(p, L); evs.push(...r.evenements); return r.p; });
  let litres = 0;
  if (m.panne || m.economie) {
    const r = carburantAvancer(suivi.carburant, L); suivi.carburant = r.c; litres = r.ajoutes;
    if (m.panne) { evs.push(...r.evenements); if (r.evenements.some(x => x.type === 'panne') && rec) rec.panne = true; }
  }
  if (m.economie) {
    const r = coutsAvancer(suivi.couts, L, litres, economieReglages(m, g)); suivi.couts = r.s;
    if (coutsTotal(r.d) > 0) {
      if (rec) rec.couts = coutsAjouter(rec.couts, r.d);
      const cm = 'modes.couts.' + g + '.' + moisCle(); store.set(cm, coutsAjouter(store.get(cm, null), r.d));
    }
  }
  return evs;
}
/* Fin de mission : la mission est gardée avec ses notes, et la livraison est signalée (notification, voix). */
function modesFinDeMission(sn, m){
  if (!Array.isArray(sn.jobs)) return;
  const j = sn.jobs[0] || null, fin = j ? j.ended : 0;
  if (modesFinVue === null) { modesFinVue = fin; return; }   // au démarrage : rien
  if (fin === modesFinVue || !j) return;
  modesFinVue = fin;
  if (modesRec && String(j.started) === modesRec.cle) modesRecSauver(true);
  if (j.status !== 'livrée') return;
  const r = modesMission(j), bouts = [];
  if (r && r.realiste) { const n = noteRealiste(r); bouts.push(`Mode réaliste ${n.note}`); }
  if (r && r.eco && r.eco.n) bouts.push(`éco-conduite ${noteLettre(ecoScore(r.eco))}`);
  if (r && r.car && r.confort) bouts.push(`confort ${noteLettre(confortScore(r.confort))}`);
  const texte = `${j.from || '—'} → ${j.to || '—'}${bouts.length ? ' · ' + bouts.join(', ') : ''}.`;
  modesNotifier('Mission livrée', texte, 'livraison');
  modesDire('Mission livrée. ' + texte.replace('→', 'vers'));
}
