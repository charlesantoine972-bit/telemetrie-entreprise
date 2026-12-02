/* Paramètres → Avancé (fonctionnel) : journal (Diamond), rapport de diagnostic (Diamond), test de la
   connexion au jeu (les deux versions), numéro de version. Le groupe « Mode développeur » reste celui de
   bientot.js (7 clics sur le numéro de version, réglages pas encore actifs) ; le groupe « Tableau de bord du
   développement » (tableau.js) s'affiche avec lui. */

// Diagnostic de la connexion au jeu, à partir du dernier relevé et de l'état du plugin. Fonction pure.
function avTestConnexion(sn, plugin){
  const ok = (plugin || []).filter(g => g.status === 'ok').map(g => g.name);
  if (sn && sn.socketError) return { ok: false, texte: 'L’appli n’arrive pas à écouter le jeu : ' + sn.socketError + '. Un autre programme utilise peut-être le même port.' };
  if (sn && sn.connected) {
    const jeu = sn.live && sn.live.game === 'ats' ? 'American Truck Simulator' : 'Euro Truck Simulator 2';
    return { ok: true, texte: `Connexion au jeu OK : ${jeu} envoie bien ses données${sn.live && sn.live.paused ? ' (le jeu est en pause)' : ''}.` };
  }
  if (!ok.length) return { ok: false, texte: 'Le plugin n’est installé pour aucun jeu. Va dans Paramètres du jeu → Jeu & plugin, puis « Vérifier et réinstaller ».' };
  return { ok: false, texte: `Aucune donnée reçue. Le plugin est installé pour : ${ok.join(', ')}. Lance le jeu, roule quelques secondes, puis teste à nouveau.` };
}

PL_PAGES.avance = () => {
  const page = plActiverPage('avance'); if (!page) return;
  const jOk = !!plTel('locaux.journal') && !!plTel('locaux.setPreferences'), dOk = !!plTel('locaux.diagnostic');
  const msgJ = plInfo('', 'avMsgJ'), msgD = plInfo('', 'avMsgD');
  const pref = (k) => (v) => plPrefsEcrire({ [k]: v }).then(r => plDire(msgJ, r.ok ? 'Réglage enregistré.' : r.error));
  const aPropos = plGroupe('À propos de cette version', [
    plLigne('Numéro de version', 'La version installée de Truck & Coach Hub' + (plEstDiamond() ? ' Diamond.' : '.'), pbControle({ type: 'version' }, 'Numéro de version')),
  ]);
  plGroupes(page, [
    plGroupe('Journaux', [
      plLigne('Enregistrer un journal', jOk ? 'Garde une trace de ce que fait l’appli, pour comprendre un problème. Rien ne quitte ton PC.' : plIndispo(),
        plSwitch('Enregistrer un journal', jOk, (v) => pref('journal')(v), { off: !jOk, id: 'avJournal' }), { off: !jOk }),
      plLigne('Niveau de détail', 'Normal suffit presque toujours.',
        plSegments('Niveau de détail', [['erreurs', 'Erreurs'], ['normal', 'Normal'], ['detaille', 'Détaillé']], 'normal', pref('journalNiveau'), { off: !jOk, id: 'avNiveau' }), { off: !jOk }),
      plLigne('Durée de conservation', 'Les journaux plus anciens sont effacés.',
        plListe('Durée de conservation', [[7, '7 jours'], [30, '30 jours'], [90, '90 jours']], 7, v => pref('journalJours')(Number(v)), { off: !jOk, id: 'avJours' }), { off: !jOk }),
      plLigne('Ouvrir le dossier des journaux', 'Pour les joindre à un message au support.', [msgJ,
        plBouton('Ouvrir le dossier', async () => { const r = await plTel('locaux.ouvrirDossier')('journaux'); if (!r.ok) plDire(msgJ, r.error); }, { off: !jOk })], { off: !jOk }),
    ]),
    plGroupe('Diagnostic', [
      plLigne('Créer un rapport de diagnostic', dOk ? 'Un fichier texte avec la version de l’appli, le système, l’état du plugin et les derniers journaux. Ta clé Steam, tes identifiants et ton pseudo n’y sont jamais.' : plIndispo(), [msgD,
        plBouton('Créer le rapport', async () => {
          plDire(msgD, 'Choisis où enregistrer le rapport…');
          const avec = plGet('avance.diagReglages');
          const r = await plTel('locaux.diagnostic')(avec, avec ? doInterface() : {});
          plDire(msgD, !r.ok ? r.error : r.data ? `Rapport enregistré : ${r.data.fichier}.` : 'Rapport annulé.');
        }, { off: !dOk })], { off: !dOk }),
      plLigne('Inclure tes réglages', 'Ajoute tes réglages au rapport (sans clé, sans identifiant, sans pseudo).',
        plSwitch('Inclure tes réglages', plGet('avance.diagReglages'), v => plSet('avance.diagReglages', v), { off: !dOk }), { off: !dOk }),
      plLigne('Tester la connexion au jeu', 'Vérifie que le plugin envoie bien les données à l’appli.', [plInfo('', 'avMsgT'),
        plBouton('Tester', async () => {
          plDire(document.getElementById('avMsgT'), 'Test en cours…');
          let sn = null, plugin = [];
          try { sn = await window.tel.snapshot(); } catch {}
          try { plugin = await window.tel.pluginStatus(); } catch {}
          const r = avTestConnexion(sn, plugin);
          plDire(document.getElementById('avMsgT'), r.texte);
          tchJournal(r.ok ? 'info' : 'erreur', 'Test de connexion au jeu : ' + r.texte);
        }, { off: !(window.tel && typeof window.tel.snapshot === 'function') })]),
    ]),
    aPropos,
    'Mode développeur',
    tdbGroupe(),
  ]);
  pbBrancherModeDev();
  PL_DEMARRAGES.push(() => {
    if (!plPrefs) return;
    const j = document.getElementById('avJournal'); if (j) j.checked = !!plPrefs.journal;
    const d = document.getElementById('avJours'); if (d) d.value = String(plPrefs.journalJours);
    document.querySelectorAll('#avNiveau button').forEach(b => { const on = b.dataset.v === plPrefs.journalNiveau; b.classList.toggle('on', on); b.setAttribute('aria-pressed', on ? 'true' : 'false'); });
  });
};
