/* Page « Modes de jeu » : des tuiles (même langage que les outils de l'Éditeur de partie) à activer ou désactiver,
   avec un état écrit ; « Détails » ouvre une fenêtre par-dessus avec l'explication complète, les options et le suivi.
   La tuile HUD est dans app/index.html (son interrupteur #hudOnNav est branché par demarrage.js).
   Les blocs de suivi en direct sont redessinés seuls (suivi.js) : la page ne perd jamais le focus clavier. */

const etatTexte = (on, jeu) => on ? `✓ Activé${jeu ? ' pour ' + jeu : ''}` : 'Désactivé';
const ICONE_MODE = d => `<svg aria-hidden="true" focusable="false" width="40" height="40" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">${d}</svg>`;
const ICONES_MODES = {
  realiste: '<circle cx="12" cy="13" r="8"/><path d="M12 9v4l3 2M10 2h4"/>',
  eco: '<path d="M5 19c0-9 6-14 15-14 0 9-5 15-14 15"/><path d="M5 19l7-7"/>',
  confort: '<circle cx="9" cy="8" r="3"/><path d="M3 20c0-3.5 2.7-6 6-6s6 2.5 6 6M16 5a3 3 0 0 1 0 6M18 14c2 .8 3 3 3 6"/>',
  annonces: '<path d="M4 9h4l5-4v14l-5-4H4z"/><path d="M16 9a4 4 0 0 1 0 6M18.5 6.5a7.5 7.5 0 0 1 0 11"/>',
  carriere: '<path d="M4 20V10M10 20V4M16 20v-7M22 20H2"/>'
};
function carteMode({ id, titre, tag, on, jeu, court, desc, corps }){
  return `<article class="tcard mode-tuile${on ? ' on' : ''}" id="modeCarte-${id}" aria-labelledby="modeTitre-${id}">
    <div class="tart mode-art">${ICONE_MODE(ICONES_MODES[id] || '')}<span class="mode-tag">${tag}</span></div>
    <div class="tcard-b"><h2 id="modeTitre-${id}">${titre}</h2><p>${court}</p></div>
    <div class="tcard-f mode-pied"><span class="mode-etat${on ? ' on' : ''}" id="modeEtat-${id}">${etatTexte(on, jeu)}</span>
      <label class="switch"><input type="checkbox" role="switch" id="modeSw-${id}" ${on ? 'checked' : ''} aria-label="${escM(titre)}${jeu ? ' (' + jeu + ')' : ''}" aria-describedby="modeEtat-${id}"><span></span></label>
      <button type="button" class="btn mode-details" data-details="${id}" aria-haspopup="dialog">Détails</button></div>
    <div class="mode-detail" id="modeDetail-${id}" hidden><p class="soft">${desc}</p>${corps || ''}</div>
  </article>`;
}
/* Fenêtre « Détails » : le bloc de la tuile est déplacé dedans (mêmes champs, mêmes branchements), puis remis en place */
let modeFenetre = null;
function ouvrirDetailsMode(id, bouton){
  fermerDetailsMode(false);
  const det = document.getElementById('modeDetail-' + id), f = document.getElementById('modeFenetre');
  if (!det || !f) return;
  setText('modeFenetreTitre', document.getElementById('modeTitre-' + id).textContent);
  det.hidden = false; document.getElementById('modeFenetreCorps').appendChild(det);
  // Le reste de l'appli devient inactif ; la fenêtre de confirmation et les annonces (lecteurs d'écran) restent actives
  const libres = [f, document.getElementById('modal'), document.getElementById('installing'), document.getElementById('srLive')];
  const figes = [...document.body.children].filter(x => !libres.includes(x) && !x.inert && !/^(SCRIPT|STYLE|TEMPLATE)$/.test(x.tagName));
  figes.forEach(x => { x.inert = true; });
  f.classList.remove('hidden');
  modeFenetre = { id, det, retour: bouton, figes };
  document.getElementById('modeFenetreFermer').focus();
}
function fermerDetailsMode(rendreFocus = true){
  const o = modeFenetre; if (!o) return; modeFenetre = null;
  const carte = document.getElementById('modeCarte-' + o.id);
  o.det.hidden = true; if (carte) carte.appendChild(o.det); else o.det.remove();
  o.figes.forEach(x => { x.inert = false; });
  document.getElementById('modeFenetre').classList.add('hidden');
  if (rendreFocus && o.retour && o.retour.isConnected) o.retour.focus();
}
document.addEventListener('keydown', e => {
  if (e.key === 'Escape' && modeFenetre && document.getElementById('modal').classList.contains('hidden')) { e.preventDefault(); fermerDetailsMode(); }
});
// Sous-options du Mode réaliste : [clé, nom, explication]
const OPTIONS_REALISTE = [
  ['chrono', 'Chronotachygraphe', '4 h 30 de conduite puis 45 min de pause (ou 15 + 30 min), 9 h par jour (10 h deux fois par semaine), 56 h par semaine, 90 h sur deux semaines, repos de 11 h par jour (9 h réduit) et de 45 h par semaine. Alerte 15 min avant chaque limite.'],
  ['batterie', 'Usure de la batterie', 'Elle s’use au km et à chaque démarrage. Batterie neuve quand le moteur est réparé.'],
  ['vitesse', 'Vitesse poids lourd', 'Alerte au-dessus de 90 km/h (ETS2), de 65 mph ≈ 105 km/h (ATS) ou de la limitation affichée. Les excès comptent dans la note.'],
  ['permis', 'Permis à points', '12 points. Amende : 1 à 4 points, gros excès : 2, infraction de chrono : 1. Un point rendu tous les 1 000 km sans infraction. À 0, permis suspendu (le jeu n’est pas bloqué).'],
  ['surcharge', 'Surcharge', 'Alerte si la masse totale estimée dépasse 40 t (ETS2) ou 80 000 lb (ATS) : cargaison + masse à vide estimée du camion et de la remorque.'],
  ['entretien', 'Entretien périodique', 'Rappel de vidange et de contrôle technique. Fait au garage (réparation du moteur) ou avec les boutons. Un oubli baisse la note.'],
  ['pneus', 'Pneus', 'Usure suivie au km et selon l’état des roues. Pneus neufs à la réparation.'],
  ['panne', 'Panne sèche', 'Alerte à la réserve. Infraction si le camion s’arrête sans carburant.'],
  ['economie', 'Économie réaliste', 'Ajoute des coûts estimés à la rentabilité et au débrief : carburant, salaire du chauffeur, assurance et usure du camion.']
];
const champNombre = (id, libelle, val, attrs, desactive) => `<label class="field mode-champ">${libelle}<input type="number" id="${id}" value="${val == null ? '' : escM(val)}" ${attrs} ${desactive ? 'disabled' : ''}></label>`;

function renderModes(){
  const box = document.getElementById('modesBody'); if (!box) return;
  fermerDetailsMode(false);
  const g = jeuModes(), m = modesDe(g), jeu = g === 'ats' ? 'ATS' : 'ETS2', nomJeu = g === 'ats' ? 'American Truck Simulator' : 'Euro Truck Simulator 2';
  const eco = economieReglages(m, g), mon = eco.monnaie, off = !m.realiste;
  const opts = OPTIONS_REALISTE.map(([k, nom, exp]) => `<li><label class="mode-opt"><input type="checkbox" data-opt="${k}" ${m[k] ? 'checked' : ''} ${off ? 'disabled' : ''}><span><b>${nom}</b><span class="muted">${exp}</span></span></label></li>`).join('');
  const bandeau = document.getElementById('modesBandeau');
  if (bandeau) bandeau.innerHTML = m.realiste ? `<div class="mode-bandeau" role="status"><b>Mode réaliste activé pour ${jeu}</b><span>· l’espace Éditeur de partie est masqué.</span></div>` : '';
  box.innerHTML = carteMode({ id: 'realiste', titre: 'Mode réaliste', tag: 'Règles', on: m.realiste, jeu,
    court: 'Chronotachygraphe, vitesse, permis à points, surcharge, entretien, pneus, panne sèche. L’Éditeur de partie est masqué.',
    desc: `Joue comme un vrai chauffeur dans ${escM(nomJeu)} : pas de raccourci (l’espace Éditeur de partie est masqué), et des règles de conduite suivies par l’appli. Rien n’est calculé tant que le mode est désactivé.`,
    corps: `<div class="mode-listes">
        <div><h3>Bloque</h3><ul>${MODE_REALISTE_BLOQUE.map(x => `<li>🔒 ${x} <span class="muted">(Éditeur de partie)</span></li>`).join('')}
          <li>🔒 L’espace Éditeur de partie est masqué <span class="muted">(retiré de la liste des espaces)</span></li></ul></div>
        <div><h3>Ajoute</h3><ul class="mode-opts">${opts}</ul></div>
      </div>
      <details class="mode-reglages"><summary>Réglages (entretien et coûts estimés)</summary>
        <div class="mode-champs">
          ${champNombre('modeVidange', 'Vidange tous les (km)', m.vidangeKm, 'min="1000" max="1000000" step="1000"', off)}
          ${champNombre('modeControle', 'Contrôle technique tous les (jours de jeu)', m.controleJours, 'min="1" max="3650" step="1"', off)}
          ${champNombre('modePrix', `Prix du carburant (${mon}/L, estimé)`, eco.prixLitre, 'min="0" max="20" step="0.01"', off)}
          ${champNombre('modeSalaire', `Salaire du chauffeur (${mon}/h de jeu, estimé)`, eco.salaireHeure, 'min="0" max="500" step="0.5"', off)}
          ${champNombre('modeCoutKm', `Assurance et usure (${mon}/km, estimé)`, eco.coutKm, 'min="0" max="10" step="0.01"', off)}
        </div>
        <p class="muted">Par défaut : ${g === 'ats' ? '1,05 $/L (≈ 4 $ le gallon), 30 $/h, 0,20 $/km' : '1,65 €/L, 18 €/h, 0,12 €/km'}. Le jeu ne donne pas ces prix : ce sont des estimations.</p>
      </details>
      <div class="row mode-actions">
        <button type="button" class="btn" id="modeVidangeFaite" ${off || !m.entretien ? 'disabled' : ''}>Vidange faite</button>
        <button type="button" class="btn" id="modeControleFait" ${off || !m.entretien ? 'disabled' : ''}>Contrôle technique fait</button>
        <button type="button" class="btn" id="chronoRaz" ${off || !m.chrono ? 'disabled' : ''}>Remettre le chrono à zéro</button>
        <button type="button" class="btn" id="permisRaz" ${off || !m.permis ? 'disabled' : ''}>Repartir à 12 points</button>
      </div>
      <div class="mode-suivi-zone" id="suivi-realiste"></div>` });
  const autres = document.getElementById('modesAutres');
  if (autres) autres.innerHTML = [
    carteMode({ id: 'eco', titre: 'Éco-conduite', tag: 'Affichage', on: m.eco, jeu,
      court: 'Un score en direct et un conseil court selon ta conduite.',
      desc: 'Un score en direct selon le régime moteur, les accélérations et freinages, le régulateur et une vitesse stable, avec un conseil court. La note d’éco-conduite s’ajoute au débrief.',
      corps: '<div class="mode-suivi-zone" id="suivi-eco"></div>' }),
    carteMode({ id: 'confort', titre: 'Confort des passagers', tag: 'Règles', on: m.confort, jeu,
      court: 'Pour le car : chaque freinage, démarrage ou virage brusque retire des points.',
      desc: 'Pour les services en car : chaque freinage, démarrage ou virage brusque retire des points. La note de confort s’ajoute au débrief du service.',
      corps: '<div class="mode-suivi-zone" id="suivi-confort"></div>' }),
    carteMode({ id: 'annonces', titre: 'Annonces vocales', tag: 'Affichage', on: annoncesActives(),
      court: 'Lit à voix haute les alertes des modes et les arrêts du car.',
      desc: 'Lit à voix haute les alertes des modes (pause obligatoire, réserve, excès, livraison). Réglage commun aux deux jeux, le même que dans Paramètres → Audio.',
      corps: '<div class="row mode-actions"><button type="button" class="btn" id="annoncesEssai">Essayer la voix</button></div>' }),
    carteMode({ id: 'carriere', titre: 'Carrière / comptabilité', tag: 'Règles', on: m.carriere, jeu,
      court: 'Charges fixes du mois et bilan comptable, aussi dans Entreprise → Finances.',
      desc: 'Charges fixes du mois et bilan comptable : revenus réels − dépenses réelles − charges fixes − coûts estimés. Le bilan s’affiche aussi dans Entreprise → Finances.',
      corps: `<div class="mode-champs">${CHARGES.map(([k, l]) => champNombre('modeCharge-' + k, `${l} (${mon}/mois)`, (m.charges || {})[k] || 0, 'min="0" step="100"', !m.carriere)).join('')}</div>
        <div class="mode-suivi-zone" id="suivi-carriere"></div>` })
  ].join('');
  syncHudCarte();
  brancherModes(g, m, nomJeu);
  renderModesSuivi(true);
}
/* Branchements de la page (après chaque dessin complet) */
function brancherModes(g, m, nomJeu){
  const $ = id => document.getElementById(id);
  const redessiner = focus => { renderModes(); const el = $(focus); if (el) el.focus(); };
  $('modeSw-realiste').onchange = async (e) => {
    if (e.target.checked) {
      const ok = await ask('Activer le Mode réaliste ?', `<p>Pour <b>${escM(nomJeu)}</b> :</p><p><b>Bloque</b> : ${MODE_REALISTE_BLOQUE.join(', ')} ; l’espace Éditeur de partie est masqué (Santé de la partie reste disponible).</p><p><b>Ajoute</b> : les règles cochées (chronotachygraphe, vitesse, permis, entretien…), suivies pendant que tu roules.</p><p class="muted">Rien n’est modifié dans ta sauvegarde. Tu peux le désactiver à tout moment.</p>`, 'Activer');
      if (!ok) { e.target.checked = false; e.target.focus(); return; }
      changerModes({ realiste: true }, g); announce('Mode réaliste activé.');
    } else { changerModes({ realiste: false }, g); announce('Mode réaliste désactivé.'); }
    redessiner('modeSw-realiste');
  };
  document.querySelectorAll('#modesBody [data-opt]').forEach(el => { el.onchange = () => {
    changerModes({ [el.dataset.opt]: el.checked }, g);
    announce(`${OPTIONS_REALISTE.find(o => o[0] === el.dataset.opt)[1]} : ${el.checked ? 'activé' : 'désactivé'}.`);
    const lien = { entretien: ['modeVidangeFaite', 'modeControleFait'], chrono: ['chronoRaz'], permis: ['permisRaz'] }[el.dataset.opt] || [];
    lien.forEach(id => { $(id).disabled = !el.checked; });
    renderModesSuivi();
  }; });
  const nombre = (id, cle, parent) => { const el = $(id); if (el) el.onchange = () => {
    const v = el.value.trim() === '' ? null : Number(el.value);
    if (v != null && (!Number.isFinite(v) || v < 0)) { announce('Valeur invalide : écris un nombre positif.'); return; }
    if (parent) changerModes({ [parent]: Object.assign({}, modesDe(g)[parent], { [cle]: v || 0 }) }, g); else changerModes({ [cle]: v }, g);
    renderModesSuivi();
  }; };
  nombre('modeVidange', 'vidangeKm'); nombre('modeControle', 'controleJours'); nombre('modePrix', 'prixLitre'); nombre('modeSalaire', 'salaireHeure'); nombre('modeCoutKm', 'coutKm');
  CHARGES.forEach(([k]) => nombre('modeCharge-' + k, k, 'charges'));
  const surCamion = (quoi, msg) => {
    const k = cleCamion(modesDernierSn && modesDernierSn.live), toutes = store.get('entretien.' + g, {}) || {};
    if (!k || !toutes[k]) { announce('Roule d’abord avec ce camion : l’appli ne le connaît pas encore.'); return; }
    toutes[k] = entretienFait(toutes[k], quoi); store.set('entretien.' + g, toutes); announce(msg); renderModesSuivi();
  };
  $('modeVidangeFaite').onclick = () => surCamion('vidange', 'Vidange notée comme faite.');
  $('modeControleFait').onclick = () => surCamion('controle', 'Contrôle technique noté comme fait.');
  $('chronoRaz').onclick = async () => { if (await ask('Remettre le chronotachygraphe à zéro ?', 'Les temps de conduite et la liste des infractions sont effacés.', 'Remettre à zéro')) { store.set('chrono.' + g, chronoNeuf()); renderModesSuivi(); announce('Chronotachygraphe remis à zéro.'); } $('chronoRaz').focus(); };
  $('permisRaz').onclick = async () => {
    if (!(await ask('Repartir à 12 points ?', 'Le permis à points repart de zéro infraction, avec 12 points.', 'Repartir à 12 points'))) { $('permisRaz').focus(); return; }
    const s = store.get('modes.suivi.' + g, {}) || {}; s.permis = Object.assign(permisNeuf(), { odo: s.permis && s.permis.odo }); store.set('modes.suivi.' + g, s);
    renderModesSuivi(); announce('Permis : 12 points.'); $('permisRaz').focus();
  };
  const bascule = (id, cle, nom) => { $('modeSw-' + id).onchange = (e) => { changerModes({ [cle]: e.target.checked }, g); announce(`${nom} : ${e.target.checked ? 'activé' : 'désactivé'}.`); redessiner('modeSw-' + id); }; };
  bascule('eco', 'eco', 'Éco-conduite'); bascule('confort', 'confort', 'Confort des passagers'); bascule('carriere', 'carriere', 'Carrière / comptabilité');
  $('modeSw-annonces').onchange = (e) => { store.set('audio.annonces', e.target.checked); announce(`Annonces vocales : ${e.target.checked ? 'activées' : 'désactivées'}.`); redessiner('modeSw-annonces'); };
  $('annoncesEssai').onclick = () => {
    const t = 'Pause obligatoire dans 15 minutes.';
    if (typeof tchDire === 'function') tchDire(t);
    else try { const u = new SpeechSynthesisUtterance(t); u.lang = 'fr-FR'; speechSynthesis.speak(u); } catch { announce('Pas de voix disponible sur ce PC.'); }
  };
  const perso = $('hudPersonnaliser'); if (perso) perso.onclick = () => go('hud');
  document.querySelectorAll('#v-modes [data-details]').forEach(b => { b.onclick = () => ouvrirDetailsMode(b.dataset.details, b); });
  const fermer = $('modeFenetreFermer'); if (fermer) fermer.onclick = () => fermerDetailsMode();
}
/* Carte HUD (dans index.html) : état écrit, suit l'interrupteur #hudOnNav (voir syncHudDot, hud.js) */
function syncHudCarte(){
  const sw = document.getElementById('hudOnNav'), etat = document.getElementById('hudCarteEtat'), carte = document.getElementById('modeCarte-hud');
  if (!sw || !etat) return;
  etat.textContent = etatTexte(sw.checked); etat.classList.toggle('on', sw.checked);
  if (carte) carte.classList.toggle('on', sw.checked);
}
