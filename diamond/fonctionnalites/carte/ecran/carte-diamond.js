// Écran Carte propre à Diamond (la version classique n'est pas touchée) : injecté par la coquille dans
// la fenêtre principale seulement, après le pont, avant les scripts de la page.
// - Une seule carte : celle tirée des fichiers du jeu (TCH Map), toujours à jour. L'ancienne carte
//   (tuiles téléchargées, figées en ETS2 1.49 / ATS 1.48) n'est plus affichée.
// - Page allégée : la carte prend toute la place ; destination, km et temps restants dans un encart ;
//   la préparation de la carte du jeu en bas de la carte ; « Fichiers du jeu et DLC » passe dans
//   Paramètres → Jeu & plugin.
(() => {
  'use strict';
  // Avant les scripts de la page : la carte choisie est toujours celle du jeu.
  try { localStorage.setItem('tch.mapEngine', JSON.stringify('tch')); } catch {}

  const CSS = `
#v-cartePerso #mapEngine, #v-cartePerso .lside, #v-cartePerso #lmap { display: none !important; }
#v-cartePerso .lwrap { grid-template-columns: 1fr; }
#v-cartePerso .lmap { height: calc(100vh - 120px); }
#v-cartePerso #mapNote { visibility: hidden; }
#v-cartePerso #mapNote.dmd-voir { visibility: visible; display: block; }
#v-cartePerso .lmap .tchprep { position: absolute; z-index: 500; left: 12px; right: 12px; bottom: 12px; margin: 0;
  padding: 10px 14px; border-radius: 12px; background: color-mix(in srgb, var(--panel) 94%, transparent);
  box-shadow: 0 4px 14px rgba(0,0,0,.25); }
.dmd-encart { bottom: auto; top: 60px; right: 12px; flex-direction: column; gap: 2px !important; min-width: 190px; max-width: 240px;
  padding: 10px 14px; border-radius: 12px; border: 1px solid var(--line); background: color-mix(in srgb, var(--panel) 94%, transparent);
  box-shadow: 0 4px 14px rgba(0,0,0,.2); }
.dmd-encart h2 { font-size: var(--fs-corps, 15px); margin: 0 0 4px; }
#v-cartePerso .dmd-encart .k { display: flex; flex-direction: row; align-items: baseline; justify-content: space-between; gap: 12px; padding: 3px 0; font-size: var(--fs-meta, 13px); }
#v-cartePerso .dmd-encart .k span:first-child { color: var(--muted); font-size: var(--fs-meta, 13px); }
#v-cartePerso .dmd-encart .k span:last-child { font-size: var(--fs-corps, 15px); font-weight: 600; text-align: right; }
#v-cartePerso .dmd-encart.dmd-vide .k { display: none; }
#oc-jeu .dmd-contenu > .between > b { display: none; }
#oc-jeu .dmd-contenu > .between { justify-content: flex-start; margin-bottom: 8px; }`;

  function amenager() {
    const style = document.createElement('style');
    style.textContent = CSS;
    document.head.appendChild(style);

    // « Fichiers du jeu et DLC » : réglage du jeu, pas une information de carte.
    const contenu = document.getElementById('contentPanel'), jeu = document.getElementById('oc-jeu');
    if (contenu && jeu) {
      const groupe = document.createElement('div');
      groupe.className = 'optgroup';
      const titre = document.createElement('h3');
      titre.textContent = 'Fichiers du jeu et DLC';
      contenu.className = 'setrow col dmd-contenu';
      contenu.removeAttribute('style');
      groupe.append(titre, contenu);
      jeu.appendChild(groupe);
    }

    const lmap = document.querySelector('#v-cartePerso .lmap');
    if (!lmap) return;
    // Préparation de la carte du jeu : posée en bas de la carte au lieu d'une ligne entière.
    const prep = document.getElementById('tchPrep');
    if (prep) lmap.appendChild(prep);

    // Encart : la mission en 3 informations (les éléments gardent leurs id, carte.js continue de les remplir).
    const encart = document.createElement('div');
    encart.className = 'ovl dmd-encart';
    const titreMission = document.getElementById('mapJobTitle');
    if (titreMission) encart.appendChild(titreMission);
    for (const id of ['mapDest', 'mapLeft', 'mapTime']) {
      const ligne = document.getElementById(id) && document.getElementById(id).parentElement;
      if (ligne) encart.appendChild(ligne);
    }
    lmap.appendChild(encart);
    const majEncart = () => encart.classList.toggle('dmd-vide', !!titreMission && /Pas de mission/i.test(titreMission.textContent));
    if (titreMission) new MutationObserver(majEncart).observe(titreMission, { childList: true, characterData: true, subtree: true });
    majEncart();

    // Message sous la carte : seulement si la carte du jeu ne peut pas démarrer (pas les erreurs de l'ancienne carte).
    const note = document.getElementById('mapNote');
    if (note) {
      const majNote = () => note.classList.toggle('dmd-voir', /^Nouvelle carte indisponible/.test(note.textContent));
      new MutationObserver(majNote).observe(note, { childList: true, characterData: true, subtree: true });
    }
  }
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', amenager);
  else amenager();
})();
