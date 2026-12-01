/* Paramètres → Données & confidentialité (fonctionnel) : ce qui est gardé sur ce PC (avec les tailles),
   dossier des données, export / import (réglages + historique + préférences de l'interface), copies
   automatiques de tes données et restauration, effacement des liens Steam et Discord.
   Les fichiers passent par la boîte de dialogue du système, ouverte par le cœur Rust (Diamond). */

// Préférences de l'interface (mémoire locale de la fenêtre, clés « tch.* ») : exportées avec les réglages.
function doInterface(){
  const o = {};
  try { for (let i = 0; i < localStorage.length; i++) { const k = localStorage.key(i); if (k && k.startsWith('tch.')) o[k] = localStorage.getItem(k); } } catch {}
  return o;
}
function doTailleInterface(){ return Object.entries(doInterface()).reduce((n, [k, v]) => n + (k.length + String(v).length) * 2, 0); }
// Reprend les préférences de l'interface d'un import (seulement des textes sous « tch.* »).
function doReprendreInterface(i){
  if (!i || typeof i !== 'object') return 0;
  let n = 0;
  try { for (const [k, v] of Object.entries(i)) if (k.startsWith('tch.') && typeof v === 'string') { localStorage.setItem(k, v); n++; } } catch {}
  return n;
}
// Résumé lisible d'un fichier importé.
function doResume(r){
  const l = [];
  if (r.reglages) l.push('tes réglages');
  if (r.historique) l.push(r.trajets === 1 ? 'ton historique (1 trajet)' : `ton historique (${Number(r.trajets).toLocaleString('fr-FR')} trajets)`);
  if (r.interface) l.push('les préférences de l’interface');
  return l.join(', ');
}
async function doApresReprise(r, msg, quoi){
  if (!r || !r.ok) { plDire(msg, r ? r.error : 'Reprise impossible.'); return; }
  doReprendreInterface(r.data.interface);
  const ign = (r.data.ignores || []).length ? ` Réglages ignorés (valeur refusée) : ${r.data.ignores.join(', ')}.` : '';
  plDire(msg, `${quoi} Tes anciennes données sont gardées dans « Copies de tes données ».${ign} L’appli se recharge…`);
  setTimeout(() => location.reload(), 2500);
}

/* ---------- Page ---------- */
const DO_RUBRIQUES = [
  ['reglages', 'Tes réglages', 'Pseudo, SteamID, dossiers des jeux, apparence, réglages de chaque jeu (fichier reglages.json).'],
  ['historique', 'Ton historique de trajets', 'Missions, distances, revenus, positions sur la carte (fichier donnees.json). Sert à la Feuille de route et aux statistiques.'],
  ['steam', 'Ta clé API Steam', 'Chiffrée par Windows : elle n’est lisible que sur ce PC, avec ta session. Jamais exportée.'],
  ['copiesProfils', 'Copies de tes profils du jeu', 'Faites avant chaque modification dans Truck & Coach Tools.'],
  ['copiesDonnees', 'Copies de tes données', 'Sauvegardes automatiques de tes réglages et de ton historique.'],
  ['journaux', 'Journaux', 'Ce que fait l’appli, pour comprendre un problème (Paramètres → Avancé).'],
];
async function doTailles(){
  setText('doT-interface', plTaille(doTailleInterface()));
  const f = plTel('locaux.stockage'); if (!f) return;
  try {
    const r = await f(); if (!r || !r.ok) return;
    for (const x of r.data.rubriques) setText('doT-' + x.id, x.id === 'steam' && !x.octets ? 'Aucune clé' : (x.id === 'steam' ? 'Chiffrée · ' : '') + plTaille(x.octets));
    setText('doT-total', 'Total : ' + plTaille(r.data.total + doTailleInterface()));
  } catch {}
}
async function doListeCopies(sel){
  const f = plTel('locaux.copies'); if (!f) return;
  let r; try { r = await f(); } catch { return; }
  if (!r || !r.ok) return;
  const nom = { copie: 'Copie automatique', 'avant-import': 'Avant import', 'avant-restauration': 'Avant restauration' };
  sel.textContent = '';
  if (!r.data.length) sel.append(pbEl('option', { value: '', text: 'Aucune copie pour l’instant' }));
  for (const c of r.data) sel.append(pbEl('option', { value: c.nom, text: `${nom[c.type] || c.type} · ${new Date(c.modifie).toLocaleString('fr-FR', { dateStyle: 'short', timeStyle: 'short' })} · ${plTaille(c.octets)}` }));
  sel.disabled = !r.data.length;
}
PL_PAGES.donnees = () => {
  const page = plActiverPage('donnees'); if (!page) return;
  const st = !!plTel('locaux.stockage'), ex = !!plTel('locaux.exporter'), co = !!plTel('locaux.copies');
  const msg = plInfo('', 'doMsg'), msgCopies = plInfo('', 'doMsgCopies'), msgLiens = plInfo('', 'doMsgLiens');
  const selCopies = plListe('Copie à restaurer', [['', 'Aucune copie pour l’instant']], '', null, { off: true });
  const prefs = (k, v) => plPrefsEcrire({ [k]: v }).then(r => plDire(msgCopies, r.ok ? 'Réglage enregistré.' : r.error));
  plGroupes(page, [
    plGroupe('Ce qui est stocké sur ce PC', [
      // Copies de tes données et journaux : seulement là où ils existent (Diamond).
      ...DO_RUBRIQUES.filter(([id]) => st || !['copiesDonnees', 'journaux'].includes(id)).map(([id, t, d]) => plLigne(t, d, plInfo(st ? '…' : 'Sur ce PC', 'doT-' + id))),
      plLigne('Préférences de l’interface', 'Menu, thème, notifications, raccourcis… gardées par la fenêtre de l’appli.', plInfo(plTaille(doTailleInterface()), 'doT-interface')),
      plLigne('Ouvrir le dossier des données', st ? 'Le dossier où l’appli range tout ce qui précède.' : plIndispo(), [plInfo('', 'doT-total'),
        plBouton('Ouvrir le dossier', async () => { const r = await plTel('locaux.ouvrirDossier')('donnees'); if (!r.ok) plDire(msg, r.error); }, { off: !st })]),
    ]),
    plGroupe('Exporter et importer', [
      plLigne('Exporter mes données', ex ? 'Un fichier avec tes réglages et ton historique, pour changer de PC. La clé Steam n’est jamais exportée.' : plIndispo(), [
        plListe('Que faut-il exporter ?', [['tout', 'Réglages et historique'], ['reglages', 'Réglages seulement'], ['historique', 'Historique seulement']], plGet('donnees.export'), v => plSet('donnees.export', v), { off: !ex }),
        plBouton('Exporter…', async () => {
          plDire(msg, 'Choisis où enregistrer le fichier…');
          const r = await plTel('locaux.exporter')(plGet('donnees.export'), doInterface());
          plDire(msg, !r.ok ? r.error : r.data ? `Export enregistré : ${r.data.fichier}.` : 'Export annulé.');
        }, { off: !ex })]),
      plLigne('Importer des données', ex ? 'Reprend un fichier exporté. Ce que tu as déjà est gardé en copie avant.' : plIndispo(), [msg,
        plBouton('Importer…', async () => {
          const r = await plTel('locaux.importer')();
          if (!r.ok) return plDire(msg, r.error);
          if (!r.data) return plDire(msg, 'Import annulé.');
          const ok = await ask('Importer ces données ?', `Ce fichier contient ${escM(doResume(r.data))}${r.data.date ? ' (export du ' + escM(r.data.date.slice(0, 10)) + ')' : ''}.<br><br>Elles remplacent les tiennes. Tes données actuelles sont d’abord copiées dans « Copies de tes données ».`, 'Importer');
          if (!ok) return plDire(msg, 'Import annulé : rien n’a changé.');
          doApresReprise(await plTel('locaux.importerConfirmer')(doInterface()), msg, 'Données importées.');
        }, { off: !ex })]),
    ]),
    plGroupe('Sauvegardes de tes données', [
      plLigne('Sauvegarde automatique', co ? 'Une copie de tes réglages et de ton historique, à côté des originaux.' : plIndispo(),
        plListe('Sauvegarde automatique', [['jour', 'Chaque jour'], ['semaine', 'Chaque semaine'], ['jamais', 'Jamais']], 'jour', v => prefs('sauvegardeAuto', v), { off: !co, id: 'doAuto' })),
      plLigne('Copies gardées', 'Les plus anciennes sont effacées au-delà de ce nombre.',
        plListe('Copies gardées', [[3, '3'], [7, '7'], [14, '14'], [30, '30']], 7, v => prefs('sauvegardeGarder', Number(v)), { off: !co, id: 'doGarder' })),
      plLigne('Restaurer une sauvegarde', co ? 'Revient à une copie précédente. Ce que tu as maintenant est gardé en copie avant.' : plIndispo(), [msgCopies, selCopies,
        plBouton('Restaurer…', async () => {
          if (!selCopies.value) return plDire(msgCopies, 'Choisis d’abord une copie.');
          const texte = selCopies.options[selCopies.selectedIndex].textContent;
          if (!await ask('Restaurer cette copie ?', `<b>${escM(texte)}</b><br><br>Tes réglages et ton historique actuels sont remplacés. Ils sont d’abord copiés dans « Copies de tes données ».`, 'Restaurer')) return;
          doApresReprise(await plTel('locaux.restaurer')(selCopies.value, doInterface()), msgCopies, 'Copie restaurée.');
        }, { off: !co }),
        plBouton('Ouvrir le dossier', () => plTel('locaux.ouvrirDossier')('copies'), { off: !co })]),
    ]),
    plGroupe('Effacer', [
      plLigne('Effacer l’historique des trajets', 'Supprime la Feuille de route et les totaux. Pas encore disponible : en attendant, une copie restaurée ou un import remplace l’historique.', plBouton('Effacer l’historique', null, { danger: true, off: true }), { off: true, soon: true }),
      plLigne('Effacer mes liens Steam et Discord', 'Retire ton SteamID, ta clé API Steam et l’ID Discord de ce PC.', [msgLiens, plBouton('Effacer les liens', async () => {
        if (!await ask('Effacer tes liens Steam et Discord ?', 'Ton SteamID, ta clé API Steam et l’ID Discord sont retirés de ce PC. Tu pourras les saisir de nouveau dans Paramètres → Steam & Discord.', 'Effacer')) return;
        try {
          await window.tel.setSettings({ steamId: '', discordClientId: '' });
          await window.tel.clearSteamApiKey();
          plDire(msgLiens, 'Liens Steam et Discord effacés.');
          tchJournal('info', 'Liens Steam et Discord effacés');
          if (typeof loadSettingsUI === 'function') loadSettingsUI();
        } catch (e) { plDire(msgLiens, (e && e.message) || 'Effacement impossible.'); }
      }, { danger: true, off: !plTel('clearSteamApiKey') })], { off: !plTel('clearSteamApiKey') }),
      plLigne('Tout effacer', 'Remettre l’appli comme au premier lancement. Pas encore disponible.', plBouton('Tout effacer…', null, { danger: true, off: true }), { off: true, soon: true }),
    ]),
    'Télémétrie anonyme',
  ]);
  PL_DEMARRAGES.push(() => {
    doTailles();
    if (co) doListeCopies(selCopies);
    if (plPrefs) { const a = document.getElementById('doAuto'), g = document.getElementById('doGarder'); if (a) a.value = plPrefs.sauvegardeAuto; if (g) g.value = String(plPrefs.sauvegardeGarder); }
  });
  PL_OUVERTURES.donnees = () => { doTailles(); if (co) doListeCopies(selCopies); };
};
