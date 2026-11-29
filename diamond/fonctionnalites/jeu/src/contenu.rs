//! Inventaire du jeu installé (port de src/game-content.js) : archives `.scs`, mods, version lue
//! dans `game.log.txt`, empreinte. Lecture seule : fichiers présents ≠ DLC possédés ou activés.
use crate::detection::{dossier_bin, trouver_jeux, Jeu};
use crate::outils::{code_erreur, date_iso, millis, normaliser, sha256_hex};
use crate::JEUX;
use regex::Regex;
use serde_json::{json, Map, Value};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::SystemTime;

const MAX_JOURNAL: u64 = 4 * 1024 * 1024;
const MAX_ARCHIVES: usize = 2048;

fn motif(cellule: &'static OnceLock<Regex>, texte: &str) -> &'static Regex {
    cellule.get_or_init(|| Regex::new(texte).expect("motif valide"))
}

struct Journal { texte: String, modifie: Option<String>, tronque: bool, erreur: Option<String> }

/// `readLog` : les 4 premiers Mo du journal du jeu.
fn lire_journal(fichier: &Path) -> Journal {
    let lire = || -> std::io::Result<Journal> {
        let f = std::fs::File::open(fichier)?;
        let meta = f.metadata()?;
        let mut octets = Vec::new();
        f.take(MAX_JOURNAL).read_to_end(&mut octets)?;
        Ok(Journal { texte: String::from_utf8_lossy(&octets).into_owned(), modifie: meta.modified().ok().map(date_iso),
            tronque: meta.len() > MAX_JOURNAL, erreur: None })
    };
    lire().unwrap_or_else(|e| Journal { texte: String::new(), modifie: None, tronque: false, erreur: Some(code_erreur(&e)) })
}

/// `rootFromLog` : dossier du jeu tiré du journal (ligne de commande ou archive montée).
pub fn racine_depuis_journal(texte: &str) -> Option<PathBuf> {
    static M: OnceLock<Regex> = OnceLock::new();
    let m = motif(&M, r#"(?i)(?:Command line:|\[fs\] device)\s+"?([^\r\n"]+?)[\\/]bin[\\/]win_x64[\\/](?:eurotrucks2|amtrucks)\.exe"#);
    m.captures(texte).map(|c| normaliser(c[1].trim()))
}

/// Une archive `.scs` : nom, taille, date, DLC ou base, format (HashFS / ZIP), lisible.
fn decrire(chemin: &Path, nom: &str) -> Value {
    let lire = || -> std::io::Result<Value> {
        let mut f = std::fs::File::open(chemin)?;
        let meta = f.metadata()?;
        let mut entete = Vec::with_capacity(8);
        (&mut f).take(8).read_to_end(&mut entete)?;
        let hashfs = entete.len() >= 8 && &entete[..4] == b"SCS#";
        let zip = entete.len() >= 4 && entete[0] == 0x50 && entete[1] == 0x4b;
        let format = if hashfs { format!("HashFS {}", u16::from_le_bytes([entete[4], entete[5]])) }
            else if zip { "ZIP".into() } else { "inconnu".into() };
        Ok(json!({ "name": nom, "bytes": meta.len(), "modified": meta.modified().map(millis).unwrap_or(0.0),
            "kind": if nom.to_lowercase().starts_with("dlc_") { "dlc" } else { "base" }, "format": format, "readable": hashfs || zip }))
    };
    lire().unwrap_or_else(|e| json!({ "name": nom, "readable": false, "error": code_erreur(&e) }))
}

/// `archives(dir)` : les `.scs` du dossier (2048 au plus), triées par nom. Erreur = code (`ENOENT`…).
pub fn archives(dir: &Path) -> (Vec<Value>, Option<String>) {
    let liste = match std::fs::read_dir(dir) { Ok(l) => l, Err(e) => return (Vec::new(), Some(code_erreur(&e))) };
    let mut fichiers: Vec<Value> = liste.filter_map(Result::ok)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| e.file_name().to_str().map(String::from).filter(|n| n.to_lowercase().ends_with(".scs")).map(|n| (e.path(), n)))
        .take(MAX_ARCHIVES)
        .map(|(chemin, nom)| decrire(&chemin, &nom)).collect();
    let cle = |v: &Value| v["name"].as_str().unwrap_or("").to_string();
    fichiers.sort_by(|a, b| { let (a, b) = (cle(a), cle(b)); a.to_lowercase().cmp(&b.to_lowercase()).then(a.cmp(&b)) });
    (fichiers, None)
}

fn inventaire_du_jeu(documents: &Path, id: &'static str, nom: &'static str, installes: &[Jeu]) -> Value {
    static MONTE: OnceLock<Regex> = OnceLock::new();
    static VERSION: OnceLock<Regex> = OnceLock::new();
    let journal = lire_journal(&documents.join(nom).join("game.log.txt"));
    let mut candidats: Vec<PathBuf> = installes.iter().filter(|g| g.id == id)
        .map(|g| g.bin.parent().and_then(Path::parent).map_or_else(|| g.bin.clone(), Path::to_path_buf)).collect();
    if let Some(r) = racine_depuis_journal(&journal.texte).filter(|r| dossier_bin(r).is_some()) { candidats.push(r); }
    let dir = candidats.into_iter().next();
    let (mut fichiers, erreur) = dir.as_deref().map_or((Vec::new(), None), archives);
    let (mods, erreur_mods) = archives(&documents.join(nom).join("mod"));
    let montes: Vec<String> = motif(&MONTE, r"\[fs\] device (.+?) mounted to (?:scs|mod) pool\.").captures_iter(&journal.texte)
        .map(|c| c[1].replace('\\', "/").rsplit('/').next().unwrap_or("").to_lowercase()).collect();
    for f in &mut fichiers {
        let n = f["name"].as_str().unwrap_or("").to_lowercase();
        f["mountedInLastLog"] = json!(montes.contains(&n));
    }
    let empreinte: Vec<Value> = fichiers.iter().map(|f| json!([f["name"], f.get("bytes"), f.get("modified")])).collect();
    let version = motif(&VERSION, r"(?i)Game version:\s*([^\r\n]+)").captures(&journal.texte).map(|c| c[1].to_string());
    let mut jeu = json!({ "id": id, "name": nom, "installed": dir.is_some(), "dir": dir.map(|d| d.to_string_lossy().into_owned()),
        "files": fichiers, "mods": mods, "modsError": erreur_mods,
        "log": { "modified": journal.modifie, "truncated": journal.tronque, "error": journal.erreur },
        "version": version, "fingerprint": sha256_hex(Value::Array(empreinte).to_string().as_bytes()),
        "mapStatus": "legacy-tiles", "coachFields": "awaiting-live-verification" });
    if let Some(e) = erreur { jeu["error"] = json!(e); }
    jeu
}

/// `scan` avec des jeux déjà trouvés : `{checkedAt, games: {ets2, ats}}`.
pub fn contenu_avec(documents: &Path, installes: &[Jeu]) -> Value {
    let jeux: Map<String, Value> = JEUX.iter()
        .map(|(id, nom, _)| (id.to_string(), inventaire_du_jeu(documents, id, nom, installes))).collect();
    json!({ "checkedAt": date_iso(SystemTime::now()), "games": jeux })
}

/// `gameContent()` : inventaire des deux jeux (dossier Documents de l'utilisateur + dossiers ajoutés).
/// Un seul inventaire à la fois : c'est à l'appelant de ne pas en lancer deux en même temps.
pub fn contenu(documents: &Path, custom_paths: &[String]) -> Result<Value, String> {
    Ok(contenu_avec(documents, &trouver_jeux(custom_paths)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detection::essai::{dossier, faux_jeu};

    // Port de « lecture des archives sans modification, DLC présents distincts de leur activation »
    #[test]
    fn archives_lues_sans_modification() {
        let racine = dossier("contenu");
        let dir = racine.join("game");
        let bin = faux_jeu(&dir, "eurotrucks2.exe");
        let docs = racine.join("docs");
        let logs = docs.join("Euro Truck Simulator 2");
        std::fs::create_dir_all(logs.join("mod")).unwrap();
        let data = [83u8, 67, 83, 35, 2, 0, 0, 0];
        std::fs::write(dir.join("dlc_test.scs"), data).unwrap();
        std::fs::write(dir.join("dlc_bad.scs"), "broken").unwrap();
        std::fs::write(dir.join("base.SCS"), [0x50, 0x4b, 3, 4]).unwrap();
        std::fs::write(logs.join("mod/mon_mod.scs"), [0x50, 0x4b, 3, 4]).unwrap();
        std::fs::write(logs.join("game.log.txt"), format!("Game version: 1.53.2.0s\n[fs] device {}/dlc_test.scs mounted to scs pool.", dir.display())).unwrap();
        let jeux = [Jeu { id: "ets2", name: "Euro Truck Simulator 2", dir: dir.clone(), bin }];
        let r = contenu_avec(&docs, &jeux);
        let ets2 = &r["games"]["ets2"];
        assert_eq!(ets2["installed"], true);
        assert_eq!(r["games"]["ats"]["installed"], false);
        assert_eq!(r["games"]["ats"]["modsError"], "ENOENT");
        assert_eq!(ets2["version"], "1.53.2.0s");
        let noms: Vec<&str> = ets2["files"].as_array().unwrap().iter().map(|f| f["name"].as_str().unwrap()).collect();
        assert_eq!(noms, ["base.SCS", "dlc_bad.scs", "dlc_test.scs"]);
        let bon = &ets2["files"][2];
        assert_eq!((&bon["format"], &bon["mountedInLastLog"], &bon["kind"]), (&json!("HashFS 2"), &json!(true), &json!("dlc")));
        assert_eq!(ets2["files"][1]["readable"], false);
        assert_eq!((&ets2["files"][0]["format"], &ets2["files"][0]["kind"]), (&json!("ZIP"), &json!("base")));
        assert_eq!(ets2["mods"][0]["name"], "mon_mod.scs");
        assert_eq!(ets2["fingerprint"].as_str().unwrap().len(), 64);
        assert_eq!(contenu_avec(&docs, &jeux)["games"]["ets2"]["fingerprint"], ets2["fingerprint"], "empreinte stable");
        assert_eq!(std::fs::read(dir.join("dlc_test.scs")).unwrap(), data);
        assert_eq!(archives(&racine.join("missing")).1.as_deref(), Some("ENOENT"));
    }

    #[test]
    fn jeu_retrouve_par_son_journal() {
        let racine = dossier("contenu-journal");
        let dir = racine.join("Mon ATS");
        faux_jeu(&dir, "amtrucks.exe");
        let docs = racine.join("docs");
        std::fs::create_dir_all(docs.join("American Truck Simulator")).unwrap();
        std::fs::write(docs.join("American Truck Simulator/game.log.txt"),
            format!("00:00 [sys] Command line: \"{}/bin/win_x64/amtrucks.exe\" -64bit", dir.display())).unwrap();
        let r = contenu_avec(&docs, &[]);
        assert_eq!(r["games"]["ats"]["dir"], json!(dir.to_string_lossy()));
        assert!(r["checkedAt"].as_str().unwrap().ends_with('Z'));
    }

    // Port de « chemin de jeu tiré du journal, espaces et guillemets compris »
    #[test]
    fn chemin_tire_du_journal() {
        assert_eq!(racine_depuis_journal("00:00 [sys] Command line: \"D:\\Steam\\Euro Truck Simulator 2\\bin\\win_x64\\eurotrucks2.exe\" -pure"),
            Some(normaliser("D:\\Steam\\Euro Truck Simulator 2")));
        assert_eq!(racine_depuis_journal("rien"), None);
    }
}
