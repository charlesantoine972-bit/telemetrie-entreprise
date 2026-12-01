/* Chronotachygraphe complet du Mode réaliste (règlement européen 561/2006, en temps du jeu, en minutes).
   - Conduite continue : 4 h 30 au plus, puis 45 min de pause (ou 15 min, puis 30 min plus tard : pause fractionnée).
   - Conduite du jour : 9 h, ou 10 h deux fois par semaine.
   - Semaine : 56 h. Deux semaines de suite : 90 h.
   - Repos journalier : 11 h (9 h « réduit », 3 fois au plus entre deux repos hebdomadaires),
     commencé au plus tard 13 h après la fin du repos précédent (15 h tant qu'un repos réduit est possible).
   - Repos hebdomadaire : 45 h, commencé au plus tard 6 jours (144 h) après le précédent.
   Alerte 15 min avant chaque limite ; chaque dépassement est noté (infractions).
   Fonction pure (aucun accès à l'interface) : testée dans tests/modes.test.js. */

const CHRONO = {
  continu: 270, pause: 45, pause1: 15, pause2: 30,
  jour: 540, jourLong: 600, longsParSemaine: 2,
  semaine: 3360, deuxSemaines: 5400,
  reposJour: 660, reposReduit: 540, reduitsMax: 3, amplitude: 13 * 60, amplitudeReduite: 15 * 60,
  reposHebdo: 2700, delaiHebdo: 144 * 60,
  alerte: 15, roule: 2, saut: 7 * 1440
};
const CHRONO_TEXTES = {
  continu: 'plus de 4 h 30 de conduite sans pause de 45 min',
  jour: 'durée de conduite du jour dépassée',
  semaine: 'plus de 56 h de conduite dans la semaine',
  deuxSemaines: 'plus de 90 h de conduite sur deux semaines',
  reposJour: 'repos journalier pas pris à temps',
  reduits: 'plus de 3 repos journaliers réduits',
  reposHebdo: 'repos hebdomadaire de 45 h pas pris à temps'
};
function chronoNeuf(){
  return { t: null, continu: 0, jour: 0, pause: 0, fraction: false, semaine: 0, semainePrec: 0, numSemaine: null,
    longs: 0, jourLong: false, reduits: 0, repos: 0, hebdo: false, amplitude: 0, depuisHebdo: 0, infractions: [], vu: {} };
}
const hm = m => { m = Math.max(0, Math.round(m)); return Math.floor(m / 60) + ' h ' + String(m % 60).padStart(2, '0'); };
/** Limite de conduite du jour : 10 h si la journée a été prolongée, sinon 9 h. */
const chronoLimiteJour = e => e.jourLong ? CHRONO.jourLong : CHRONO.jour;

/** Avance le chronotachygraphe d'un relevé de télémétrie. Renvoie { e, evenements: [{ niveau, texte, notif? }] }. */
function chronoAvancer(e, L){
  e = Object.assign(chronoNeuf(), e || {}); e.vu = Object.assign({}, e.vu); e.infractions = (e.infractions || []).slice(-49);
  const ev = [];
  const t = L && Number(L.gameTime);
  if (!L || L.paused || !Number.isFinite(t)) return { e, evenements: ev };
  if (e.t == null) { e.t = t; e.numSemaine = Math.floor(t / 10080); return { e, evenements: ev }; }
  const dt = t - e.t; e.t = t;
  if (dt < 0 || dt > CHRONO.saut) {   // autre sauvegarde chargée : on repart de zéro, infractions gardées
    const inf = e.infractions; e = Object.assign(chronoNeuf(), { t, numSemaine: Math.floor(t / 10080), infractions: inf }); return { e, evenements: ev };
  }
  if (!dt) return { e, evenements: ev };
  const info = texte => ev.push({ niveau: 'info', texte });
  // Nouvelle semaine du jeu : la semaine passée devient « semaine précédente », journées de 10 h à nouveau possibles
  const num = Math.floor(t / 10080);
  if (e.numSemaine == null) e.numSemaine = num;
  if (num !== e.numSemaine) {
    e.semainePrec = num === e.numSemaine + 1 ? e.semaine : 0; e.semaine = 0; e.longs = 0; e.numSemaine = num;
    e.vu.s1 = e.vu.s2 = e.vu.d1 = e.vu.d2 = false;
  }
  const roule = Math.abs(Number(L.speed) || 0) * 3.6 > CHRONO.roule;
  const raz = () => { Object.assign(e, { jour: 0, jourLong: false, amplitude: 0, continu: 0, fraction: false }); ['c1', 'c2', 'j1', 'j2', 'r1', 'r2'].forEach(k => { e.vu[k] = false; }); };
  if (roule) {
    const d = Math.min(dt, 30);
    if (e.pause >= CHRONO.pause1 && e.continu > 0) e.fraction = true;   // 1re partie d'une pause fractionnée (15 min)
    if (e.repos) e.amplitude = 0;                                       // la journée commence à la fin du repos
    if (e.hebdo) e.depuisHebdo = 0;
    e.repos = 0; e.hebdo = false;
    e.continu += d; e.jour += d; e.semaine += d; e.pause = 0;
    e.amplitude += d; e.depuisHebdo += d;
  } else {
    e.pause += dt; e.amplitude += dt; e.depuisHebdo += dt;
    if (e.continu && (e.pause >= CHRONO.pause || (e.fraction && e.pause >= CHRONO.pause2))) {
      info(e.pause >= CHRONO.pause ? 'Pause de 45 min faite : 4 h 30 de conduite à nouveau possibles.' : 'Pause fractionnée faite (15 min + 30 min) : 4 h 30 de conduite à nouveau possibles.');
      e.continu = 0; e.fraction = false; e.vu.c1 = e.vu.c2 = false;
    }
    if (e.pause >= CHRONO.reposReduit && !e.repos) {          // 9 h : repos réduit (devient normal à 11 h)
      e.repos = 1; e.reduits++; raz();
      info('Repos journalier de 9 h fait : nouvelle journée de conduite (repos réduit si tu repars avant 11 h).');
      if (e.reduits > CHRONO.reduitsMax) chronoNoter(e, ev, 'reduits', t, e.reduits);
    }
    if (e.pause >= CHRONO.reposJour && e.repos === 1) {
      e.repos = 2; e.reduits = Math.max(0, e.reduits - 1);
      info('Repos journalier normal (11 h) fait.');
    }
    if (e.pause >= CHRONO.reposHebdo && !e.hebdo) {
      e.hebdo = true; e.reduits = 0; e.vu.h1 = e.vu.h2 = false;
      info('Repos hebdomadaire de 45 h fait.');
    }
  }
  // Journée prolongée à 10 h (deux fois par semaine)
  if (e.jour > CHRONO.jour && !e.jourLong && e.longs < CHRONO.longsParSemaine) {
    e.jourLong = true; e.longs++; e.vu.j1 = e.vu.j2 = false;
    info(`Journée prolongée à 10 h (${e.longs} sur 2 cette semaine).`);
  }
  const lim = (cle, type, valeur, max, alerte) => {
    if (valeur >= max - CHRONO.alerte && valeur <= max && !e.vu[cle + '1']) { e.vu[cle + '1'] = true; ev.push(alerte); }
    if (valeur > max && !e.vu[cle + '2']) { e.vu[cle + '2'] = true; chronoNoter(e, ev, type, t, valeur); }
  };
  lim('c', 'continu', e.continu, CHRONO.continu, { niveau: 'alerte', texte: 'Pause obligatoire dans 15 min (4 h 30 de conduite continue).', notif: { titre: 'Pause obligatoire', cat: 'pause' } });
  const lj = chronoLimiteJour(e);
  lim('j', 'jour', e.jour, lj, { niveau: 'alerte', texte: `Fin de la journée de conduite dans 15 min (${lj / 60} h).`, notif: { titre: 'Fin de journée', cat: 'pause' } });
  lim('s', 'semaine', e.semaine, CHRONO.semaine, { niveau: 'alerte', texte: 'Plus que 15 min de conduite cette semaine (56 h).' });
  lim('d', 'deuxSemaines', e.semaine + e.semainePrec, CHRONO.deuxSemaines, { niveau: 'alerte', texte: 'Plus que 15 min de conduite sur deux semaines (90 h).' });
  // Repos à commencer à temps : contrôlé seulement en roulant (un repos commencé avant l'heure n'est pas une faute)
  if (roule) {
    const maxAmp = e.reduits < CHRONO.reduitsMax ? CHRONO.amplitudeReduite : CHRONO.amplitude;
    if (e.amplitude >= maxAmp - CHRONO.alerte && !e.vu.r1) { e.vu.r1 = true; ev.push({ niveau: 'alerte', texte: 'Repos journalier à commencer dans 15 min.', notif: { titre: 'Repos journalier', cat: 'pause' } }); }
    if (e.amplitude > maxAmp && !e.vu.r2) { e.vu.r2 = true; chronoNoter(e, ev, 'reposJour', t, e.amplitude); }
    if (e.depuisHebdo >= CHRONO.delaiHebdo - CHRONO.alerte && !e.vu.h1) { e.vu.h1 = true; ev.push({ niveau: 'alerte', texte: 'Repos hebdomadaire de 45 h à commencer dans 15 min.', notif: { titre: 'Repos hebdomadaire', cat: 'pause' } }); }
    if (e.depuisHebdo > CHRONO.delaiHebdo && !e.vu.h2) { e.vu.h2 = true; chronoNoter(e, ev, 'reposHebdo', t, e.depuisHebdo); }
  }
  return { e, evenements: ev };
}
function chronoNoter(e, ev, type, t, minutes){
  e.infractions.push({ type, t, minutes: Math.round(minutes) });
  ev.push({ niveau: 'infraction', type: 'chrono', texte: 'Infraction : ' + CHRONO_TEXTES[type] + '.' });
}
