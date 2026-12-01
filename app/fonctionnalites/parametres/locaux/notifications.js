/* Paramètres → Notifications (fonctionnels). tchNotifier(titre, texte, categorie) envoie une alerte en
   respectant les réglages ; categorie ∈ 'maj', 'pause', 'carburant', 'livraison', 'alerte'.
   Ici sont branchées : mise à jour disponible, carburant bas, pause de repos du jeu (live.restStop) et le
   son d'excès de vitesse. Les autres parties de l'appli appellent :
   typeof tchNotifier === 'function' && tchNotifier('Titre', 'Texte', 'livraison'). */

const NF_CATS = ['maj', 'pause', 'carburant', 'livraison', 'alerte'];
// Décision pure : faut-il envoyer, et comment ? r = réglages { actif, maj, pause, carburant, livraison, dnd, hud }.
// → 'non' | 'bandeau' (essayer le HUD d'abord) | 'attente' (gardée jusqu'à l'arrêt) | 'systeme'
function nfDecision(r, categorie, roule){
  const cat = NF_CATS.includes(categorie) ? categorie : 'alerte';
  if (!r.actif) return 'non';
  if (cat !== 'alerte' && !r[cat]) return 'non';
  if (r.hud) return 'bandeau';
  return r.dnd && roule ? 'attente' : 'systeme';
}
// Seuils (minutes) franchis entre deux relevés de live.restStop.
function nfSeuilsFranchis(avant, maintenant, seuils){
  if (!Number.isFinite(avant) || !Number.isFinite(maintenant) || maintenant >= avant) return [];
  return seuils.filter(s => avant > s && maintenant <= s);
}
const nfAvance = v => ({ '30-10': [30, 10], '10': [10], '5': [5] })[v] || [30, 10];
// Carburant en % du réservoir (null si le jeu ne donne pas la capacité).
function nfCarburantPct(live){
  const cap = live && live.truck && Number(live.truck['fuel.capacity']);
  return cap > 0 && Number.isFinite(Number(live.fuel)) ? Math.max(0, Math.min(100, Number(live.fuel) / cap * 100)) : null;
}
function nfReglages(){
  const g = k => plGet('notifs.' + k);
  return { actif: g('actif'), maj: g('maj'), pause: g('pause'), carburant: g('carburant'), livraison: g('livraison'), dnd: g('dnd'), hud: g('hud') && !!plTel('locaux.alerteHud') };
}

const nfFile = [];
async function nfSysteme(titre, texte){
  const f = plTel('locaux.notifier');
  if (f) { try { const r = await f(titre, texte); if (r && !r.ok) tchJournal('erreur', r.error); return !!(r && r.ok); } catch { return false; } }
  if (typeof Notification === 'undefined') return false;
  try {
    if (Notification.permission === 'default') await Notification.requestPermission();
    if (Notification.permission !== 'granted') return false;
    new Notification(titre, { body: texte, silent: true });
    return true;
  } catch { return false; }
}
async function tchNotifier(titre, texte, categorie){
  const cat = NF_CATS.includes(categorie) ? categorie : 'alerte';
  titre = String(titre == null ? '' : titre).slice(0, 80); texte = String(texte == null ? '' : texte).slice(0, 240);
  let d = nfDecision(nfReglages(), cat, plRoule(plReleve));
  if (d === 'non' || !titre) return false;
  tchJournal('detail', `Alerte (${cat}) : ${titre} — ${texte}`);
  if (cat !== 'maj' && typeof tchDire === 'function') tchDire(titre + '. ' + texte);
  if (d === 'bandeau') {
    let vu = false;
    try { vu = await plTel('locaux.alerteHud')(titre, texte, plGet('notifs.hudDuree')); } catch {}
    if (vu) { if (typeof tchSon === 'function') tchSon('notification'); return true; }
    d = plGet('notifs.dnd') && plRoule(plReleve) ? 'attente' : 'systeme';   // HUD caché : notification normale
  }
  if (d === 'attente') { nfFile.push({ titre, texte }); return true; }
  if (typeof tchSon === 'function') tchSon('notification');
  return nfSysteme(titre, texte);
}
// Notifications gardées pendant la conduite : envoyées dès l'arrêt (ou si le réglage est coupé).
function nfVider(){
  if (!nfFile.length || (plGet('notifs.dnd') && plRoule(plReleve))) return;
  const l = nfFile.splice(0);
  if (!plGet('notifs.actif')) return;
  if (typeof tchSon === 'function') tchSon('notification');
  if (l.length === 1) nfSysteme(l[0].titre, l[0].texte);
  else nfSysteme(l.length + ' alertes pendant ta conduite', l.map(x => x.titre).join(' · '));
}

/* ---------- Surveillance : carburant, pause, vitesse ---------- */
const nfEtat = { carburantArme: true, repos: null, vitesseA: 0, majVue: '' };
PL_TICKS.push((sn) => {
  nfVider();
  const L = sn && sn.connected ? sn.live : null;
  if (!L) { nfEtat.repos = null; return; }
  // Carburant bas : voyant du jeu ou sous le seuil choisi ; réarmé après le plein (+5 %).
  const pct = nfCarburantPct(L), seuil = plGet('notifs.carburantSeuil');
  const bas = !!L.fuelWarning || (pct != null && pct < seuil);
  if (bas && nfEtat.carburantArme && plGet('notifs.actif') && plGet('notifs.carburant')) { nfEtat.carburantArme = false; tchNotifier('Carburant bas', pct != null ? `Il reste ${Math.round(pct)} % dans le réservoir.` : 'Le voyant de réserve est allumé.', 'carburant'); }
  else if (!bas && !L.fuelWarning && (pct == null || pct > seuil + 5)) nfEtat.carburantArme = true;
  // Pause de repos du jeu (fatigue) : minutes avant le repos obligatoire.
  const r = Number(L.restStop);
  for (const s of nfSeuilsFranchis(nfEtat.repos, r, nfAvance(plGet('notifs.pauseAvance'))))
    tchNotifier('Pause obligatoire dans ' + s + ' min', 'Le jeu demandera bientôt une pause de repos (temps du jeu). Pense à chercher une aire.', 'pause');
  nfEtat.repos = Number.isFinite(r) ? r : null;
  // Excès de vitesse : un son, au plus toutes les 8 s, tant que la limite est dépassée.
  const marge = Number(plGet('notifs.vitesse')), kmh = Math.abs(Number(L.speed) || 0) * 3.6, lim = (Number(L.speedLimit) || 0) * 3.6;
  if (marge > 0 && lim > 0 && kmh > lim + marge && Date.now() - nfEtat.vitesseA > 8000) { nfEtat.vitesseA = Date.now(); if (typeof tchSon === 'function') tchSon('vitesse'); }
});
// Mise à jour disponible : une seule fois par version (fonctionne aussi dans la version classique).
async function nfMaj(){
  if (!window.tel || typeof window.tel.updateStatus !== 'function') return;
  let u; try { u = await window.tel.updateStatus(); } catch { return; }
  if (!u || !['available', 'ready'].includes(u.state) || !u.version) return;
  const auto = plTel('locaux.preferences') ? !!(plPrefs && plPrefs.majTelechargement) : plGet('maj.telechargerAuto');
  if (u.state === 'available' && auto && typeof window.tel.downloadUpdate === 'function') { try { await window.tel.downloadUpdate(); } catch {} }
  if (store.get('notifs.majVue', '') === u.version) return;
  store.set('notifs.majVue', u.version);
  tchNotifier('Mise à jour disponible', `La version ${u.version} de Truck & Coach Hub est prête à être installée.`, 'maj');
}
PL_DEMARRAGES.push(() => { if (window.tel && typeof window.tel.updateStatus === 'function') { setInterval(nfMaj, 20000); setTimeout(nfMaj, 12000); } });

/* ---------- Page ---------- */
PL_PAGES.notifs = () => {
  const page = plActiverPage('notifs'); if (!page) return;
  const sw = (k, lib) => plSwitch(lib, plGet('notifs.' + k), v => plSet('notifs.' + k, v));
  const systeme = plTel('locaux.notifier') || typeof Notification !== 'undefined';
  const hudOk = !!plTel('locaux.alerteHud');
  const message = plInfo('', 'nfMsg');
  plGroupes(page, [
    plGroupe('Notifications Windows', [
      plLigne('Autoriser les notifications', systeme ? 'Interrupteur général : coupe toutes les notifications de l’appli d’un coup.' : 'Ce système ne permet pas les notifications de l’appli.', sw('actif', 'Autoriser les notifications'), { off: !systeme }),
      plLigne('Mise à jour disponible', 'Une notification quand une nouvelle version de l’appli est prête.', sw('maj', 'Mise à jour disponible')),
      plLigne('Pause obligatoire', 'Prévient avant la pause de repos demandée par le jeu (temps du jeu).', [
        plListe('Pause obligatoire : quand', [['30-10', '30 et 10 minutes avant'], ['10', '10 minutes avant'], ['5', '5 minutes avant']], plGet('notifs.pauseAvance'), v => plSet('notifs.pauseAvance', v)),
        sw('pause', 'Pause obligatoire')]),
      plLigne('Carburant bas', 'Prévient quand le réservoir passe sous le seuil choisi, ou quand le voyant de réserve s’allume.', [
        plCurseur('Seuil du carburant bas', 5, 50, plGet('notifs.carburantSeuil'), ' %', v => plSet('notifs.carburantSeuil', v)),
        sw('carburant', 'Carburant bas')]),
      plLigne('Livraison terminée', 'Résumé de la livraison ou du service : km, revenu, dégâts.', sw('livraison', 'Livraison terminée')),
      plLigne('Ne pas déranger pendant la conduite', 'Garde les notifications tant que le camion roule ; elles arrivent dès que tu t’arrêtes.', sw('dnd', 'Ne pas déranger pendant la conduite')),
      plLigne('Essayer', 'Envoie une notification d’essai avec les réglages ci-dessus.', [message, plBouton('Envoyer un essai', async () => {
        const ok = await tchNotifier('Essai de notification', 'Les notifications de Truck & Coach Hub marchent.', 'alerte');
        plDire(message, !plGet('notifs.actif') ? 'Les notifications sont coupées.' : ok ? 'Notification envoyée.' : 'Le système a refusé la notification.');
      })]),
    ]),
    plGroupe('Alertes dans le HUD', [
      plLigne('Afficher les alertes dans le bandeau', hudOk ? 'Les mêmes alertes, discrètes, dans le HUD au lieu d’une notification Windows. Si le HUD est caché, la notification Windows est envoyée.' : plIndispo(),
        sw('hud', 'Afficher les alertes dans le bandeau'), { off: !hudOk }),
      plLigne('Durée d’affichage', 'Combien de temps une alerte reste visible.',
        plSegments('Durée d’affichage', [[5, '5 s'], [10, '10 s'], [20, '20 s']], plGet('notifs.hudDuree'), v => plSet('notifs.hudDuree', Number(v)), { off: !hudOk })),
    ]),
    plGroupe('Sons d’alerte', [
      plLigne('Excès de vitesse', 'Un son quand tu dépasses la limitation (au plus toutes les 8 secondes).',
        plListe('Excès de vitesse', [['off', 'Désactivé'], ['5', 'Plus de 5 km/h'], ['10', 'Plus de 10 km/h']], plGet('notifs.vitesse'), v => plSet('notifs.vitesse', v))),
      plLigne('Volume des alertes', 'Le volume des sons d’alerte, indépendant du jeu.', [
        plCurseur('Volume des alertes', 0, 100, plGet('notifs.volumeAlertes'), ' %', v => { plSet('notifs.volumeAlertes', v); if (typeof tchSon === 'function') tchSon('vitesse'); })]),
    ]),
  ]);
};
