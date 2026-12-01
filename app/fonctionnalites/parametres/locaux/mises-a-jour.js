/* Paramètres → Mises à jour → « Préférences de mise à jour » (fonctionnel).
   Diamond : réglages lus par le cœur Rust (recherche toutes les 30 min, téléchargement automatique,
   installation silencieuse à la fermeture). Version classique : seul le téléchargement automatique est
   réglable (fait par l'interface) ; la recherche reste automatique et l'installation se fait au clic. */

PL_PAGES.maj = () => {
  const page = document.getElementById('oc-maj'); if (!page) return;
  const ancien = plGroupeExistant(page, 'Préférences de mise à jour'); if (!ancien) return;
  const diamond = !!plTel('locaux.setPreferences');
  const beta = /-beta/i.test(new URLSearchParams(location.search).get('v') || '');
  const msg = plInfo('', 'majMsg');
  const pref = (k, id, defaut, desc) => plSwitch(desc, defaut, async (v, i) => {
    const r = await plPrefsEcrire({ [k]: v });
    if (!r.ok) i.checked = !v;
    plDire(msg, r.ok ? 'Réglage enregistré.' : r.error);
  }, { id });
  const canal = diamond ? 'Diamond' : beta ? 'Bêta' : 'Officiel';
  const groupe = plGroupe('Préférences de mise à jour', [
    plLigne('Canal de mise à jour', diamond ? 'Diamond a son propre canal : seules les versions Diamond lui sont proposées, jamais la bêta ni la version officielle.'
      : 'Officiel : versions stables. Bêta : les nouveautés plus tôt. La bêta est une appli séparée (Interface → Programme bêta) : le canal suit l’appli installée.',
      plListe('Canal de mise à jour', [[canal, canal]], canal, null, { off: true })),
    plLigne('Rechercher automatiquement', diamond ? 'Au démarrage puis toutes les 30 minutes. Coupé, l’appli ne cherche qu’au clic sur « Rechercher une mise à jour ».'
      : 'La version classique cherche toujours toute seule, au démarrage puis toutes les 30 minutes.',
      diamond ? pref('majRecherche', 'majRecherche', true, 'Rechercher automatiquement') : plSwitch('Rechercher automatiquement', true, null, { off: true }), { off: !diamond }),
    plLigne('Télécharger automatiquement', 'Télécharge la mise à jour dès qu’elle est trouvée, sans attendre ton clic. L’empreinte du fichier est toujours vérifiée.',
      diamond ? pref('majTelechargement', 'majTelechargement', false, 'Télécharger automatiquement')
        : plSwitch('Télécharger automatiquement', plGet('maj.telechargerAuto'), v => { plSet('maj.telechargerAuto', v); plDire(msg, 'Réglage enregistré.'); }, { off: !(window.tel && window.tel.downloadUpdate) })),
    plLigne('Installer à la fermeture de l’appli', diamond ? 'Installe la mise à jour téléchargée quand tu fermes l’appli, jamais pendant que tu joues.'
      : 'Pas disponible dans la version classique : la mise à jour s’installe quand tu cliques sur « Installer et fermer ».',
      [msg, diamond ? pref('majFermeture', 'majFermeture', false, 'Installer à la fermeture de l’appli') : plSwitch('Installer à la fermeture de l’appli', false, null, { off: true })], { off: !diamond }),
  ]);
  ancien.replaceWith(groupe);
  PL_DEMARRAGES.push(() => { if (plPrefs) for (const k of ['majRecherche', 'majTelechargement', 'majFermeture']) { const i = document.getElementById(k); if (i) i.checked = !!plPrefs[k]; } });
};
