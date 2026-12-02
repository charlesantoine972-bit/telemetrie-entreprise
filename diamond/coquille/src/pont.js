// Pont Diamond : recrée `window.tel` (voir CONTRAT-NOYAU.md) au-dessus des commandes Rust.
// Injecté avant les scripts de la page (fenêtre principale et HUD, pas dans les iframes).
// Chaque fenêtre n'a le droit d'appeler que les commandes de sa capability (le HUD : aucune).
(() => {
  'use strict';
  const I = window.__TAURI_INTERNALS__;
  const MSG = 'Pas encore disponible dans Diamond.';
  // Un rejet venant de Rust est un simple texte : l'interface lit `e.message`.
  const erreur = (e) => Promise.reject(e instanceof Error ? e : new Error(typeof e === 'string' ? e : (e && e.message) || String(e)));
  // nom du contrat → [commande Rust, noms des paramètres dans l'ordre du contrat]
  const PRETES = {
    getSettings: ['parametres_lire'], setSettings: ['parametres_ecrire', 'patch'], setGame: ['parametres_jeu', 'game'],
    setGameKey: ['parametres_cle_jeu', 'game', 'key', 'value'], copyGameSettings: ['parametres_copier_jeu', 'from', 'to'],
    systemAccent: ['accent_systeme'], snapshot: ['telemetrie_instantane'], journal: ['telemetrie_journal'],
    telemetryCapabilities: ['telemetrie_capacites'], testHud: ['hud_test'],
    updateStatus: ['version_etat'], checkUpdate: ['version_verifier'], downloadUpdate: ['version_telecharger'], installUpdate: ['version_installer'],
    pluginStatus: ['plugin_etat'], installPlugin: ['plugin_installer'], chooseGameFolder: ['plugin_choisir'],
    launchGame: ['jeu_lancer', 'game'], openLink: ['lien_ouvrir', 'key'], gameContent: ['jeu_contenu'],
    steamNews: ['steam_actus', 'game'], integrationStatus: ['integration_etat'], setSteamApiKey: ['steam_cle_ecrire', 'key'],
    clearSteamApiKey: ['steam_cle_effacer'], steamProfile: ['steam_profil'], testDiscordPresence: ['discord_tester', 'id'],
    'acces.info': ['acces_info'], 'acces.session': ['acces_session'], 'acces.ranks': ['acces_rangs'],
    'acces.saveRank': ['acces_rang_ecrire', 'rank'], 'acces.deleteRank': ['acces_rang_supprimer', 'id'], 'acces.keys': ['acces_cles'],
    'acces.createKeys': ['acces_cles_creer', 'count', 'grant'], 'acces.revokeKey': ['acces_cle_revoquer', 'key'],
    'acces.redeem': ['acces_cle_utiliser', 'key'], 'acces.previewAs': ['acces_apercu', 'id'], 'acces.reset': ['acces_effacer'],
    'acces.vtc': ['acces_vtc'],
    'atelier.status': ['atelier_etat'], 'atelier.profiles': ['atelier_profils'], 'atelier.duplicate': ['atelier_dupliquer', 'id', 'name'],
    'atelier.analyze': ['atelier_analyser', 'id'], 'atelier.backup': ['atelier_copier', 'id'], 'atelier.restore': ['atelier_restaurer', 'id', 'name'],
    'atelier.deleteBackup': ['atelier_supprimer_copie', 'id', 'name'], 'atelier.deleteProfile': ['atelier_supprimer_profil', 'id'],
    'atelier.deletedProfiles': ['atelier_profils_supprimes'], 'atelier.purgeDeleted': ['atelier_purger', 'id'],
    'atelier.openBackups': ['atelier_ouvrir_copies'], 'atelier.consoleState': ['atelier_console', 'game'],
    'atelier.editorInfo': ['atelier_editeur'], 'atelier.slots': ['atelier_sauvegardes', 'id'], 'atelier.summary': ['atelier_bilan', 'id', 'slot'],
    'atelier.apply': ['atelier_modifier', 'id', 'slot', 'edits'], 'atelier.setConsole': ['atelier_regler_console', 'game', 'on'],
    'atelier.cams': ['atelier_cams', 'game'], 'atelier.copyConfig': ['atelier_copier_reglages', 'from', 'to', 'files'],
    'atelier.convoy': ['atelier_convoi', 'game'], 'atelier.setConvoy': ['atelier_regler_convoi', 'game', 'big'],
    'map.info': ['carte_info'], 'map.history': ['carte_historique'], 'map.selectTileset': ['carte_choisir', 'game'],
    'map.useLegacy': ['carte_ancienne', 'game'], 'map.cache': ['carte_cache'], 'map.clearCache': ['carte_vider_cache'],
    'tchMap.start': ['tchmap_demarrer'], 'tchMap.visible': ['tchmap_visible', 'on', 'opts'], 'tchMap.theme': ['tchmap_theme', 'theme'],
    'tchMap.jeuStatut': ['tchmap_statut', 'game'], 'tchMap.preparer': ['tchmap_preparer', 'game'], 'tchMap.annuler': ['tchmap_annuler'],
    'mods.analyser': ['mods_analyser', 'game'], 'mods.ouvrir': ['mods_ouvrir', 'quoi'],
    // Propres à Diamond : options des Paramètres qui marchent sur ce PC (app/fonctionnalites/parametres/locaux/).
    'locaux.preferences': ['locaux_preferences'], 'locaux.setPreferences': ['locaux_preferences_ecrire', 'patch'],
    'locaux.notifier': ['locaux_notifier', 'titre', 'corps'], 'locaux.alerteHud': ['locaux_alerte_hud', 'titre', 'corps', 'duree'],
    'locaux.stockage': ['locaux_stockage'], 'locaux.nettoyer': ['locaux_nettoyer'], 'locaux.ouvrirDossier': ['locaux_ouvrir_dossier', 'quoi'],
    'locaux.exporter': ['locaux_exporter', 'quoi', 'interface'], 'locaux.importer': ['locaux_importer'],
    'locaux.importerConfirmer': ['locaux_importer_confirmer', 'interface'], 'locaux.copies': ['locaux_copies'],
    'locaux.restaurer': ['locaux_copie_restaurer', 'nom', 'interface'], 'locaux.journal': ['locaux_journal', 'niveau', 'corps'],
    'locaux.diagnostic': ['locaux_diagnostic', 'avecReglages', 'interface'],
    'locaux.exporterTableau': ['locaux_exporter_tableau', 'contenu']
  };
  // Abonnements : nom du contrat → événement émis par Rust.
  const EVENEMENTS = { onSettingsChanged: 'settings-changed', onSystemAccent: 'system-accent', onHud: 'hud',
    'mods.onProgression': 'mods-progression', 'tchMap.onProgression': 'tchmap-progression', 'locaux.onRaccourci': 'raccourci-jeu' };
  const appel = ([cmd, ...params]) => (...a) => {
    const args = {};
    params.forEach((p, i) => { args[p] = a[i] === undefined ? null : a[i]; });
    return I.invoke(cmd, args).catch(erreur);
  };
  // Comme listen() de @tauri-apps/api/event : le rappel reçoit la donnée (payload) ; renvoie de quoi se désabonner.
  const ecoute = (evenement) => (cb) => {
    const handler = I.transformCallback((e) => cb(e.payload));
    const id = I.invoke('plugin:event|listen', { event: evenement, target: { kind: 'Any' }, handler }).catch(() => null);
    return () => {
      id.then((eventId) => {
        if (eventId == null) return;
        try { window.__TAURI_EVENT_PLUGIN_INTERNALS__.unregisterListener(evenement, eventId); } catch {}
        I.invoke('plugin:event|unlisten', { event: evenement, eventId }).catch(() => {});
      });
    };
  };
  // Adresse des tuiles de l'ancienne carte : WebView2 (Windows) sert les protocoles de Tauri sous http://<nom>.localhost/.
  Object.defineProperty(window, 'TCH_TUILES', { value: /Windows/.test(navigator.userAgent) ? 'http://tchmap.localhost/' : 'tchmap://', writable: false });
  const absent = () => () => Promise.resolve({ ok: false, error: MSG, diamond: 'indisponible' });
  const CONTRAT = {
    '': ['snapshot', 'journal', 'pluginStatus', 'installPlugin', 'chooseGameFolder', 'getSettings', 'setSettings', 'setGame',
      'setGameKey', 'copyGameSettings', 'steamNews', 'integrationStatus', 'setSteamApiKey', 'clearSteamApiKey', 'steamProfile',
      'testDiscordPresence', 'systemAccent', 'updateStatus', 'checkUpdate', 'downloadUpdate', 'installUpdate', 'launchGame',
      'openLink', 'testHud', 'gameContent', 'telemetryCapabilities', 'onSettingsChanged', 'onSystemAccent', 'onHud'],
    mods: ['analyser', 'ouvrir', 'onProgression'],
    tchMap: ['start', 'visible', 'theme', 'jeuStatut', 'preparer', 'annuler', 'onProgression'],
    acces: ['info', 'session', 'ranks', 'saveRank', 'deleteRank', 'keys', 'createKeys', 'revokeKey', 'redeem', 'previewAs', 'reset', 'vtc'],
    map: ['info', 'selectTileset', 'useLegacy', 'history', 'cache', 'clearCache'],
    atelier: ['status', 'profiles', 'duplicate', 'analyze', 'backup', 'restore', 'deleteBackup', 'deleteProfile', 'deletedProfiles',
      'purgeDeleted', 'openBackups', 'consoleState', 'editorInfo', 'slots', 'summary', 'apply', 'setConsole', 'cams', 'copyConfig',
      'convoy', 'setConvoy'],
    locaux: ['preferences', 'setPreferences', 'notifier', 'alerteHud', 'stockage', 'nettoyer', 'ouvrirDossier', 'exporter', 'importer',
      'importerConfirmer', 'copies', 'restaurer', 'journal', 'diagnostic', 'onRaccourci']
  };
  const tel = {};
  for (const [groupe, noms] of Object.entries(CONTRAT)) {
    const cible = groupe ? (tel[groupe] = {}) : tel;
    for (const nom of noms) {
      const complet = groupe ? groupe + '.' + nom : nom;
      cible[nom] = EVENEMENTS[complet] ? ecoute(EVENEMENTS[complet]) : PRETES[complet] ? appel(PRETES[complet]) : absent();
      Object.freeze(cible[nom]);
    }
    if (groupe) Object.freeze(cible);
  }
  Object.defineProperty(window, 'tel', { value: Object.freeze(tel), writable: false, configurable: false });
})();
