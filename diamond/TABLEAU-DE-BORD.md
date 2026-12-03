# Tableau de bord — Diamond

Fil conducteur de Diamond jusqu'à la 1.0 : la refonte et les deux audits du 29 novembre 2026 (test « QA », puis interface / direction artistique / accessibilité), plus les fonctionnalités décidées avec Charles. Rapport complet : le doc « Diamond — audit et feuille de route ».

**Règles**

- Ne faire que ce que Charles a demandé ; ne pas changer ce qui existe déjà dans l'appli sans son accord.
- Refonte de l'interface : l'espace **Entreprise** (Vue d'ensemble, Feuille de route, Flotte & chauffeurs, Garages, Finances, Suivi de flotte) ne bouge pas. Ni déplacement, ni réorganisation ; seulement des corrections si Charles le demande.

- Branche `diamond` seulement. Rien sur `main` ni `beta`, pas de PR.
- Un lot = un commit poussé, avec `cargo test --workspace` et `npm test` verts. Chaque point fait est coché ici, avec le commit.
- Une version n'est publiée que sur demande de Charles.
- Quand Charles dit « fais les fonctionnalités pas encore faites », partir de la section « État complet » ci-dessous (cases non cochées, dans l'ordre de priorité).
- Corrections faites dans `app/` (interface partagée) : à reporter ensuite dans la version classique (bêta), elles la concernent aussi.
- Repères : **Q** = test (QA), **U** = interface (front-end), **D** = direction artistique, **A** = accessibilité, **N** = navigation et textes, **F** = fonctionnalité, **T** = technique Diamond.

Décision de Charles (1er décembre) : tout ce qui est fait jusqu'ici, préversions 0.1 à 0.7 comprises, est publié comme **Diamond 1.0** ; les lots 8 et 9 deviennent Diamond 1.1.

## État complet des fonctionnalités (mis à jour le 2 décembre 2026)

Légende : `[x]` fait et publié · `[~]` fait, pas encore publié · `[ ]` à faire. Pour chaque case vide : **pourquoi** ce n'est pas fait, **comment** le faire, **où** dans le code.

### Fait (Diamond 1.0)

- [x] Appli Rust (Tauri) à part, avec ses propres données ; écran de choix ETS2 / ATS ; barre globale en anglais (Game, News, Market, Map, Settings, Support).
- [x] Télémétrie : mission en direct, km chargés / à vide, Suivi de flotte, historique, Feuille de route (trajets, calendrier, rapports, dépenses).
- [x] HUD par-dessus le jeu, réglages et aperçu.
- [x] Entreprise lue dans la sauvegarde : Vue d'ensemble, Flotte, Garages, Finances.
- [x] Truck & Coach Tools : profils, analyse, copies, restauration, duplication, console, convoi, caméras, mods.
- [x] Modification des sauvegardes (22 outils), identique au JS, nombres vérifiés, écriture atomique.
- [x] Modes de jeu : Mode réaliste (blocages, pages Camions / Coach Tools masquées, chronotachygraphe complet, vitesse, permis, surcharge, entretien, pneus, batterie, panne sèche, coûts estimés), HUD, Éco-conduite, Confort des passagers, Annonces vocales, Carrière / comptabilité.
- [x] Rentabilité des missions et débrief de fin de mission (note A à E).
- [x] Paramètres locaux : Notifications, Raccourcis, Langue & région, Audio, Gestion, Données, Avancé, préférences de mise à jour.
- [x] Carte du jeu (fichiers du jeu + DLC) et carte de secours.
- [x] Mise à jour automatique (canal Diamond), launcher avec test de vitesse.
- [x] Accessibilité (contrastes mesurés, modes daltonisme, clavier, lecteur d'écran).
- [~] Marketplace seulement dans la barre globale ; espace « Espace ETS2 / Espace ATS » ; annonces vocales « Prochain arrêt / Terminus » (car). Publiés dans la 1.0.
- [~] **Truck & Coach Tools en deux espaces** (demande de Charles, 2 décembre) : menu ☰ à trois tuiles — Espace ETS2 / ATS, **Santé de la partie** (Sauvegardes, Mods, Jeu, Profil réduit au bilan, aux noms et à la copie des réglages) et **Éditeur de partie** (Carrière — nouvelle page : argent, XP, compétences, villes, concessionnaires, agences, garages —, Camions, Remorques, Coach Tools). Mode réaliste : tout l'Éditeur de partie est masqué (retour à Santé de la partie → Sauvegardes), cadenas gardés en sécurité. Le réglage « Truck & Coach Tools » de Settings → Interface affiche les deux espaces. Où : `app/index.html`, `commun/navigation.js` (`EDITEUR_VIEWS`, côté `editeur`), `atelier/atelier.js`, `outils/outils.js`, `modes/modes.js`, `modes/page.js`.
- [~] **Changer d'espace depuis le titre** (demande de Charles, 2 décembre) : le titre en haut du menu (« ESPACE ETS2 ») devient un bouton ▾ ; la liste s'ouvre juste en dessous (glissement court, supprimé par « Réduire les animations ») avec les espaces visibles, l'espace courant coché, puis « Changer de jeu » et « Paramètres du jeu ». Clavier (Entrée, Espace, flèches, Début / Fin, Échap qui rend le focus), clic dehors, annonce au changement. Menu réduit : icône en haut, la liste s'ouvre à côté. Le bouton ☰ et la grande fenêtre des espaces sont retirés. Dans Paramètres, le titre reste un simple titre. Où : `app/index.html` (`#spaceTitleBtn`, `#spaceMenu`), `commun/navigation.js` (`openSpaces`, `closeSpaces`), `demarrage.js`, `commun/menu-lateral.css`.
- [~] **Santé de la partie toujours visible** (demande de Charles, 2 décembre) : pour tout le monde, dès l'installation, réglage allumé ou non. Où : `atelier/atelier.js` (`applyAtelier`).
- [~] **Réglage renommé « Éditeur de partie »** (ex-« Truck & Coach Tools » / « Truck & Road Trip Tools », Settings → Interface, clé `atelier` par jeu) : il ne commande plus que l'espace Éditeur de partie. Description : « Affiche l'espace de triche : argent, XP, compétences, camions, remorques et cars (Road Trip pour ATS). Masqué quand le Mode réaliste est actif. » Réglage éteint pendant qu'on est dans l'Éditeur : retour à Santé de la partie → Sauvegardes. Où : `app/index.html`, `atelier/atelier.js`, `demarrage.js`.
- [~] **Bouton profil masqué sur l'écran de choix du jeu** (« Choisis ton pseudo » ; la page Profil dépend du futur serveur) : masqué (classe `hidden`), pas supprimé ; revient avec le serveur. Où : `app/index.html` (`#profileChip`).

### À faire — décidé avec Charles (priorité 1)

- [~] **Modes de jeu en tuiles** (fait le 3 décembre, refonte validée sur le canevas). Six tuiles au style des outils : icône, catégorie, titre, phrase, état écrit, interrupteur, « Détails » (fenêtre par-dessus : explication, options, suivi en direct ; Échap ou Fermer) ; bandeau « Mode réaliste activé » en haut. Reste : message « Activé — Annuler ». Ancienne note : Pourquoi : la page actuelle défile trop. Comment : grille de tuiles comme Truck & Coach Tools (image, titre, état, interrupteur, bouton « Info »), message « Activé — Annuler » en bas, bandeau discret en haut tant que le Mode réaliste est actif, bandeau dans Truck & Coach Tools qui explique les pages masquées, options dans une fenêtre par-dessus. Où : `app/fonctionnalites/modes/page.js`, `modes.css`, `outils.js`.
- [ ] **Infos des modes là où l'on roule.** Pourquoi : on ne change pas de page en conduisant. Comment : bloc « Modes actifs » dans le Suivi de flotte (chrono, permis, batterie, éco…) et bloc « Mode réaliste » optionnel dans le HUD (Settings → HUD). Où : `app/fonctionnalites/telemetrie/`, `app/hud-render.js`, crate `hud`.
- [ ] **État des modes dans le fichier de réglages.** Pourquoi : aujourd'hui dans la mémoire de la fenêtre, perdu si on efface les données. Comment : clé `modes` par jeu dans `reglages.json` (crate `parametres`, liste des clés autorisées), reprise de l'ancien stockage au premier lancement. Où : `diamond/fonctionnalites/parametres`, `app/fonctionnalites/modes/modes.js`.
- [ ] **Vitesse moins énervante.** Pourquoi : alerte à +3 km/h, répétée, et limite poids lourd fausse en voiture (HaulMP) et en convoi. Comment : retirer la limite poids lourd (seulement la limitation du jeu), seuil 5 km/h, excès compté après quelques secondes, délai pour freiner quand la limite change, une annonce par minute au plus, case « couper l'annonce de vitesse », case « Je joue en multijoueur » avec tolérance réglable. Où : `app/fonctionnalites/modes/regles.js`, `page.js`.
- [ ] **Téléchargement rapide sur GitHub.** Pourquoi : la Diamond n'est pas visible en page d'accueil du dépôt. Comment : publication fixe « diamond » dont le fichier est remplacé à chaque version (lien permanent), ignorée par la mise à jour ; bouton en haut du README de `main` (accord de Charles donné). Où : `.github/workflows/diamond.yml`, `README.md` de `main`.
- [~] **Tableau de bord dans l'appli.** Pourquoi : Charles veut voir ce qui est fait / reste à faire sans revenir à GitHub. Comment : ce fichier converti à la compilation (comme les notes de version), affiché et modifiable dans Paramètres → Avancé (mode développeur) ; changements exportés puis reportés ici par `node tools/tableau-sync.mjs <fichier> [--appliquer]`. Où : `diamond/coquille/build.rs`, `app/fonctionnalites/parametres/locaux/tableau.js`, `tools/tableau-sync.mjs`.

- [ ] **Page d'entrée « Vue d'ensemble » de Santé de la partie.** Pourquoi : aujourd'hui l'espace s'ouvre sur la liste des sauvegardes ; il manque un état général en un coup d'œil. Comment : première page de l'espace avec l'état des sauvegardes (OK / abîmées), les mods à vérifier, la dernière copie de secours et des boutons pour corriger ; données existantes : analyse des sauvegardes (`atelier.analyze`) et analyse des mods ; rien de nouveau côté Rust. Où : `app/fonctionnalites/sauvegardes/`, `app/fonctionnalites/mods/`, `app/fonctionnalites/outils/outils.js` (et `lastView.atelier` dans `commun/navigation.js` pour en faire la page d’arrivée).
- [~] **Indicateur d'état permanent** (fait le 3 décembre, en barre d'état en bas des pages : Jeu · Plugin · HUD · Mode réaliste, texte en plus de la couleur ; `commun/barre-etat.js`, `commun/cadre.css`). Ancienne note : Pourquoi : savoir d'un coup d'œil, depuis n'importe quel espace, si le Mode réaliste est actif, si le HUD est allumé et si le jeu est connecté. Comment : petite ligne « Réaliste · HUD · Jeu connecté » dans le menu latéral, visible dans tous les espaces, mise à jour avec les relevés et les réglages ; texte et forme en plus de la couleur. Où : `app/commun/navigation.js`, `app/index.html`.

### À faire — à décider ou à vérifier

- [ ] **Bascule Rust ↔ Electron.** Pourquoi : en attente (nom de l'ancienne version, nom de la version Rust, moment). Comment : voir « En attente — décisions de Charles ».
- [ ] **Annonce vocale « Destination » pour le camion.** Pourquoi : pas de réponse de Charles. Comment : annonce au départ et à 10 km / 1 km, avec `navDistance`. Où : `modes.js` (comme `annonceArret`).
- [ ] **Petit titre « HUB · ENTREPRISE » de la page HUD.** Pourquoi : ancien libellé, pas encore demandé. Comment : le remplacer ou le retirer.
- [ ] **Bouton « Envoyer un essai » (Notifications).** Pourquoi : ajouté sans demande. Comment : garder ou retirer selon Charles.
- [ ] **Seuils du Mode réaliste en vrai jeu** (semaine supposée commencer un lundi, masses à vide, prix estimés). Comment : session de jeu avec Charles, ajuster les constantes de `regles.js` / `economie.js`.
- [ ] **Modification d'une vraie sauvegarde** comparée au JS. Comment : `node tools/edition-reference.cjs --sauvegarde <game.sii en clair> --sortie x.json` puis le test `vraie_sauvegarde`.
- [ ] **Carburant d'un trajet affiché avec trois valeurs (Q14).** Comment : relevé en vraie partie.

### À faire — Diamond 1.1 (interface)

- [ ] Direction artistique unifiée (D1 à D8), styles en tokens (U2), gabarits de `outils.js` (fin d'U6), launcher aux couleurs de l'appli (U7). Voir les sections Interface et Direction artistique plus bas.
- [ ] Carte de toute l'appli et simplification de la navigation (trop d'entrées, trop de niveaux), relue par un regard extérieur avant de coder.
- [ ] Contrôle final de chaque page, test qui clique dans les pages (T1).

### Plus tard — améliorations possibles

- [ ] **Dépenses : pleins et réparations visibles.** Pourquoi : le jeu ne donne pas leur prix. Comment : afficher les litres et « réparation faite » sans montant. Où : `depenses.js`, `rentabilite.js`.
- [ ] **Prix du carburant estimé et pays des amendes.** Pourquoi : ni prix ni pays dans les données du jeu. Comment : lire villes, pays et prix dans les fichiers du jeu (comme la carte), marquer « estimé ». Où : extraction `tch-map`, crate `carte`.
- [ ] **Chronotachygraphe dans le HUD** (compris dans « Infos des modes là où l'on roule »).
- [ ] **Choix de version** (comme un launcher de jeu) : liste des versions publiées, installer une ancienne, « rester sur cette version », copie des données avant. Où : launcher ou Mises à jour.
- [ ] **Feux, clignotants, essuie-glaces** (règles « feux éteints la nuit »…). Pourquoi : le plugin ne les transmet pas. Comment : nouvelle DLL du plugin (compilée sous Windows) + essai en jeu.
- [ ] **Doublon `http.rs`** (crates steam et acces) → une seule crate (T4).
- [ ] **Mises à jour signées** (T5) quand Charles aura une clé.
- [ ] **Report des corrections de `app/` dans la version classique** (bêta Electron).

### Bloqué par quelque chose d'extérieur

- [ ] **Serveur / API du Hub** : Compte (connexion Steam, pseudo public, rang, clés), télémétrie anonyme, page Profil, publication de livrées, règles de convoi partagées, classements.
- [ ] **Contenus de la Marketplace** (tablette, mini-GPS…) : modules à créer.
- [ ] **SCS (SDK)** : prix du carburant et des réparations, pays, distance chargé / à vide officielle. Message prêt à poster sur le forum SCS (par Charles).
- [ ] **HaulMP** : pas d'API publique (voitures, règles de vitesse des serveurs) ; TruckersMP a une API publique utilisable plus tard.
- [ ] **Traduction** (autres langues) et **monnaie affichée** (pas de taux de change) : options grisées.

## Refonte de l'interface (Diamond 1.1)

**Principes fixés avec Charles**

- Un espace = un contexte, avec son menu court et son nom visible.
- Activer à un endroit, régler à un autre.
- Tuiles avec le détail au clic ; deux variantes : **Outil** et **Mode**.
- Info non bloquante : bandeau, et message « Activé — Annuler ».
- Nommer d'après l'usage le plus fréquent.
- Infos de conduite dans le HUD et le Suivi de flotte.
- Entreprise gelée.
- Refonte progressive : carte de l'appli + maquettes validées → squelette et composants → pages une par une, en commençant par Santé de la partie et Modes de jeu → retrait de l'ancienne interface.

**Fait le 3 décembre (validé par Charles sur le canevas « Refonte interface Diamond ») — publié dans Diamond 1.1.0 (`v1.1.0-diamond.1`, demande de Charles)**

- [~] Un seul menu à gauche (pas de deuxième barre). Pied du menu : logo, nom et version en simple texte ; **seul le bouton maison est cliquable** (retour au choix du jeu) pour éviter les clics par erreur. Où : `app/index.html` (`.brandfoot`, `#brandBtn`), `commun/menu-lateral.css`.
- [~] Cadre commun : contenu centré (1040 px au plus), même marge en haut et en bas, pages courtes (Accueil, Modes de jeu) centrées en hauteur ; carte et tablette gardent toute la largeur. Où : `commun/cadre.css` (nouvelle feuille, chargée après les autres).
- [x] Accueil avec **son propre style** (Charles : l'harmonisation la rendait « corporate », sans charme) : grand bandeau avec l'illustration du jeu choisi reprise de l'écran de choix du jeu (Europe / Amérique du Nord), nom du jeu, état en pastilles, bouton Lancer ; liens, guide et résumé dessous. Mêmes éléments, mêmes identifiants. Où : `app/index.html`, `accueil/accueil.css`, `parametres/parametres.js` (`applyGameLabels`). Canevas : R7. Règle : l'Accueil a son langage, les pages de travail restent sobres.
- [~] Éditeur de partie et Santé de la partie : « Mode expérimental » en petite étiquette ; Profil / Sauvegarde / Charger : une seule barre pour l'espace, flottante en bas au-dessus de la barre d'état, la même sur les quatre pages (corrigé le 3 décembre à la demande de Charles : la mettre dans chaque page obligeait à refaire la manipulation et chargeait la page) ; Sauvegardes : un profil par ligne. Où : `commun/cadre.css`, `outils/outils.js` (`atFloatShow`).
- [~] Entreprise : seul le cadre change (centrage), contenu identique.
- Tests : `tests/pages.test.js` (pied du menu, tuiles, fenêtre « Détails », barre d'état) ; 141 tests verts.

- [~] **Market refait en vitrine** (3 décembre, maquettes M1 et M2 du canevas, pas encore publié) : une page catalogue (bandeau, recherche, catégories et états en pastilles, couvertures) et une fiche par contenu (grande image, panneau Installer, Informations) ; plus de menu Market (9 entrées, 7 pages pour 2 modules). Données, aperçus de la tablette et du mini-GPS et page « Créer une livrée » gardés. Pas de notes, commentaires ni tri « Populaires » : il faut le serveur. Où : `app/index.html` (`#v-mk-discover`, `#v-mk-item`), `marketplace/marketplace.js`, `marketplace.css`, `demarrage.js`. Le Market reste une page « en préparation » (réglage Pages en préparation).

**Points repérés, pas encore décidés**

- [ ] Nouveautés à trois endroits sur l'écran d'accueil.
- [ ] Barre globale qui disparaît dans les espaces.
- [ ] « Actus / Aide » dans le menu, mais titres « News / Support » sur les pages.
- [ ] Petit titre « HUB · ENTREPRISE » de la page HUD.
- [ ] Titre « MARKETPLACE » en double.

## Avancement

| Lot | Contenu | État |
|---|---|---|
| 1 | Tableau de bord, notes regroupées | fait |
| 2 | Corrections du test (Q) | fait (Q14 vérifié au lot 9, N1 passe au lot 4) |
| 3 | Accessibilité (A) | fait (N2 annulé : barre globale gardée en anglais) |
| 4 | Paramètres réunis, composants communs, accroches Diamond (N1, N3 à N5, U1, U3 à U5) | fait (U2 et la fin d'U6 passent au lot 8) |
| 5 | Édition de sauvegarde (F1) | fait (blocages : lot 6) |
| 6 | Modes de jeu + Mode réaliste (F2 à F4) | fait |
| 7 | Dépenses « rentabilité » + débrief de fin de mission (F5, F6) | fait |
| 8 | Refonte, 1re partie (cadre, Accueil, Modes en tuiles, barre d'état) — Diamond 1.1 | fait, publié le 3 décembre |
| 8 bis | Direction artistique du reste des pages + launcher (D) — Diamond 1.2 | à faire |
| 9 | Contrôle final de toutes les pages — Diamond 1.2 | à faire |

## Test (QA)

- [x] **Q1** · Gênant — Entreprise → Retour peut ouvrir Paramètres, en boucle (`app/commun/navigation.js`, `lastEnJeu` mis à `reglages`). (lot 2)
- [x] **Q2** · Gênant — Paramètres : le lien « Paramètres généraux » disparaît après Settings → Données → Mises à jour → Retour, jusqu'au redémarrage. (lot 2)
- [x] **Q3** · Gênant — Écran de choix du jeu : toujours « Pas de profil trouvé », jamais « Jeu en cours » (`choix-du-jeu.js` lit `st[g]` au lieu de `st.data[g]`). (lot 2)
- [x] **Q4** · Gênant — « vDiamond 0.5 » dans Mises à jour (et « vDiamond 0.6 disponible »). (lot 2)
- [x] **Q5** · Gênant — Les notes de Diamond n'apparaissent nulle part dans l'appli (Nouveautés, Support, News → L'appli). (lot 2)
- [x] **Q6** · Gênant — « Appliquer à la sauvegarde » confirme puis répond « Pas encore disponible » (→ F1). (lot 5)
- [x] **Q7** · Gênant — Boutons `onclick` des outils sans effet dans Diamond (`outils.js` : « +10 000 », « Tout au maximum », préréglages de masse). (lot 2)
- [x] **Q8** · Mineur — La fenêtre de confirmation (`ask()`) laisse cliquer la barre globale et le launcher (`utilitaires.js`). (lot 2)
- [x] **Q9** · Mineur — Carte du jeu vide sans message quand WebGL manque ; texte « Paramètres → Jeu » à remplacer par « Paramètres → Jeu & plugin ». (lot 2)
- [x] **Q10** · Mineur — « Choisir le dossier du jeu » : aucun message si la fenêtre ne s'ouvre pas ou est annulée. (lot 2)
- [x] **Q11** · Mineur — Pseudo invisible sur l'écran de choix du jeu en thème clair (`#profileChip`, `all:unset`). (lot 2)
- [x] **Q12** · Mineur — « Programme bêta » renvoie vers la dernière pré-version, qui peut être une Release Diamond. (lot 2)
- [x] **Q13** · Mineur — Paramètres → « Appli » ouvre Notifications au lieu de Général. (lot 2)
- [ ] **Q14** · Mineur — Carburant d'un même trajet affiché avec trois valeurs (à vérifier avec un seul simulateur ; reporté au contrôle final, lot 9).
- [x] **Q15** · Mineur — `INVENTAIRE.md` dit encore « Diamond 0.2 ». (lot 1)

## Interface (front-end)

- [x] **U1** · Haute — Titres de page collés au bloc suivant (`.tch-typo h1{margin:0}`) : en-tête de page commun `.page-tete` avec un espace en token. (lot 4 : espace `--sp-20` sous le titre de chaque page, classe `.page-tete`)
- [ ] **U2** · Haute (lot 8, avec la direction artistique) — Règle « tokens uniquement » étendue à `fonctionnalites/` (269 `style=""` dans `index.html`, 19 arrondis, 21 `font-size:13px`) : migration page par page + test.
- [x] **U3** · Moyenne — Écrans Diamond (`carte-diamond.js`, `marketplace-diamond.js`) : remplacer les déplacements de nœuds et les recherches de textes par des points d'accroche (`data-edition="diamond"`, événements `tch:*`). (lot 4 : `html[data-edition="diamond"]` + `.seulement-diamond` pour la Marketplace, événement `tch:carte` pour la carte ; plus aucune recherche de texte. Les blocs de la carte restent déplacés par leur id.)
- [x] **U4** · Moyenne — Un seul composant « chiffre clé » (`.kpi`) au lieu de cinq (`.stat`, `.fr-stats`, `.ent-stats`, `.atbody .stat`, `statBox()`). (lot 4 : `.stat` + grille `.kpis`, fonction `kpi()`)
- [x] **U5** · Moyenne — Un seul composant « état vide » (icône, titre, phrase, action), un seul message par espace. (lot 4 : `etatVide()` et `.empty` / `.empty.compact`)
- [ ] **U6** · Basse — `demarrage.js` : `openOptCat` enveloppé 3 fois (corrigé, lot 4) ; gabarits de 700 caractères dans `outils.js` (lot 8).
- [ ] **U7** · Basse — Launcher : reprendre `tokens.css` et `typographie.css` de l'appli (police, accent, focus, case à cocher).

## Navigation et textes

- [x] **N1** · Haute — Paramètres : une seule entrée « Paramètres », deux groupes (Appli, Jeu ETS2 / ATS), même nom partout (fini Options / Settings / Paramètres ETS2). (lot 4 : une seule présentation, dossiers de la barre globale, `ouvrirParametres()` ; Retour ramène d'où l'on vient)
- [ ] **N2** ~~· Moyenne — Libellés de la barre globale en français : Jeux, Actus, Marketplace, Carte, Paramètres, Aide.~~ Annulé : Charles garde la barre globale en anglais (Game, News, Market, Map, Settings, Support).
- [x] **N3** · Moyenne — Glossaire (`REFERENTIEL-UI.md`) : un seul libellé par donnée (« Distance restante (GPS) », « Temps restant », « car »). (lot 4 : glossaire §9.1 du référentiel, libellés alignés)
- [x] **N4** · Moyenne — Marketplace : « Bientôt » visible alors que « Pages en préparation » est désactivé ; description de cette option à mettre à jour ; « Changer d'espace » parle encore de « Carrière ». (lot 4 : « À venir » pour les contenus, description de l'option, menu des espaces sans « Carrière »)
- [x] **N5** · Décision de Charles — Télémétrie reste dans Entreprise, renommée « Suivi de flotte ». (lot 4)

## Direction artistique

- [ ] **D1** · Haute — Une seule direction : « tableau de bord de cabine ». Hub sobre, ambiance dans les blocs de données ; retirer rayures et halo de l'Accueil.
- [ ] **D2** · Haute — Orange réservé aux actions (boutons, liens, onglet actif) ; fil d'Ariane et petits titres en `--muted`.
- [ ] **D3** · Moyenne — Majuscules : seulement « HUB ».
- [ ] **D4** · Moyenne — Chiffres : même rendu partout (zéro pointé de Mona Sans en `tabular-nums` à neutraliser).
- [ ] **D5** · Moyenne — Accueil : jeu connecté → bandeau réduit à une ligne, mission en premier.
- [ ] **D6** · Moyenne — Repères métier : lettre de voiture pour la mission, plaque en tête de Flotte, progression en bornes, pictogrammes ADR.
- [ ] **D7** · Basse — Calendrier plus compact, « Record » à partir de 3 jours ; chiffres de la Feuille de route sur une ligne de 4.
- [ ] **D8** · Basse — Icône Market au trait comme les autres.

## Accessibilité (WCAG 2.2 AA)

- [x] **A1** · Haute — Contrastes réels : texte indicatif (2,12:1), km chargés de l'Accueil (4,15:1), cartes d'outils désactivées (~3,4:1), bordures du launcher ; étendre `tools/contrastes.mjs` à ces cas. (lot 3 : `tests/pages.test.js` mesure chaque texte visible, textes indicatifs compris ; launcher : contours `--ctl`, texte sur orange lisible en sombre)
- [x] **A2** · Haute — Fenêtre de confirmation complète (= Q8). (lot 2)
- [x] **A3** · Moyenne — Modes vision : forme en plus de la couleur (✓ réel, drapeau course, hachures à vide, ⚠ alertes), palette rouge-vert recalculée (ΔE ≥ 40). (lot 3 : `tools/vision.mjs`, ΔE ≥ 40 en vision simulée ; ✓ Réel, ⚑ Course, hachures « à vide »)
- [ ] **A4** ~~· Moyenne — Libellés anglais dans une page `lang="fr"` (= N2).~~ Annulé avec N2 (choix de Charles).
- [x] **A5** · Moyenne — Ouverture automatique de la Télémétrie annoncée dans `#srLive`. (lot 3)
- [x] **A6** · Basse — Infobulles qui restent affichées, anneau de focus des interrupteurs, cible HUD du menu à 24 px, espaces insécables avant « » ». (lot 3 : bulle du menu réduit au survol et au clavier, Échap la ferme ; anneau visible sur interrupteur allumé ; cibles ≥ 24 px vérifiées par le test ; espaces insécables dans « »)

## Fonctionnalités Diamond 1.0

- [x] **F1** — Édition de sauvegarde (`atelier.apply`, 22 outils), S10 et S17 corrigés, écriture atomique, comparée au JS sur de vraies sauvegardes ; outils bloqués par le Mode réaliste. (lot 5 : `edition.rs`, 15 cas identiques au JS ; essayée dans Diamond sur un profil d'essai ; sur une vraie sauvegarde de Charles : `node tools/edition-reference.cjs --sauvegarde …` puis le test `vraie_sauvegarde`. Le blocage par le Mode réaliste est F3, lot 6.)
- [x] **F2** — Panneau « Modes de jeu » (menu « En jeu ») : cartes de réglage, étiquettes « Règles » / « Affichage », état écrit, liste « Bloque » / « Ajoute », confirmation. (lot 6 : `fonctionnalites/modes/`, réglage par jeu ; une seule carte pour l'instant, « Règles »)
- [x] **F3** — Mode réaliste : bloque Réparer, Carburant, Argent, XP, Compétences dans Truck & Coach Tools (grisés, cadenas, raison, lien vers le réglage). (lot 6 : cartes d'outils et champs du profil, refus aussi à l'envoi ; essayé dans Diamond)
- [x] **F4** — Mode réaliste, premières règles : chronotachygraphe (conduite / pause / journée, alertes, infractions) et usure de la batterie (modèle de l'appli, remise à neuf à la réparation). (lot 6 : 4 h 30 / 45 min / 9 h / repos 9 h en temps du jeu, alertes à 15 min, annonces lecteur d'écran ; batterie 0,0005 %/km + 0,01 %/démarrage, neuve quand l'usure du moteur baisse ; testés dans `tools/verify.test.js`. À régler en vrai jeu avec Charles.)
- [x] **F5** — Dépenses « rentabilité » : bénéfice par mission, coût au km, consommation, amendes par type et par pays. (lot 7 : `rentabilite.js` ; le jeu ne donne pas le pays d'une amende : position notée, ville la plus proche affichée)
- [x] **F6** — Débrief de fin de mission : note de conduite, bénéfice, trajet. (lot 7 : Accueil, détail du trajet, annonce à la livraison)

## Lot 7 bis — demandes du 1er décembre (Diamond 0.7)

- [x] Modes de jeu en cartes (Règles / Affichage) : Mode réaliste complet, HUD (interrupteur déplacé ici), Éco-conduite, Confort des passagers, Annonces vocales, Carrière / comptabilité. Pas de Défis (choix de Charles).
- [x] Mode réaliste actif : pages Camions et Coach Tools cachées ; cadenas gardés sur Profil (argent, XP, compétences) et Remorques (Réparer).
- [x] Paramètres locaux fonctionnels (Notifications, Raccourcis, Langue & région, Audio, Gestion, Données, Avancé, préférences de mise à jour). Compte et télémétrie anonyme : restent « Bientôt » (serveur).
- [x] Marketplace revenue dans le menu ☰ sous Windows (marque « Diamond » posée trop tôt) : corrigé.
- [x] État des mises à jour cassé (`vNum` dans un commentaire, lot 2) : corrigé.
- [x] Marketplace seulement dans la barre globale (Market) ; espace du jeu renommé « Espace ETS2 » / « Espace ATS » ; annonces vocales « Prochain arrêt » / « Terminus » pour le car. (après 0.7, pas encore publié)
- [ ] À régler en vrai jeu : seuils du Mode réaliste, semaine de jeu (supposée commencer un lundi), masses à vide, prix estimés.

## En attente — décisions de Charles

### Bascule Rust ↔ Electron (« chaise musicale »)

Objectif : la version Rust devient l'appli principale (canaux officielle + bêta) ; la version Electron passe en ancienne version (nom à choisir : « Classique », « Ruby »…), corrections seulement, puis arrêt.

- [ ] Choisir le nom de l'ancienne version Electron.
- [ ] Décider si la version Rust garde le nom « Diamond » (nom de code) ou devient « Truck & Coach Hub ».
- [ ] Dernière mise à jour Electron « passerelle » : annonce et installe la version Rust, historique repris.
- [ ] Renommer Diamond, canal bêta Rust, sort des données (garder celles de Diamond ou reprendre l'officielle).
- [ ] Circuit des publications : Rust en « Latest » (officielle) et préversion (bêta) ; Electron ne publie plus en « Latest ».
- [ ] Page GitHub : version Rust en premier, lien de téléchargement fixe.
- Moment conseillé : après Diamond 1.1 et quelques jours d'usage sans problème.

### Modes de jeu en tuiles + infos là où l'on roule

- [ ] Grille de tuiles (3 à 4 par ligne selon la fenêtre), même style que Truck & Coach Tools : image, titre, phrase, état, bouton.
- [ ] Activer → fenêtre « Attention » (ce que ça bloque / ajoute) → fenêtre « Options » par-dessus ; plus de longue page.
- [ ] Infos des modes actifs remontées dans le Suivi de flotte (bloc « Modes actifs ») et en option dans le HUD (bloc « Mode réaliste »).

### Téléchargement rapide sur GitHub

- [ ] Publication fixe « Diamond » (fichier remplacé à chaque version, lien permanent) + bouton en haut du README de `main` (accord de Charles requis pour toucher `main`).

## Technique Diamond

- [ ] **T1** — Test de parcours automatique (clics dans les pages) dans `npm test`. Lot 3 : `tests/pages.test.js` ouvre déjà chaque page (erreurs JS, contrastes, cibles) ; reste les clics.
- [ ] **T2** — Message clair quand la carte du jeu ne peut pas s'afficher (= Q9), vérifié sous Windows.
- [ ] **T3** — Côtes de la carte vérifiées sur un vrai jeu (captures de Charles).
- [ ] **T4** — `http.rs` en double (steam, accès) → une seule crate.
- [ ] **T5** — Mises à jour signées (`tauri-plugin-updater`) quand Charles aura une clé de signature.
