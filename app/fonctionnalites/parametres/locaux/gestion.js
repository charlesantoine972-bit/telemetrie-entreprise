/* Paramètres → Gestion (fonctionnel) : profil suivi par jeu, profils Steam Cloud, copies de profils gardées,
   dossier des copies, place prise par l'appli, nettoyage, cache de l'ancienne carte.
   Les copies de profils passent par les fonctions atelier existantes (profiles, deleteBackup, openBackups). */

// Copies à effacer pour un profil : au-delà des `garder` plus récentes (0 = toutes gardées).
function geCopiesEnTrop(backups, garder){
  if (!garder || !Array.isArray(backups)) return [];
  return backups.slice().sort((a, b) => String(b.name).localeCompare(String(a.name))).slice(garder);
}
let geLimiteEnCours = null;
// Après chaque nouvelle copie : efface les plus anciennes au-delà du nombre choisi. Renvoie le nombre effacé.
function geLimiter(){
  if (geLimiteEnCours) return geLimiteEnCours;
  geLimiteEnCours = (async () => {
    const garder = Number(plGet('gestion.garder'));
    if (!garder || !plTel('atelier.profiles') || !plTel('atelier.deleteBackup')) return 0;
    let n = 0;
    try {
      const r = await window.tel.atelier.profiles(); if (!r || !r.ok) return 0;
      for (const p of r.data) for (const b of geCopiesEnTrop(p.backups, garder)) {
        const x = await window.tel.atelier.deleteBackup(p.id, b.name); if (x && x.ok) n++;
      }
    } catch { return n; }
    if (n) tchJournal('info', `Copies de profils : ${n} ancienne(s) copie(s) effacée(s) (limite ${garder} par profil)`);
    return n;
  })().finally(() => { geLimiteEnCours = null; });
  return geLimiteEnCours;
}
const geJeu = () => (typeof activeGame !== 'undefined' && activeGame === 'ats') ? 'ats' : 'ets2';
// Profils visibles dans Truck & Coach Tools et Entreprise (Steam Cloud selon le réglage).
const geFiltrer = (profils) => plGet('gestion.cloud') ? profils : profils.filter(p => !p.cloud);

PL_DEMARRAGES.push(() => {
  // Profil suivi : choisi en premier par Entreprise et Truck & Coach Tools ; Steam Cloud filtré.
  if (typeof entProfilRecent === 'function') {
    const base = entProfilRecent;
    // eslint-disable-next-line no-global-assign
    entProfilRecent = function () { const id = plGet('gestion.profil.' + geJeu()); return (id && atSel.profiles.find(p => p.id === id)) || base(); };
  }
  if (typeof atEnsure === 'function') {
    const base = atEnsure;
    // eslint-disable-next-line no-global-assign
    atEnsure = async function () {
      const premier = !atSel.profileId;
      const r = await base.apply(this, arguments);
      const tous = atSel.profiles.length;
      atSel.profiles = geFiltrer(atSel.profiles);
      const voulu = plGet('gestion.profil.' + geJeu());
      const ok = atSel.profiles.some(p => p.id === atSel.profileId);
      const cible = (premier && voulu && atSel.profiles.some(p => p.id === voulu)) ? voulu : ok ? null : (atSel.profiles[0] || {}).id;
      if (cible && cible !== atSel.profileId) { atSel.profileId = cible; atSel.slots = []; await atLoadSlots(); }
      if (!atSel.profiles.length && tous) atSel.profilesError = 'Tes profils sont tous dans le Steam Cloud : active « Profils Steam Cloud » dans Paramètres → Gestion pour les voir.';
      return r;
    };
  }
  // Nouvelle copie (bouton « Sauvegarder », modification d'une sauvegarde) : limite appliquée juste après.
  for (const nom of ['atApply', 'atSend']) {
    if (typeof window[nom] !== 'function') continue;
    const base = window[nom];
    window[nom] = async function () { const r = await base.apply(this, arguments); geLimiter(); return r; };
  }
  if (typeof renderSaves === 'function') {
    const base = renderSaves;
    // eslint-disable-next-line no-global-assign
    renderSaves = async function () { const r = await base.apply(this, arguments); if (await geLimiter()) await base.apply(this, arguments); return r; };
  }
});

/* ---------- Page ---------- */
async function geProfils(sel, jeu){
  if (!plTel('atelier.profiles')) return;
  let r; try { r = await window.tel.atelier.profiles(); } catch { return; }
  if (!r || !r.ok) return;
  const choix = plGet('gestion.profil.' + jeu);
  sel.textContent = '';
  sel.append(pbEl('option', { value: '', text: 'Détecté automatiquement (le plus récent)', selected: !choix }));
  for (const p of r.data.filter(x => x.game === jeu)) sel.append(pbEl('option', { value: p.id, text: p.name + (p.cloud ? ' (Steam Cloud)' : ''), selected: p.id === choix }));
  sel.disabled = false;
}
async function geStockage(){
  const f = plTel('locaux.stockage'), el = document.getElementById('geTaille'), cache = document.getElementById('geCache');
  if (f) {
    try {
      const r = await f();
      if (r && r.ok) {
        setText('geTaille', plTaille(r.data.total));
        const c = r.data.rubriques.find(x => x.id === 'carte'); if (c) setText('geCache', plTaille(c.octets));
        return r.data;
      }
    } catch {}
    return null;
  }
  if (el) el.textContent = plIndispo();
  if (cache && plTel('map.cache')) { try { const c = await window.tel.map.cache(); setText('geCache', plTaille(c.bytes)); } catch {} }
  return null;
}
PL_PAGES.gestion = () => {
  const page = plActiverPage('gestion'); if (!page) return;
  const atOk = !!plTel('atelier.profiles'), stOk = !!plTel('locaux.stockage');
  const msg = plInfo('', 'geMsg'), msgCache = plInfo('', 'geMsgCache');
  const profil = (jeu, nom) => {
    const s = plListe('Profil ' + nom + ' suivi', [['', 'Détecté automatiquement (le plus récent)']], '', v => { plSet('gestion.profil.' + jeu, v); if (typeof atSel !== 'undefined') { atSel.profileId = null; atSel.slots = []; atSel.summary = null; } }, { off: true });
    if (atOk) PL_DEMARRAGES.push(() => geProfils(s, jeu));
    return s;
  };
  plGroupes(page, [
    plGroupe('Profils de jeu', [
      plLigne('Profil ETS2 suivi', atOk ? 'Le profil du jeu utilisé pour Entreprise et Truck & Coach Tools.' : plIndispo(), profil('ets2', 'ETS2')),
      plLigne('Profil ATS suivi', 'La même chose pour American Truck Simulator.', profil('ats', 'ATS')),
      plLigne('Profils Steam Cloud', 'Inclure les profils synchronisés par Steam dans Entreprise et Truck & Coach Tools.',
        plSwitch('Profils Steam Cloud', plGet('gestion.cloud'), v => { plSet('gestion.cloud', v); if (typeof atSel !== 'undefined') { atSel.profileId = null; atSel.slots = []; atSel.summary = null; } })),
    ]),
    plGroupe('Sauvegardes de profils', [
      plLigne('Copie avant chaque modification', 'Toujours faite, et on ne peut pas la couper : c’est elle qui permet de revenir en arrière si une modification abîme ton profil.',
        plSwitch('Copie avant chaque modification', true, null, { off: true })),
      plLigne('Copies gardées par profil', 'Après chaque nouvelle copie, les plus anciennes sont effacées au-delà de ce nombre.', [msg,
        plListe('Copies gardées par profil', [[5, '5'], [10, '10'], [20, '20'], [0, 'Toutes']], plGet('gestion.garder'), async v => {
          plSet('gestion.garder', Number(v));
          const n = await geLimiter();
          plDire(msg, n ? `${n} ancienne(s) copie(s) effacée(s).` : 'Réglage enregistré.');
        }, { off: !atOk })]),
      plLigne('Dossier des copies', atOk ? 'Il est choisi par l’appli, dans son dossier de données. Ouvre-le pour voir tes copies.' : plIndispo(),
        plBouton('Ouvrir le dossier', async () => { try { const r = await window.tel.atelier.openBackups(); if (r && r.ok === false) plDire(msg, r.error); } catch (e) { plDire(msg, e.message); } }, { off: !plTel('atelier.openBackups') })),
    ]),
    plGroupe('Stockage', [
      plLigne('Place utilisée par l’appli', 'Réglages, historique, copies de profils et de données, cache de la carte, journaux.', plInfo(stOk ? 'Calcul…' : plIndispo(), 'geTaille')),
      plLigne('Nettoyer les fichiers temporaires', stOk ? 'Supprime les fichiers laissés par une écriture, un téléchargement ou une analyse interrompus. Tes réglages, ton historique et tes copies ne sont jamais touchés.' : plIndispo(),
        [plBouton('Nettoyer', async () => {
          const r = await plTel('locaux.nettoyer')();
          plDire(msg, !r.ok ? r.error : r.data.fichiers ? `${r.data.fichiers} fichier(s) supprimé(s) (${plTaille(r.data.octets)}).` : 'Rien à nettoyer.');
          geStockage();
        }, { off: !stOk })], { off: !stOk }),
    ]),
    plGroupe('Cache de la carte', [
      plLigne('Taille du cache', stOk ? 'La carte préparée à partir de tes fichiers du jeu, et les tuiles de l’ancienne carte.' : 'Les tuiles de l’ancienne carte gardées sur ce PC.', plInfo('—', 'geCache')),
      plLigne('Préparer la carte au démarrage', 'L’appli le fait déjà toute seule, 20 secondes après le démarrage, quand un DLC ou une mise à jour du jeu est détecté. Ce choix n’est pas encore réglable.',
        plSwitch('Préparer la carte au démarrage', true, null, { off: true }), { off: true, soon: true }),
      plLigne('Vider le cache de l’ancienne carte', 'Supprime les tuiles téléchargées de l’ancienne carte. Elles reviennent toutes seules si besoin. La carte du jeu préparée n’est pas touchée.', [msgCache,
        plBouton('Vider le cache', async () => {
          if (!await ask('Vider le cache de l’ancienne carte ?', 'Les tuiles téléchargées sont supprimées. Elles seront téléchargées de nouveau si tu utilises l’ancienne carte.', 'Vider')) return;
          try { await window.tel.map.clearCache(); plDire(msgCache, 'Cache vidé.'); } catch (e) { plDire(msgCache, e.message || 'Suppression impossible.'); }
          geStockage();
        }, { danger: true, off: !plTel('map.clearCache') })]),
    ]),
    'Réinitialisation',
  ]);
  PL_DEMARRAGES.push(geStockage);
  PL_OUVERTURES.gestion = geStockage;
};
