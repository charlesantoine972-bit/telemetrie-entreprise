// Déclare les commandes de l'appli : sans permission accordée dans capabilities/, aucune n'est appelable.
// La liste doit suivre generate_handler! de src/main.rs (vérifié par src/coherence.rs).
const COMMANDES: &[&str] = &[
        "parametres_lire", "parametres_ecrire", "parametres_jeu", "parametres_cle_jeu",
        "parametres_copier_jeu", "accent_systeme", "telemetrie_instantane", "telemetrie_journal",
        "telemetrie_capacites", "hud_test", "version_etat", "version_verifier", "version_telecharger", "version_installer", "plugin_etat", "plugin_installer",
        "plugin_choisir", "jeu_lancer", "lien_ouvrir", "jeu_contenu", "steam_actus", "integration_etat",
        "steam_cle_ecrire", "steam_cle_effacer", "steam_profil", "discord_tester", "acces_info",
        "acces_session", "acces_rangs", "acces_rang_ecrire", "acces_rang_supprimer", "acces_cles",
        "acces_cles_creer", "acces_cle_revoquer", "acces_cle_utiliser", "acces_apercu", "acces_effacer",
        "acces_vtc", "atelier_etat", "atelier_profils", "atelier_profils_supprimes", "atelier_editeur",
        "atelier_analyser", "atelier_copier", "atelier_supprimer_profil", "atelier_purger", "atelier_console",
        "atelier_sauvegardes", "atelier_cams", "atelier_convoi", "atelier_dupliquer", "atelier_restaurer",
        "atelier_supprimer_copie", "atelier_bilan", "atelier_regler_console", "atelier_regler_convoi",
        "atelier_modifier", "atelier_copier_reglages", "atelier_ouvrir_copies",
        "carte_info", "carte_historique", "carte_choisir", "carte_ancienne", "carte_cache", "carte_vider_cache", "tchmap_demarrer", "tchmap_visible", "tchmap_theme", "tchmap_statut", "tchmap_preparer", "tchmap_annuler", "mods_analyser", "mods_ouvrir",
        "locaux_preferences", "locaux_preferences_ecrire", "locaux_notifier", "locaux_alerte_hud", "locaux_stockage",
        "locaux_nettoyer", "locaux_ouvrir_dossier", "locaux_exporter", "locaux_importer", "locaux_importer_confirmer",
        "locaux_copies", "locaux_copie_restaurer", "locaux_journal", "locaux_diagnostic", "locaux_exporter_tableau",
];

/// Notes de version de Diamond (../NOTES-VERSION.md) converties pour l'écran « Notes de version » de l'appli :
/// `[{version, date, titre, notes: [[rubrique, texte]]}]`. Une seule source : le fichier Markdown.
/// Les sections « en préparation » ne sont pas montrées.
fn notes_diamond() -> String {
    println!("cargo:rerun-if-changed=../NOTES-VERSION.md");
    let texte = std::fs::read_to_string("../NOTES-VERSION.md").unwrap_or_default();
    let mois = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];
    let propre = |s: &str| s.replace("**", "").replace('`', "");
    let mut sorties: Vec<serde_json::Value> = Vec::new();
    for section in texte.split("\n## ").skip(1) {
        let mut lignes = section.lines();
        let tete = lignes.next().unwrap_or("");
        if tete.contains("en préparation") { continue; }
        // « Diamond 0.1 à 0.5 — 28 et 29 novembre 2026 · Préversions »
        let (gauche, titre) = tete.split_once(" · ").unwrap_or((tete, ""));
        let (nom, quand) = gauche.split_once(" — ").unwrap_or((gauche, ""));
        let version = format!("Diamond {}", nom.split_whitespace().last().unwrap_or(""));
        let mots: Vec<&str> = quand.split_whitespace().collect();
        let date = mots.iter().position(|m| mois.contains(m)).and_then(|i| {
            let jour: u32 = mots.get(i.checked_sub(1)?)?.trim_end_matches("er").parse().ok()?;   // « 1er décembre »
            let an: u32 = mots.get(i + 1)?.parse().ok()?;
            Some(format!("{an:04}-{:02}-{jour:02}", mois.iter().position(|m| m == &mots[i])? + 1))
        }).unwrap_or_default();
        let mut rubrique = "";
        let mut notes: Vec<serde_json::Value> = Vec::new();
        for l in lignes {
            let l = l.trim();
            match l {
                "**Nouveautés**" => rubrique = "nouveau",
                "**Améliorations**" => rubrique = "ameliore",
                "**Changements**" => rubrique = "change",
                "**Corrections**" => rubrique = "corrige",
                "**Préversions**" => rubrique = "preversion",
                _ if l.starts_with("**") => rubrique = "",
                _ => if let (Some(t), false) = (l.strip_prefix("- "), rubrique.is_empty()) {
                    notes.push(serde_json::json!([rubrique, propre(t)]));
                },
            }
        }
        sorties.push(serde_json::json!({ "version": version, "date": date, "titre": titre, "notes": notes }));
    }
    serde_json::Value::Array(sorties).to_string()
}

/* Tableau de bord du développement (../TABLEAU-DE-BORD.md) converti pour Paramètres → Avancé (mode développeur) :
   `{version: 1, empreinte, sections: [{id, titre, niveau, parent, elements: [{id, etat, texte, ligne}]}]}`.

   RÈGLE DES IDENTIFIANTS — écrite à l'identique dans tools/tableau-sync.mjs ; tests/tableau.test.js compare les deux.
   1. Élément = ligne qui commence (espaces de tête ignorés) par « - [x] », « - [~] » ou « - [ ] ».
      Texte = la suite de la ligne, sans le commentaire « <!-- id:… --> », espaces retirés aux deux bouts.
   2. Si la ligne contient « <!-- id:xxx --> », l'identifiant est xxx (espaces retirés).
   3. Sinon : source = le premier passage **en gras** du texte (s'il existe et n'est pas vide une fois normalisé),
      sinon le texte entier. Normalisation : minuscules ; accents retirés par une table fixe
      (àâäáãå→a ç→c éèêë→e îïíì→i ôöóòõ→o ùûüú→u ÿý→y ñ→n œ→oe æ→ae) ; tout caractère hors a-z et 0-9 → « - » ;
      tirets répétés fusionnés ; 60 premiers caractères ; tirets retirés aux deux bouts ; vide → « element ».
   4. Identifiant déjà vu plus haut dans le fichier : suffixe « -2 », « -3 »… dans l'ordre du fichier.
   Sections : titres « ## » et « ### » (seulement celles qui ont au moins un élément) ; identifiant = normalisation
   du titre (étape 3), mêmes suffixes. Empreinte = FNV-1a 64 bits des octets du fichier, en hexadécimal (16 chiffres). */
fn tableau_normaliser(s: &str) -> String {
    let mut brut = String::new();
    for c in s.to_lowercase().chars() {
        match c {
            'à' | 'â' | 'ä' | 'á' | 'ã' | 'å' => brut.push('a'),
            'ç' => brut.push('c'),
            'é' | 'è' | 'ê' | 'ë' => brut.push('e'),
            'î' | 'ï' | 'í' | 'ì' => brut.push('i'),
            'ô' | 'ö' | 'ó' | 'ò' | 'õ' => brut.push('o'),
            'ù' | 'û' | 'ü' | 'ú' => brut.push('u'),
            'ÿ' | 'ý' => brut.push('y'),
            'ñ' => brut.push('n'),
            'œ' => brut.push_str("oe"),
            'æ' => brut.push_str("ae"),
            'a'..='z' | '0'..='9' => brut.push(c),
            _ => brut.push('-'),
        }
    }
    let mut fusion = String::new();
    for c in brut.chars() { if !(c == '-' && fusion.ends_with('-')) { fusion.push(c); } }
    let court: String = fusion.chars().take(60).collect();
    court.trim_matches('-').to_string()
}
fn tableau_ou_element(s: String) -> String { if s.is_empty() { "element".into() } else { s } }
fn tableau_unique(vus: &mut std::collections::HashSet<String>, base: String) -> String {
    let mut id = base.clone();
    let mut n = 2;
    while vus.contains(&id) { id = format!("{base}-{n}"); n += 1; }
    vus.insert(id.clone());
    id
}
fn tableau_diamond() -> String {
    println!("cargo:rerun-if-changed=../TABLEAU-DE-BORD.md");
    let octets = std::fs::read("../TABLEAU-DE-BORD.md").unwrap_or_default();
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for o in &octets { h ^= u64::from(*o); h = h.wrapping_mul(0x0100_0000_01b3); }
    let texte = String::from_utf8_lossy(&octets);
    let (mut sections, mut ids_el, mut ids_sec) = (Vec::<serde_json::Value>::new(), Default::default(), Default::default());
    let mut parent = String::new();
    let mut courante: Option<(String, u8, String, Vec<serde_json::Value>)> = None;
    let mut fermer = |c: Option<(String, u8, String, Vec<serde_json::Value>)>, ids_sec: &mut std::collections::HashSet<String>| {
        if let Some((titre, niveau, parent, elements)) = c {
            if elements.is_empty() { return; }
            let id = tableau_unique(ids_sec, tableau_ou_element(tableau_normaliser(&titre)));
            let parent = if niveau == 3 && !parent.is_empty() { serde_json::json!(parent) } else { serde_json::Value::Null };
            sections.push(serde_json::json!({ "id": id, "titre": titre, "niveau": niveau, "parent": parent, "elements": elements }));
        }
    };
    for (i, ligne) in texte.lines().enumerate() {
        let (niveau, titre) = if let Some(t) = ligne.strip_prefix("## ") { (2, t) } else if let Some(t) = ligne.strip_prefix("### ") { (3, t) } else { (0, "") };
        if niveau > 0 {
            fermer(courante.take(), &mut ids_sec);
            if niveau == 2 { parent = titre.trim().to_string(); }
            courante = Some((titre.trim().to_string(), niveau, parent.clone(), Vec::new()));
            continue;
        }
        let l = ligne.trim_start();
        let etat = match l.get(..6) { Some("- [x] ") => "x", Some("- [~] ") => "~", Some("- [ ] ") => " ", _ => continue };
        let mut corps = l[6..].to_string();
        let mut explicite = None;
        if let Some(debut) = corps.find("<!--") {
            if let Some(fin) = corps[debut..].find("-->") {
                let dedans = corps[debut + 4..debut + fin].trim();
                if let Some(x) = dedans.strip_prefix("id:") {
                    explicite = Some(x.trim().to_string());
                    corps.replace_range(debut..debut + fin + 3, "");
                }
            }
        }
        let corps = corps.trim().to_string();
        let base = explicite.unwrap_or_else(|| {
            let gras = corps.find("**").and_then(|a| corps[a + 2..].find("**").map(|b| &corps[a + 2..a + 2 + b]));
            match gras.map(tableau_normaliser) { Some(g) if !g.is_empty() => g, _ => tableau_ou_element(tableau_normaliser(&corps)) }
        });
        let id = tableau_unique(&mut ids_el, base);
        let el = serde_json::json!({ "id": id, "etat": etat, "texte": corps, "ligne": i + 1 });
        match courante.as_mut() {
            Some(c) => c.3.push(el),
            None => courante = Some(("Début".into(), 2, String::new(), vec![el])),
        }
    }
    fermer(courante.take(), &mut ids_sec);
    serde_json::json!({ "version": 1, "empreinte": format!("{h:016x}"), "sections": sections }).to_string()
}

fn main() {
    let sortie = std::path::PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    std::fs::write(sortie.join("notes-diamond.json"), notes_diamond()).expect("notes de version");
    std::fs::write(sortie.join("tableau-diamond.json"), tableau_diamond()).expect("tableau de bord");
    tauri_build::try_build(
        tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(COMMANDES)),
    )
    .expect("construction Tauri impossible");
}
