// Pont Diamond : recrée `window.tel` (voir CONTRAT-NOYAU.md) au-dessus des commandes Rust.
// Injecté avant les scripts de la page principale seulement (pas dans les iframes).
// Les fonctions pas encore portées répondent « pas encore disponible » sans planter.
(() => {
  'use strict';
  const MSG = 'Pas encore disponible dans Diamond.';
  const appel = (cmd) => () => window.__TAURI_INTERNALS__.invoke(cmd);
  // Réponse neutre, de la forme que l'interface attend quand cette forme est simple.
  const REPLIS = {
    pluginStatus: [], systemAccent: null, journal: { days: {}, jobs: [] },
    integrationStatus: { steamKeyConfigured: false, discordClientId: '' }, 'acces.info': { permissions: [] }
  };
  const absent = (nom) => () => Promise.resolve(nom in REPLIS ? REPLIS[nom] : { ok: false, error: MSG, diamond: 'indisponible' });
  const abonnement = () => () => () => {};
  // Fonctions déjà branchées sur le noyau Rust (dossier fonctionnalites/ de Diamond).
  const PRETES = { getSettings: 'parametres_lire', snapshot: 'telemetrie_instantane', updateStatus: 'version_etat' };
  const CONTRAT = {
    '': ['snapshot', 'journal', 'pluginStatus', 'installPlugin', 'chooseGameFolder', 'getSettings', 'setSettings', 'setGame',
      'setGameKey', 'copyGameSettings', 'steamNews', 'integrationStatus', 'setSteamApiKey', 'clearSteamApiKey', 'steamProfile',
      'testDiscordPresence', 'systemAccent', 'updateStatus', 'checkUpdate', 'downloadUpdate', 'installUpdate', 'launchGame',
      'openLink', 'testHud', 'gameContent', 'telemetryCapabilities', '~onSettingsChanged', '~onSystemAccent', '~onHud'],
    mods: ['analyser', 'ouvrir', '~onProgression'],
    tchMap: ['start', 'visible', 'theme', 'jeuStatut', 'preparer', 'annuler', '~onProgression'],
    acces: ['info', 'session', 'ranks', 'saveRank', 'deleteRank', 'keys', 'createKeys', 'revokeKey', 'redeem', 'previewAs', 'reset', 'vtc'],
    map: ['info', 'selectTileset', 'useLegacy', 'history', 'cache', 'clearCache'],
    atelier: ['status', 'profiles', 'duplicate', 'analyze', 'backup', 'restore', 'deleteBackup', 'deleteProfile', 'deletedProfiles',
      'purgeDeleted', 'openBackups', 'consoleState', 'editorInfo', 'slots', 'summary', 'apply', 'setConsole', 'cams', 'copyConfig',
      'convoy', 'setConvoy']
  };
  const tel = {};
  for (const [groupe, noms] of Object.entries(CONTRAT)) {
    const cible = groupe ? (tel[groupe] = {}) : tel;
    for (const brut of noms) {
      const nom = brut.replace('~', ''), complet = groupe ? groupe + '.' + nom : nom;
      cible[nom] = brut.startsWith('~') ? abonnement() : PRETES[complet] ? appel(PRETES[complet]) : absent(complet);
      Object.freeze(cible[nom]);
    }
    if (groupe) Object.freeze(cible);
  }
  Object.defineProperty(window, 'tel', { value: Object.freeze(tel), writable: false, configurable: false });
})();
