# Notes de version — Truck & Coach Hub Diamond

Diamond est une appli séparée, en préparation. Ses notes sont ici, jamais dans celles de la version classique. Rubriques, dans cet ordre : Nouveautés, Améliorations, Changements, Corrections. Une note par étape.

## Diamond 0.5 — 29 novembre 2026 · La carte revient, la Marketplace aussi

**Nouveautés**

- La Marketplace est dans la barre de l'accueil (« Market ») et dans le menu de la page principale, sous Entreprise. Elle n'est plus dans le menu ☰.
- Au premier lancement, Diamond reprend l'historique de tes trajets de la version bêta (sinon de la version normale) : Feuille de route, Dépenses, Calendrier et Rapports ne partent plus de zéro. Le fichier d'origine n'est jamais modifié.

**Corrections**

- Carte du jeu : les côtes suivent enfin les routes. Elles sont tracées à partir du jeu lui-même (routes, villes, zones) et non plus des vraies côtes déformées : plus de route dans la mer ni de terre qui dépasse (Angleterre, Espagne, Scandinavie…). Les vraies mers et les lacs restent de l'eau. La carte se reprépare toute seule une fois après la mise à jour (quelques minutes).
- Carte : si la carte du jeu ne peut pas démarrer, l'ancienne carte revient en secours, avec les villes, au lieu d'un écran vide. La raison s'affiche en rouge sur la carte pour qu'on puisse la réparer.

## Diamond 0.4 — 29 novembre 2026 · Mise à jour automatique

**Nouveautés**

- Diamond se met à jour tout seul, comme la bêta : il regarde les nouvelles versions de Diamond sur GitHub au démarrage puis toutes les 30 minutes. Quand il en trouve une, le bouton « Mettre à jour » la télécharge, puis « Installer et fermer » l'installe sans fenêtre et rouvre Diamond.
- Diamond ne prend jamais une version officielle ou bêta pour une mise à jour, et l'officielle et la bêta ne prennent jamais Diamond.

**Corrections**

- Carte sous Windows : les fichiers de la carte sont désormais donnés à Node sous la forme habituelle « C:\… », ce qui pouvait l'empêcher de démarrer.

**À savoir**

- Cette version-ci s'installe encore à la main (Diamond 0.3 ne savait pas se mettre à jour). Les suivantes arriveront toutes seules.

## Diamond 0.3 — 29 novembre 2026 · Une seule carte, toujours à jour

**Changements**

- Il n'y a plus qu'une carte : celle tirée des fichiers de ton jeu. Elle suit ta version du jeu et tes DLC, et se met à jour toute seule. L'ancienne carte (images d'ETS2 1.49 / ATS 1.48, téléchargées sur Internet) n'est plus affichée.
- La page Carte est allégée : la carte prend toute la place, la destination, les km et le temps restants sont dans un petit encart, et l'avancement de la préparation de la carte s'affiche en bas.
- « Fichiers du jeu et DLC » passe dans Paramètres → Jeu & plugin.

**À savoir**

- La première fois, la carte du jeu se prépare en quelques minutes (Diamond doit trouver ton jeu : sinon, Paramètres → Jeu & plugin → « Choisir le dossier du jeu… »). En attendant, la carte montre les villes approximatives.

## Diamond 0.2 — 29 novembre 2026 · Presque tout est là

Prototype de test. Pas de Release : l'installateur se télécharge depuis l'onglet Actions de GitHub.

**Nouveautés**

- La télémétrie est complète : mission en cours, kilomètres chargés et à vide, historique de tes trajets, Feuille de route avec le calendrier, les rapports et les dépenses.
- Le HUD s'affiche par-dessus le jeu, comme dans la version normale.
- Tes réglages s'enregistrent : thème, unités, limites de vitesse, réglages séparés pour ETS2 et ATS.
- L'Atelier arrive : liste des profils, bilan d'une sauvegarde, vérification des sauvegardes abîmées, copies de secours, restauration, duplication, console, convoi, caméras.
- L'espace Entreprise lit ta sauvegarde : Vue d'ensemble, Flotte, Garages, Finances.
- Le plugin s'installe dans le jeu, et le bouton « Lancer » démarre le jeu par Steam.
- News Steam, profil Steam, Discord, TruckersMP et compte (aperçu) sont disponibles.
- La carte est disponible, l'ancienne comme la nouvelle, avec la préparation de la carte du jeu. L'analyse des mods aussi.

**Améliorations**

- Le bilan d'une sauvegarde s'affiche beaucoup plus vite (environ 7 fois).
- Plus de programme extérieur pour lire les sauvegardes.
- Tes fichiers (réglages, historique, clé Steam) ne peuvent plus être abîmés par une coupure de courant.

**Changements**

- La clé Steam Web API est à ressaisir une fois dans Diamond.
- L'installateur passe à environ 27 Mo : il contient Node, le petit programme qui fait tourner la carte et l'analyse des mods.

**Ce qui manque encore par rapport à la version classique**

- La modification d'une sauvegarde (argent, XP, outils du camion…), prévue dans Diamond 0.3.
- La mise à jour automatique, prévue dans Diamond 0.4.

**Mesures sous Windows**

- Mémoire : pareille que la version normale (367 Mo contre 353 Mo à l'ouverture).
- Taille : environ 14 fois plus petite (27 Mo d'installateur contre 378 Mo installés).

## Diamond 0.1 — 28 novembre 2026 · Premier prototype

Prototype de test, pas encore installable comme une vraie version (pas de Release).

**Nouveautés**

- Première version de Truck & Coach Hub Diamond : une appli à part, qui s'installe à côté de la version normale et de la bêta, avec ses propres données.
- Tu retrouves l'écran d'accueil habituel, avec le choix entre ETS2 et ATS.
- La télémétrie marche : quand le jeu tourne, l'appli le détecte, ouvre la page Télémétrie et affiche ta vitesse, la limitation et ton carburant en direct.

**Améliorations**

- Appli beaucoup plus petite : un installateur d'environ 2 Mo, un programme d'environ 4,5 Mo au lieu de plus de 270 Mo.

**Ce qui manque encore par rapport à la version classique**

- La mission en cours, les kilomètres comptés et l'historique de tes trajets.
- L'enregistrement des réglages, le HUD par-dessus le jeu, la carte, les mods, l'atelier, les news, le compte et les mises à jour automatiques. Ces pages affichent « Pas encore disponible dans Diamond ».

**Gains mesurés**

- Taille : environ 60 fois plus petite.
- Mémoire : environ 360 Mo sous Windows une fois ouverte. La comparaison avec la version normale sur Windows sera donnée dans la note Diamond 0.2 ; sur l'ordinateur de test (Linux, sans carte graphique), pas de gain net en mémoire ni au démarrage.
