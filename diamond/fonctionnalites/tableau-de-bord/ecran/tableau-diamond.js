// Tableau de bord du développement (diamond/TABLEAU-DE-BORD.md, converti à la compilation par coquille/build.rs) :
// fenêtre principale seulement, avant les scripts de la page. Lu par Paramètres → Avancé (mode développeur),
// app/fonctionnalites/parametres/locaux/tableau.js. La version classique n'a pas window.TCH_TABLEAU.
(() => {
  'use strict';
  const TABLEAU = __TABLEAU_DIAMOND__;
  Object.defineProperty(window, 'TCH_TABLEAU', { value: Object.freeze(TABLEAU), writable: false, configurable: false });
})();
