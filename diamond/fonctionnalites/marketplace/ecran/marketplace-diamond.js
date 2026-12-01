// Marketplace dans Diamond (demande de Charles) : toujours visible dans la barre globale et dans le menu de la page
// principale (sous Entreprise), retirée du menu des espaces. Injecté par la coquille, fenêtre principale seulement.
// Tout est déjà dans l'appli (accroches .seulement-diamond, commun/structure.css) : ce script ne fait que dire
// « c'est Diamond ». Plus de déplacement d'éléments ni de recherche de textes.
// Ce script tourne AVANT que la page existe. Sous Windows (WebView2), <html> n'est pas encore créé à ce moment-là :
// on attend son apparition (sinon la marque n'était jamais posée et la Marketplace revenait dans le menu ☰).
(() => {
  const poser = () => { const h = document.documentElement; if (h) h.dataset.edition = 'diamond'; return !!h; };
  if (poser()) return;
  const o = new MutationObserver(() => { if (poser()) o.disconnect(); });
  o.observe(document, { childList: true, subtree: true });
  document.addEventListener('DOMContentLoaded', () => { poser(); o.disconnect(); }, { once: true });
})();
