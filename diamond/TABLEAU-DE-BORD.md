# Tableau de bord — Diamond 1.0

Fil conducteur de Diamond jusqu'à la 1.0 : la refonte et les deux audits du 29 novembre 2026 (test « QA », puis interface / direction artistique / accessibilité), plus les fonctionnalités décidées avec Charles. Rapport complet : le doc « Diamond — audit et feuille de route ».

**Règles**

- Ne faire que ce que Charles a demandé ; ne pas changer ce qui existe déjà dans l'appli sans son accord.

- Branche `diamond` seulement. Rien sur `main` ni `beta`, pas de PR.
- Un lot = un commit poussé, avec `cargo test --workspace` et `npm test` verts. Chaque point fait est coché ici, avec le commit.
- Diamond 1.0 n'est publiée que quand tous les points « 1.0 » sont cochés et que chaque page a été ouverte et essayée.
- Corrections faites dans `app/` (interface partagée) : à reporter ensuite dans la version classique (bêta), elles la concernent aussi.
- Repères : **Q** = test (QA), **U** = interface (front-end), **D** = direction artistique, **A** = accessibilité, **N** = navigation et textes, **F** = fonctionnalité, **T** = technique Diamond.

Décision de Charles (1er décembre) : tout ce qui est fait jusqu'ici, préversions 0.1 à 0.7 comprises, est publié comme **Diamond 1.0** ; les lots 8 et 9 deviennent Diamond 1.1.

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
| 8 | Direction artistique unifiée + launcher (D) — Diamond 1.1 | à faire |
| 9 | Contrôle final de toutes les pages — Diamond 1.1 | à faire |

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
