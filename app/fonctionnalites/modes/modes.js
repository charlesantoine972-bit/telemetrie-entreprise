/* Modes de jeu (menu « En jeu ») : le Mode réaliste et ses premières règles.
   - Réglage par jeu (ETS2 / ATS), gardé dans l'appli (store « modes.<jeu> ») ; rien n'est écrit dans le jeu.
   - Bloque (Truck & Coach Tools) : Réparer, Carburant, Argent, XP, Compétences (voir verrouRealiste, outils.js).
   - Ajoute : chronotachygraphe (conduite continue, journée, pauses, infractions) et usure de la batterie
     (modèle de l'appli : le jeu n'en a pas ; remise à neuf à chaque réparation du moteur).
   Les calculs (chronoAvancer, batterieAvancer) sont des fonctions pures, testées dans tools/verify.test.js. */

const MODES_DEFAUT = { realiste: false, chrono: true, batterie: true };
const jeuModes = g => (g || (typeof activeGame !== 'undefined' && activeGame) || 'ets2') === 'ats' ? 'ats' : 'ets2';
function modesDe(g){ return Object.assign({}, MODES_DEFAUT, store.get('modes.' + jeuModes(g), {})); }
function modeRealiste(g){ return !!modesDe(g).realiste; }
function changerModes(patch, g){ const m = Object.assign(modesDe(g), patch); store.set('modes.' + jeuModes(g), m); return m; }

/* ---------- Ce que le Mode réaliste bloque dans Truck & Coach Tools ---------- */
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

/* ---------- Chronotachygraphe (règles simplifiées du règlement européen 561/2006, en temps du jeu) ---------- */
const CHRONO = { continu: 270, alerteContinu: 255, pause: 45, jour: 540, alerteJour: 525, repos: 540, roule: 2 };
function chronoNeuf(){ return { t: null, continu: 0, jour: 0, pause: 0, infractions: [], vu: {} }; }
const hm = m => { m = Math.max(0, Math.round(m)); return Math.floor(m / 60) + ' h ' + String(m % 60).padStart(2, '0'); };
/** Avance le chronotachygraphe d'un relevé de télémétrie. Renvoie { e, evenements: [{ niveau, texte }] }. */
function chronoAvancer(e, L){
  e = Object.assign(chronoNeuf(), e || {}); e.vu = Object.assign({}, e.vu); e.infractions = (e.infractions || []).slice(-49);
  const ev = [];
  const t = L && Number(L.gameTime);
  if (!L || L.paused || !Number.isFinite(t)) return { e, evenements: ev };
  if (e.t == null) { e.t = t; return { e, evenements: ev }; }
  const dt = t - e.t; e.t = t;
  if (dt < 0 || dt > 7 * 1440) { const inf = e.infractions; e = Object.assign(chronoNeuf(), { t, infractions: inf }); return { e, evenements: ev }; } // autre sauvegarde chargée
  if (!dt) return { e, evenements: ev };
  const roule = Math.abs(Number(L.speed) || 0) * 3.6 > CHRONO.roule;
  if (roule) {
    e.continu += Math.min(dt, 30); e.jour += Math.min(dt, 30); e.pause = 0;
  } else {
    e.pause += dt;
    if (e.pause >= CHRONO.pause && e.continu) { e.continu = 0; e.vu.c1 = e.vu.c2 = false; ev.push({ niveau: 'info', texte: 'Pause de 45 min faite : 4 h 30 de conduite à nouveau possibles.' }); }
    if (e.pause >= CHRONO.repos && e.jour) { e.jour = 0; e.vu.j1 = e.vu.j2 = false; ev.push({ niveau: 'info', texte: 'Repos journalier fait : nouvelle journée de conduite.' }); }
  }
  const noter = (type, texte) => { e.infractions.push({ type, t, minutes: Math.round(type === 'continu' ? e.continu : e.jour) }); ev.push({ niveau: 'infraction', texte }); };
  if (e.continu >= CHRONO.alerteContinu && !e.vu.c1) { e.vu.c1 = true; ev.push({ niveau: 'alerte', texte: 'Pause obligatoire dans 15 min (4 h 30 de conduite continue).' }); }
  if (e.continu > CHRONO.continu && !e.vu.c2) { e.vu.c2 = true; noter('continu', 'Infraction : plus de 4 h 30 de conduite sans pause de 45 min.'); }
  if (e.jour >= CHRONO.alerteJour && !e.vu.j1) { e.vu.j1 = true; ev.push({ niveau: 'alerte', texte: 'Fin de la journée de conduite dans 15 min (9 h).' }); }
  if (e.jour > CHRONO.jour && !e.vu.j2) { e.vu.j2 = true; noter('jour', 'Infraction : plus de 9 h de conduite dans la journée.'); }
  return { e, evenements: ev };
}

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
  if (Number.isFinite(odo)) {
    const d = b.odo == null ? 0 : odo - b.odo;
    if (d > 0 && d < 50) b.sante -= d * BATTERIE.parKm;   // saut (téléportation, autre camion) : ignoré
    b.odo = odo;
  }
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

/* ---------- Suivi en direct (appelé à chaque relevé, voir demarrage.js) ---------- */
const cleCamion = L => L && L.truck ? String((L.truck.brand || '') + ' ' + (L.truck.name || L.truck.id || '')).trim() : '';
let modesDernierMsg = '';
function modesTick(sn){
  if (!sn || !sn.connected || !sn.live) return;
  const L = sn.live, g = jeuModes(L.game === 'ats' ? 'ats' : 'ets2'), m = modesDe(g);
  if (!m.realiste) return;
  const evs = [];
  if (m.chrono) { const r = chronoAvancer(store.get('chrono.' + g, null), L); store.set('chrono.' + g, r.e); evs.push(...r.evenements); }
  const k = cleCamion(L);
  if (m.batterie && k) {
    const toutes = store.get('batterie.' + g, {}), r = batterieAvancer(toutes[k], L);
    toutes[k] = r.b; store.set('batterie.' + g, toutes); evs.push(...r.evenements);
  }
  const fort = evs.filter(x => x.niveau !== 'info').pop() || evs.pop();
  if (fort && fort.texte !== modesDernierMsg) { modesDernierMsg = fort.texte; announce(fort.texte); }
  if (state.view === 'modes') renderModesSuivi();
}

/* ---------- Page « Modes de jeu » ---------- */
function renderModes(){
  const box = document.getElementById('modesBody'); if (!box) return;
  const g = jeuModes(), m = modesDe(g), nomJeu = g === 'ats' ? 'American Truck Simulator' : 'Euro Truck Simulator 2';
  const etat = m.realiste ? '<span class="mode-etat on">✓ Activé</span>' : '<span class="mode-etat">Désactivé</span>';
  box.innerHTML = `
    <article class="mode-carte${m.realiste ? ' on' : ''}" aria-labelledby="modeRealTitre">
      <div class="mode-tete"><div><span class="mode-tag">Règles</span><h2 id="modeRealTitre">Mode réaliste</h2></div>${etat}</div>
      <p class="soft">Joue comme un vrai chauffeur dans ${escM(nomJeu)} : pas de raccourci dans Truck &amp; Coach Tools, et des règles de conduite suivies par l’appli.</p>
      <div class="mode-listes">
        <div><h3>Bloque</h3><ul>${MODE_REALISTE_BLOQUE.map(x => `<li>🔒 ${x} <span class="muted">(Truck &amp; Coach Tools)</span></li>`).join('')}</ul></div>
        <div><h3>Ajoute</h3><ul>
          <li><label class="mode-opt"><input type="checkbox" id="modeChrono" ${m.chrono ? 'checked' : ''} ${m.realiste ? '' : 'disabled'}> Chronotachygraphe <span class="muted">(4 h 30 de conduite, pause de 45 min, 9 h par jour)</span></label></li>
          <li><label class="mode-opt"><input type="checkbox" id="modeBatterie" ${m.batterie ? 'checked' : ''} ${m.realiste ? '' : 'disabled'}> Usure de la batterie <span class="muted">(remise à neuf à la réparation)</span></label></li>
        </ul></div>
      </div>
      <div class="row"><button type="button" class="btn${m.realiste ? '' : ' primary'}" id="modeRealBtn">${m.realiste ? 'Désactiver le Mode réaliste' : 'Activer le Mode réaliste'}</button></div>
    </article>
    <div id="modesSuivi"></div>`;
  renderModesSuivi();
  document.getElementById('modeRealBtn').onclick = async () => {
    if (!m.realiste) {
      const ok = await ask('Activer le Mode réaliste ?', `<p>Pour <b>${escM(nomJeu)}</b> :</p><p><b>Bloque</b> dans Truck &amp; Coach Tools : ${MODE_REALISTE_BLOQUE.join(', ')}.</p><p><b>Ajoute</b> : chronotachygraphe et usure de la batterie, suivis pendant que tu roules.</p><p class="muted">Rien n’est modifié dans ta sauvegarde. Tu peux le désactiver à tout moment.</p>`, 'Activer');
      if (!ok) return;
      changerModes({ realiste: true }, g); announce('Mode réaliste activé.');
    } else { changerModes({ realiste: false }, g); announce('Mode réaliste désactivé.'); }
    renderModes();
  };
  const opt = (id, cle) => { const el = document.getElementById(id); if (el) el.onchange = () => { changerModes({ [cle]: el.checked }, g); renderModes(); }; };
  opt('modeChrono', 'chrono'); opt('modeBatterie', 'batterie');
}
/* Suivi en direct (chronotachygraphe, batterie) : seul ce bloc est redessiné à chaque relevé */
function renderModesSuivi(){
  const box = document.getElementById('modesSuivi'); if (!box) return;
  const g = jeuModes(), m = modesDe(g);
  const c = store.get('chrono.' + g, null) || chronoNeuf(), bat = store.get('batterie.' + g, {});
  const camions = Object.entries(bat);
  const lignesBat = camions.length ? camions.map(([k, v]) => `<li><span>${escM(k)}</span><b>${Math.round(v.sante)} %</b></li>`).join('') : '<li class="muted">Aucun camion suivi pour l’instant : roule avec le Mode réaliste activé.</li>';
  const derniere = c.infractions && c.infractions.length ? c.infractions[c.infractions.length - 1] : null;
  const html = (m.realiste && m.chrono ? `<article class="panel mode-suivi" aria-labelledby="chronoTitre"><h2 id="chronoTitre">Chronotachygraphe</h2>
      <div class="kpis">${kpi('Conduite continue', hm(c.continu) + ' / 4 h 30')}${kpi('Conduite du jour', hm(c.jour) + ' / 9 h')}${kpi('Pause en cours', hm(c.pause))}${kpi('Infractions', String((c.infractions || []).length))}</div>
      ${derniere ? `<p class="muted">Dernière infraction : ${derniere.type === 'continu' ? 'conduite continue' : 'journée'} de ${hm(derniere.minutes)}.</p>` : ''}
      <div class="row"><button type="button" class="btn" id="chronoRaz">Remettre à zéro</button></div></article>` : '')
    + (m.realiste && m.batterie ? `<article class="panel mode-suivi" aria-labelledby="batTitre"><h2 id="batTitre">Batterie</h2><ul class="mode-bat">${lignesBat}</ul></article>` : '');
  if (box.dataset.html === html) return;   // rien de neuf : on ne touche pas au focus
  box.dataset.html = html; box.innerHTML = html;
  const raz = document.getElementById('chronoRaz');
  if (raz) raz.onclick = async () => { if (await ask('Remettre le chronotachygraphe à zéro ?', 'Les temps de conduite et la liste des infractions sont effacés.', 'Remettre à zéro')) { store.set('chrono.' + g, chronoNeuf()); renderModesSuivi(); } };
}
