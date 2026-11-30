// Marketplace dans Diamond (demande de Charles) : toujours visible dans la barre globale et dans le menu de la page
// principale (sous Entreprise), retirée du menu des espaces. Injecté par la coquille, fenêtre principale seulement.
// Tout est déjà dans l'appli (accroches .seulement-diamond, commun/structure.css) : ce script ne fait que dire
// « c'est Diamond ». Plus de déplacement d'éléments ni de recherche de textes.
document.documentElement.dataset.edition = 'diamond';
