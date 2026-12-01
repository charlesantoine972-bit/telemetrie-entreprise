# Notes de version — Truck & Coach Hub Diamond

Diamond est une appli séparée, en préparation. Ses notes sont ici, jamais dans celles de la version classique. Rubriques, dans cet ordre : Nouveautés, Améliorations, Changements, Corrections.

Numérotation : un numéro = une vraie étape ; les retouches prennent un troisième chiffre (0.8.1, 0.8.2…). Les préversions 0.1 à 0.7 sont regroupées ci-dessous en une seule note.

## Diamond 0.8 — en préparation

- La Marketplace est seulement dans la barre de gauche (Market), plus dans le menu ☰ ni dans le menu de l'espace du jeu.
- L'espace « Hub » s'appelle « Espace ETS2 » ou « Espace ATS » selon le jeu.
- Annonces vocales pour le car : « Prochain arrêt : … » à chaque arrêt, « Terminus : … » au dernier.

## Diamond 1.0 — en préparation

La première vraie version de Diamond : direction artistique unifiée et contrôle de toutes les pages. Suivi détaillé : `TABLEAU-DE-BORD.md`.

## Diamond 0.1 à 0.7 — 1er décembre 2026 · Préversions

Sept préversions de test, publiées du 28 novembre au 1er décembre 2026, regroupées ici. Elles forment la base de Diamond : une appli à part, en Rust (Tauri), qui s'installe à côté de la version normale et de la bêta, avec ses propres données.

**Nouveautés**

- Une appli à part, en Rust (Tauri) : l'écran d'accueil habituel, avec le choix entre ETS2 et ATS.
- Télémétrie complète : mission en cours, kilomètres chargés et à vide, historique des trajets, Feuille de route avec calendrier, rapports et dépenses.
- HUD par-dessus le jeu, comme dans la version normale.
- Espace Entreprise lu depuis ta sauvegarde : Vue d'ensemble, Flotte, Garages, Finances.
- Truck & Coach Tools : profils, bilan et vérification des sauvegardes, copies de secours, restauration, duplication, console, convoi, caméras, analyse des mods.
- Modification des sauvegardes : argent, XP, compétences, réparation, carburant, plaques, camion, garages, téléportation… Une copie de secours est faite juste avant.
- Page « Modes de jeu » (menu En jeu), six cartes à activer :
  - **Mode réaliste** : bloque Réparer, Carburant, Argent, XP et Compétences dans Truck & Coach Tools (pages Camions et Coach Tools cachées) ; chronotachygraphe complet, vitesse poids lourd, permis à points, surcharge, entretien, pneus, batterie, panne sèche, coûts estimés ;
  - **HUD** : afficher ou non le bandeau, et le personnaliser ;
  - **Éco-conduite**, **Confort des passagers** (car), **Annonces vocales**, **Carrière / comptabilité**.
- Dépenses : bloc « Rentabilité » (bénéfice, revenu et frais au km, consommation, amendes par type et par lieu).
- Débrief de fin de mission : note de conduite de A à E, bénéfice, trajet et durée.
- Paramètres locaux : Notifications, Raccourcis clavier, Langue & région, Audio, Gestion, Données & confidentialité, Avancé, préférences de mise à jour.
- Carte tirée des fichiers de ton jeu, avec ses DLC ; l'ancienne carte revient en secours si elle ne peut pas démarrer, avec la raison affichée.
- Plugin du jeu installé tout seul, bouton « Lancer » par Steam.
- News Steam, profil Steam, Discord, TruckersMP et compte (aperçu).
- Marketplace (aperçu).
- Mise à jour automatique depuis GitHub, sur un canal à part : Diamond ne prend jamais une version officielle ou bêta, et l'inverse non plus.
- Au premier lancement, l'historique de tes trajets est repris de la bêta (sinon de la version normale), sans toucher au fichier d'origine.
- Launcher à part (`Truck-and-Coach-Hub-Launcher.exe`) : les trois versions installées et leur test de vitesse.

**Améliorations**

- Paramètres : une seule entrée, et Retour ramène à la page d'où tu viens.
- Accessibilité : contrastes, textes indicatifs, couleurs des modes daltonisme et formes (✓ Réel, ⚑ Course, hachures) revus.
- Bilan d'une sauvegarde environ 7 fois plus rapide, sans programme extérieur.
- Fichiers (réglages, historique, clé Steam) protégés contre les coupures de courant.
- Sur le PC de Charles (benchmark, 3 essais) : fenêtre prête en 0,19 s au lieu de 0,65 s, 364 Mo de mémoire au lieu de 419 Mo, 113 Mo sur le disque au lieu de 272 Mo.

**Changements**

- Télémétrie s'appelle maintenant « Suivi de flotte » (espace Entreprise).
- L'interrupteur du HUD est dans la carte HUD de Modes de jeu.
- La clé Steam Web API est à ressaisir une fois dans Diamond.
- L'installateur fait environ 27 Mo : il contient Node, qui fait tourner la carte et l'analyse des mods.

**Corrections**

- Côtes de la carte tracées à partir du jeu lui-même : plus de route dans la mer ni de terre qui dépasse.
- Retour depuis Entreprise ne renvoie plus vers Paramètres en boucle.
- « Jeu en cours » s'affiche sur l'écran de choix du jeu ; pseudo lisible en thème clair.
- Boutons des outils (+1 M€, Tout au maximum…) qui ne faisaient rien.
- Fenêtre de confirmation : le reste de l'écran ne réagit plus pendant qu'elle est ouverte.
- Message clair quand la carte ne peut pas s'afficher, et quand le choix du dossier du jeu est annulé.
- État des mises à jour de nouveau affiché dans Settings → Mises à jour.
- Marketplace revenue par erreur dans le menu ☰ sous Windows.
