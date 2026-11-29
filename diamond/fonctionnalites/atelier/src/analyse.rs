//! Analyse : une sauvegarde est-elle corrompue ? (lecture seule, rien n'est modifié)
//! Port de `checkText`, `checkFile` et `analyzeSlot` de src/save-editor.js.
use crate::dechiffrer::{dechiffrer, format};
use serde_json::{json, Map, Value};
use std::borrow::Cow;
use std::collections::HashSet;
use std::io::Read;
use std::path::Path;

/// Espace au sens de `\s` en JavaScript (espaces Unicode et U+FEFF).
fn blanc(c: char) -> bool { c.is_whitespace() || c == '\u{feff}' }
fn mot(c: char) -> bool { c.is_ascii_alphanumeric() || c == '_' }

/// Début de `t` fait de caractères `f`, et le reste.
fn prendre(t: &str, f: impl Fn(char) -> bool) -> (&str, &str) {
    let i = t.char_indices().find(|(_, c)| !f(*c)).map_or(t.len(), |(i, _)| i);
    t.split_at(i)
}

/// En-tête de bloc `^([a-z0-9_]+)\s*:\s*([^\s{]+)\s*\{$` (sans tenir compte de la casse), lu sans
/// expression régulière : 20 fois plus rapide sur un game.sii de 500 000 lignes.
fn entete_bloc(l: &str) -> Option<(&str, &str)> {
    let (typ, r) = prendre(l, mot);
    let r = prendre(r, blanc).1.strip_prefix(':')?;
    let (id, r) = prendre(prendre(r, blanc).1, |c| !blanc(c) && c != '{');
    let r = prendre(r, blanc).1;
    (!typ.is_empty() && !id.is_empty() && r == "{").then_some((typ, id))
}

/// Ligne de clé `^\s+[A-Za-z0-9_]+(\[\d*\])?\s*:`.
fn ligne_cle(l: &str) -> bool {
    let (espaces, r) = prendre(l, blanc);
    let (nom, mut r) = prendre(r, mot);
    if espaces.is_empty() || nom.is_empty() { return false; }
    if let Some(x) = r.strip_prefix('[') {
        let suite = prendre(x, |c| c.is_ascii_digit()).1;
        if let Some(y) = suite.strip_prefix(']') { r = y; }
    }
    prendre(r, blanc).1.starts_with(':')
}

/// Résultat du contrôle de structure d'un texte SII.
pub struct Controle { pub problemes: Vec<String>, pub blocs: usize }

/// Vérifie la structure : blocs bien ouverts et fermés, lignes lisibles, blocs obligatoires présents.
pub fn controler_texte(texte: &str, obligatoires: &[&str]) -> Controle {
    let mut problemes = Vec::new();
    if texte.contains('\0') { problemes.push("Le fichier contient des octets nuls (écriture interrompue).".to_string()); }
    let sans_r: Cow<str> = if texte.contains('\r') { Cow::Owned(texte.replace('\r', "")) } else { Cow::Borrowed(texte) };
    let lignes: Vec<&str> = sans_r.split('\n').collect();
    let vide = |i: usize| lignes.get(i).is_some_and(|l| l.trim().is_empty());
    let mut i = 0;
    while vide(i) { i += 1; }
    if lignes.get(i).map_or("", |l| l.trim()) != "SiiNunit" {
        return Controle { problemes: vec!["En-tête « SiiNunit » absent.".into()], blocs: 0 };
    }
    i += 1;
    while vide(i) { i += 1; }
    if lignes.get(i).map_or("", |l| l.trim()) != "{" {
        return Controle { problemes: vec!["Accolade d'ouverture absente après l'en-tête.".into()], blocs: 0 };
    }
    let (mut bloc, mut ferme, mut blocs, mut illisibles, mut premiere) = (None::<String>, false, 0usize, 0usize, String::new());
    let (mut ids, mut types, mut doublons) = (HashSet::new(), HashSet::<&str>::new(), 0usize);
    for (n, brut) in lignes.iter().enumerate().skip(i + 1) {
        let l = brut.trim_end_matches(blanc);
        if l.trim_matches(blanc).is_empty() { continue; }
        if ferme { problemes.push("Du contenu se trouve après la fin du fichier.".into()); break; }
        if l.trim() == "}" {
            if bloc.is_some() { bloc = None; } else { ferme = true; }
            continue;
        }
        if let Some((typ, id)) = entete_bloc(l) {
            if let Some(b) = &bloc { problemes.push(format!("Bloc « {b} » jamais refermé.")); }
            bloc = Some(typ.to_string());
            blocs += 1;
            types.insert(typ);
            if !ids.insert(id) { doublons += 1; }
            continue;
        }
        if bloc.is_some() && ligne_cle(l) { continue; }
        illisibles += 1;
        if premiere.is_empty() { premiere = format!("ligne {}", n + 1); }
    }
    if let Some(b) = &bloc { problemes.push(format!("Le fichier s'arrête au milieu du bloc « {b} » (fichier tronqué).")); }
    else if !ferme { problemes.push("Accolade de fin absente (fichier tronqué).".into()); }
    if illisibles > 0 { problemes.push(format!("{illisibles} ligne(s) illisible(s) (première : {premiere}).")); }
    if doublons > 0 { problemes.push(format!("{doublons} identifiant(s) de bloc en double.")); }
    for r in obligatoires { if !types.contains(*r) { problemes.push(format!("Bloc obligatoire « {r} » absent.")); } }
    Controle { problemes, blocs }
}

/// Analyse un fichier .sii : `{file, status: 'ok'|'warn'|'bad', format, size, issues, notes, units?}`.
pub fn controler_fichier(fichier: &Path, obligatoires: &[&str], facultatif: bool) -> Value {
    let nom = fichier.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mut r = Map::new();
    r.insert("file".into(), json!(nom));
    r.insert("format".into(), Value::Null);
    r.insert("size".into(), json!(0));
    r.insert("notes".into(), json!([]));
    let fin = |mut r: Map<String, Value>, statut: &str, problemes: Vec<String>| {
        r.insert("status".into(), json!(statut));
        r.insert("issues".into(), json!(problemes));
        Value::Object(r)
    };
    let Ok(meta) = std::fs::metadata(fichier) else {
        return fin(r, if facultatif { "warn" } else { "bad" }, vec!["Fichier absent.".into()]);
    };
    let taille = meta.len();
    r.insert("size".into(), json!(taille));
    if taille == 0 { return fin(r, "bad", vec!["Fichier vide (0 octet).".into()]); }
    let mut tete = Vec::new();
    let lu = std::fs::File::open(fichier).and_then(|f| f.take(4096).read_to_end(&mut tete));
    if lu.is_err() { return fin(r, "bad", vec!["Impossible de lire le contenu : fichier illisible.".into()]); }
    if tete.iter().all(|&b| b == 0) {
        return fin(r, "bad", vec!["Fichier rempli de zéros (coupure pendant l'enregistrement).".into()]);
    }
    let Some(f) = format(&tete) else {
        return fin(r, "bad", vec!["Format inconnu : ce n'est pas un fichier de sauvegarde lisible.".into()]);
    };
    r.insert("format".into(), json!(f));
    let texte = match std::fs::read(fichier).map_err(|_| "fichier illisible.".to_string()).and_then(|o| dechiffrer(&o)) {
        Ok(t) => t,
        Err(e) => return fin(r, "bad", vec![format!("Impossible de lire le contenu : {e}")]),
    };
    let c = controler_texte(&texte, obligatoires);
    r.insert("units".into(), json!(c.blocs));
    let statut = if c.problemes.is_empty() { "ok" } else { "bad" };
    fin(r, statut, c.problemes)
}

/// Analyse un créneau de sauvegarde : game.sii (vital) et info.sii (le jeu le reconstruit).
pub fn controler_creneau(dossier: &Path) -> (String, Value) {
    let game = controler_fichier(&dossier.join("game.sii"), &["economy", "bank", "player"], false);
    let mut info = controler_fichier(&dossier.join("info.sii"), &[], true);
    if info["status"] == "bad" { info["status"] = json!("warn"); }
    let statut = if game["status"] == "bad" { "bad" }
        else if game["status"] == "warn" || info["status"] == "warn" { "warn" } else { "ok" };
    (statut.to_string(), json!([game, info]))
}

#[cfg(test)]
mod tests {
    use super::*;
    const SAVE: &str = include_str!("../essais/sauvegarde.sii");

    #[test]
    fn lignes_lues_comme_le_js() {
        assert_eq!(entete_bloc("Player : _nameless.1 {"), Some(("Player", "_nameless.1")));
        assert_eq!(entete_bloc("a:b{"), Some(("a", "b")));
        assert_eq!(entete_bloc("a : b c {"), None);
        assert_eq!(entete_bloc(" a : b {"), None);
        assert_eq!(entete_bloc("a : b { x"), None);
        assert!(ligne_cle(" money: 5") && ligne_cle("\tlist[3] : x") && ligne_cle(" list[]: x"));
        assert!(!ligne_cle("money: 5") && !ligne_cle(" : x") && !ligne_cle(" list[3: x"));
    }

    #[test]
    fn sauvegarde_saine() {
        let c = controler_texte(SAVE, &["economy", "bank", "player"]);
        assert!(c.problemes.is_empty(), "{:?}", c.problemes);
        assert_eq!(c.blocs, 28);
    }

    #[test]
    fn sauvegardes_abimees() {
        assert_eq!(controler_texte("rien", &[]).problemes, vec!["En-tête « SiiNunit » absent."]);
        assert_eq!(controler_texte("SiiNunit\nx", &[]).problemes, vec!["Accolade d'ouverture absente après l'en-tête."]);
        let tronque = &SAVE[..SAVE.find("garage : garage.lyon").unwrap() + 30];
        let p = controler_texte(tronque, &["economy"]).problemes;
        assert!(p[0].contains("au milieu du bloc « garage »"), "{p:?}");
        let p = controler_texte("SiiNunit\n{\na : b {\n x: 1\n?? \nc : b {\n}\n}\nfin\n", &["player"]).problemes;
        assert_eq!(p, vec!["Bloc « a » jamais refermé.", "Du contenu se trouve après la fin du fichier.",
            "1 ligne(s) illisible(s) (première : ligne 5).", "1 identifiant(s) de bloc en double.", "Bloc obligatoire « player » absent."]);
        assert!(controler_texte("SiiNunit\r\n{\r\n}\r\n\0", &[]).problemes[0].contains("octets nuls"));
    }

    #[test]
    fn fichiers_absents_vides_zeros() {
        let d = crate::essais::dossier("analyse");
        let (statut, f) = controler_creneau(&d);
        assert_eq!(statut, "bad");
        assert_eq!(f[0]["issues"][0], "Fichier absent.");
        assert_eq!(f[1]["status"], "warn");
        std::fs::write(d.join("game.sii"), [0u8; 64]).unwrap();
        assert!(controler_fichier(&d.join("game.sii"), &[], false)["issues"][0].as_str().unwrap().contains("zéros"));
        std::fs::write(d.join("game.sii"), b"").unwrap();
        assert_eq!(controler_fichier(&d.join("game.sii"), &[], false)["issues"][0], "Fichier vide (0 octet).");
        std::fs::write(d.join("game.sii"), b"PK\x03\x04").unwrap();
        assert!(controler_fichier(&d.join("game.sii"), &[], false)["issues"][0].as_str().unwrap().starts_with("Format inconnu"));
        std::fs::write(d.join("game.sii"), b"ScsC abime").unwrap();
        let r = controler_fichier(&d.join("game.sii"), &[], false);
        assert_eq!(r["format"], "chiffré");
        assert_eq!(r["issues"][0], "Impossible de lire le contenu : Déchiffrement impossible.");
        std::fs::write(d.join("game.sii"), SAVE).unwrap();
        std::fs::write(d.join("info.sii"), b"SiiNunit\n{\n").unwrap();
        let (statut, f) = controler_creneau(&d);
        assert_eq!(statut, "warn");
        assert_eq!(f[0]["status"], "ok");
        assert_eq!(f[0]["units"], 28);
        assert_eq!(f[1]["status"], "warn");
    }
}
