// Notes de version et mises à jour propres à Diamond (fenêtre principale seulement, avant les scripts de la page).
// - Les notes affichées partout dans l'appli (Paramètres → Mises à jour, Nouveautés, Actus → L'appli) sont celles
//   de Diamond (NOTES-VERSION.md, converti à la compilation), jamais celles de la version classique.
// - « Programme bêta » n'a pas de sens dans Diamond (canal à part) : la ligne est masquée.
(() => {
  'use strict';
  const NOTES = __NOTES_DIAMOND__;
  // data/notes-version.js (commun) affecte window.NOTES_VERSION / NOTES_BETA : ses valeurs sont ignorées ici.
  for (const [nom, valeur] of [['NOTES_VERSION', NOTES], ['NOTES_BETA', []]]) {
    Object.defineProperty(window, nom, { get: () => valeur, set: () => {}, configurable: false });
  }
  const style = document.createElement('style');
  style.textContent = '#betaRow, #betaDlRow, #notesSeg { display: none !important; }';
  if (document.head) document.head.appendChild(style);
  else document.addEventListener('DOMContentLoaded', () => document.head.appendChild(style));
})();
