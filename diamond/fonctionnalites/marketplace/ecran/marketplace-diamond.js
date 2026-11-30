// Marketplace dans Diamond (demande de Charles) : toujours visible dans la barre de l'accueil et dans le
// menu de la page principale (sous Entreprise), retirée du menu burger. Injecté par la coquille, fenêtre principale
// seulement ; la version classique n'est pas touchée.
(() => {
  'use strict';
  function amenager() {
    // Barre de gauche de l'accueil (Game, News, Market…) : Market toujours visible, plus « en préparation ».
    const rail = document.querySelector('.railbtn[data-rail="market"]');
    if (rail) rail.classList.remove('is-soon');
    const tuile = document.querySelector('#spacePanel [data-side-btn="market"]');
    const ent = document.getElementById('navEntBtn');
    if (!tuile || !ent) return;
    // Le burger n'affiche plus la Marketplace ; la tuile reste dans la page (cachée) pour garder son action.
    tuile.hidden = true;
    tuile.classList.remove('is-soon');
    tuile.style.display = 'none';
    const bouton = document.createElement('button');
    bouton.className = 'navbtn navspace';
    bouton.type = 'button';
    bouton.id = 'navMarketBtn';
    const icone = tuile.querySelector('svg');
    if (icone) bouton.appendChild(icone.cloneNode(true));
    const nom = document.createElement('span');
    nom.textContent = 'Marketplace';
    bouton.appendChild(nom);
    bouton.addEventListener('click', () => tuile.click());
    ent.after(bouton);
    // Retour à la page principale depuis la Marketplace (le burger n'y mène plus).
    const nav = document.getElementById('navMarket'), modele = document.getElementById('entBack');
    if (nav && modele) {
      const retour = modele.cloneNode(true);
      retour.id = 'mkBack';
      retour.addEventListener('click', () => { if (typeof window.go === 'function') window.go('accueil'); });
      const sep = document.createElement('div');
      sep.className = 'navsep';
      sep.setAttribute('aria-hidden', 'true');
      nav.prepend(retour, sep);
    }
  }
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', amenager);
  else amenager();
})();
