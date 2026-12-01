# Notes de version — Truck & Coach Hub Diamond

Diamond est une appli séparée, en préparation. Ses notes sont ici, jamais dans celles de la version classique. Rubriques, dans cet ordre : Nouveautés, Améliorations, Changements, Corrections.

## Diamond 1.0 — en préparation

La première vraie version de Diamond. Elle regroupera les corrections des audits du 29 novembre, l'accessibilité, des Paramètres simplifiés, la modification des sauvegardes, le panneau « Modes de jeu » avec le Mode réaliste (chronotachygraphe, usure de la batterie), les Dépenses « rentabilité » et le débrief de fin de mission. Suivi détaillé : `TABLEAU-DE-BORD.md`.

## Diamond 0.7 — 1er décembre 2026 · Préversion

Modes de jeu complets et tous les paramètres locaux.

**Nouveautés**

- Modes de jeu : six cartes à activer, chacune marquée « Règles » ou « Affichage » : Mode réaliste, HUD, Éco-conduite, Confort des passagers, Annonces vocales, Carrière / comptabilité.
- Mode réaliste : chronotachygraphe complet (pauses fractionnées, 10 h deux fois par semaine, 56 h par semaine, 90 h sur deux semaines, repos), vitesse poids lourd, permis à points, surcharge, entretien périodique, pneus, panne sèche, coûts estimés (carburant, salaire, assurance). Rien n'est calculé quand il est désactivé.
- Mode réaliste actif : les pages Camions et Coach Tools disparaissent de Truck & Coach Tools.
- Paramètres : Notifications, Raccourcis clavier, Langue & région (formats), Audio, Gestion, Données & confidentialité, Avancé et préférences de mise à jour fonctionnent. Seules les options liées au compte en ligne restent « Bientôt ».

**Changements**

- L'interrupteur du HUD est dans la carte HUD de Modes de jeu ; la page HUD s'ouvre avec « Personnaliser ».

**Corrections**

- La Marketplace revenait dans le menu ☰ sous Windows : elle est de nouveau dans le menu principal.
- L'état des mises à jour ne s'affichait plus dans Settings → Mises à jour.

## Diamond 0.6 — 1er décembre 2026 · Préversion

Une étape vers la 1.0 : les corrections des audits, la modification des sauvegardes et le Mode réaliste.

**Nouveautés**

- Truck & Coach Tools modifie enfin tes sauvegardes : argent, XP, compétences, réparation, carburant, plaques, camion, garages, téléportation… Une copie de secours est faite juste avant.
- Page « Modes de jeu » (menu En jeu) avec le Mode réaliste, réglé séparément pour ETS2 et ATS : il bloque Réparer, Carburant, Argent, XP et Compétences dans Truck & Coach Tools, et ajoute un chronotachygraphe (4 h 30 de conduite, pause de 45 min, 9 h par jour, infractions) et l'usure de la batterie.
- Dépenses : bloc « Rentabilité » (bénéfice, revenu et frais au km, consommation, amendes par type et par lieu).
- Débrief de fin de mission : note de conduite de A à E, bénéfice, trajet et durée.

**Améliorations**

- Paramètres : une seule entrée, et Retour ramène à la page d'où tu viens.
- Contrastes, textes indicatifs, couleurs des modes daltonisme et formes (✓ Réel, ⚑ Course, hachures) revus pour l'accessibilité.
- Les notes de version de Diamond s'affichent dans l'appli.

**Changements**

- Télémétrie s'appelle maintenant « Suivi de flotte » (espace Entreprise).

**Corrections**

- Retour depuis Entreprise ne renvoie plus vers Paramètres en boucle.
- « Jeu en cours » s'affiche sur l'écran de choix du jeu ; pseudo lisible en thème clair.
- « Diamond 0.5 » au lieu de « vDiamond 0.5 » dans Mises à jour.
- Boutons des outils (+1 M€, Tout au maximum…) qui ne faisaient rien.
- Fenêtre de confirmation : le reste de l'écran ne réagit plus pendant qu'elle est ouverte.
- Message clair quand la carte ne peut pas s'afficher ; message quand le choix du dossier du jeu est annulé.

## Diamond 0.1 à 0.5 — 28 et 29 novembre 2026 · Préversions

Cinq préversions de test, publiées en deux jours, qui forment ensemble la base de Diamond. Elles s'installent à côté de la version normale et de la bêta, avec leurs propres données.

**Nouveautés**

- Une appli à part, en Rust (Tauri) : l'écran d'accueil habituel, avec le choix entre ETS2 et ATS.
- Télémétrie complète : mission en cours, kilomètres chargés et à vide, historique des trajets, Feuille de route avec calendrier, rapports et dépenses.
- HUD par-dessus le jeu, comme dans la version normale.
- Réglages enregistrés, séparés pour ETS2 et ATS.
- Truck & Coach Tools : liste des profils, bilan et vérification des sauvegardes, copies de secours, restauration, duplication, console, convoi, caméras.
- Espace Entreprise lu depuis ta sauvegarde : Vue d'ensemble, Flotte, Garages, Finances.
- Plugin du jeu installé tout seul, bouton « Lancer » par Steam.
- News Steam, profil Steam, Discord, TruckersMP et compte (aperçu).
- Carte tirée des fichiers de ton jeu, avec ses DLC ; l'ancienne carte revient en secours si elle ne peut pas démarrer, avec la raison affichée.
- Analyse des mods.
- Mise à jour automatique depuis GitHub, comme la bêta : Diamond ne prend jamais une version officielle ou bêta, et l'inverse non plus.
- Marketplace dans la barre de l'accueil et dans le menu principal.
- Au premier lancement, l'historique de tes trajets est repris de la bêta (sinon de la version normale), sans toucher au fichier d'origine.
- Launcher à part (`Truck-and-Coach-Hub-Launcher.exe`) : les trois versions installées et leur benchmark.

**Améliorations**

- Bilan d'une sauvegarde environ 7 fois plus rapide, sans programme extérieur.
- Fichiers (réglages, historique, clé Steam) protégés contre les coupures de courant.
- Sur le PC de Charles (benchmark, 3 essais) : fenêtre prête en 0,19 s au lieu de 0,65 s, 364 Mo de mémoire au lieu de 419 Mo, 113 Mo sur le disque au lieu de 272 Mo.

**Changements**

- La clé Steam Web API est à ressaisir une fois dans Diamond.
- L'installateur fait environ 27 Mo : il contient Node, qui fait tourner la carte et l'analyse des mods.

**Corrections**

- Côtes de la carte tracées à partir du jeu lui-même : plus de route dans la mer ni de terre qui dépasse.

**Ce qui manque encore**

- La modification d'une sauvegarde (argent, XP, outils du camion…).
- Plusieurs défauts relevés par les audits du 29 novembre : voir `TABLEAU-DE-BORD.md`.
