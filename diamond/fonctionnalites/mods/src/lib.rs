//! Mods (`tch-mods`) : partie « hôte » de l'analyse des mods (port de `modsAnalyse` et de `mods:ouvrir`,
//! main.js), en Rust, sans Tauri. L'analyse elle-même est le programme séparé `tch-mods/analyse.js`
//! (GPL-3), lancé avec un `node` fourni à part : rien de GPL n'est compilé ici.
//! Lecture seule : rien n'est modifié dans les mods, les profils ni le jeu.
use serde_json::{json, Value};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use tch_atelier::Atelier;

mod demande;

static EN_COURS: AtomicBool = AtomicBool::new(false);

/// Libère « une analyse à la fois » et efface le dossier temporaire, même en cas d'erreur.
struct Nettoyage(PathBuf);
impl Drop for Nettoyage {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
        EN_COURS.store(false, Ordering::SeqCst);
    }
}

/// Nouveau dossier temporaire `tch-mods-…` (créé, jamais réutilisé).
fn dossier_temporaire() -> Result<PathBuf, String> {
    static N: AtomicUsize = AtomicUsize::new(0);
    for _ in 0..20 {
        let nano = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_nanos());
        let d = std::env::temp_dir().join(format!("tch-mods-{}-{nano:x}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        if std::fs::create_dir(&d).is_ok() { return Ok(d); }
    }
    Err("Impossible de créer le dossier temporaire de l'analyse.".into())
}

/// Lance `programme` directement (jamais de shell) ; sous Windows sans fenêtre de console.
fn commande(programme: &Path) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(programme);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    c
}

/// `mods.analyser(g)` : prépare la demande (mods actifs lus dans chaque profile.sii déchiffré, sauvegarde la
/// plus récente des 3 profils les plus récents déchiffrée dans un dossier temporaire), lance
/// `node <tch_mods>/analyse.js demande.json` et renvoie son rapport. Une seule analyse à la fois.
///
/// - `game` : `'ats'`, sinon ETS2 ; `documents` : dossier Documents de l'utilisateur (celui donné à
///   `Atelier::new`) ; `dossier_jeu` : dossier d'installation du jeu trouvé par l'appelant (`None` si absent) ;
///   `tch_mods` : dossier tch-mods installé (il doit rester à côté de tch-map/, dont il lit `lecteur/`) ;
///   `node` : programme Node fourni.
/// - `progression` reçoit `{game, etape}` (`profils`, puis les étapes du programme).
///
/// Bloquant (déchiffrement, analyse de plusieurs secondes) : à appeler hors du fil principal.
pub fn analyser(game: &str, atelier: &Atelier, documents: &Path, dossier_jeu: Option<&Path>, tch_mods: &Path, node: &Path,
    progression: &dyn Fn(Value)) -> Result<Value, String> {
    let game = if game == "ats" { "ats" } else { "ets2" };
    if EN_COURS.swap(true, Ordering::SeqCst) { return Err("Une analyse est déjà en cours.".into()); }
    let tmp = match dossier_temporaire() {
        Ok(d) => d,
        Err(e) => { EN_COURS.store(false, Ordering::SeqCst); return Err(e); }
    };
    let _nettoyage = Nettoyage(tmp.clone());
    let envoyer = |etape: &Value| progression(json!({ "game": game, "etape": etape }));
    envoyer(&json!("profils"));
    let dem = demande::preparer(game, atelier, documents, dossier_jeu, &tmp)?;
    let f_dem = tmp.join("demande.json");
    std::fs::write(&f_dem, dem.to_string()).map_err(|_| "Impossible d'écrire la demande d'analyse.".to_string())?;
    let mut enfant = commande(node).arg(tch_mods.join("analyse.js")).arg(&f_dem)
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null())
        .spawn().map_err(|_| "Impossible de lancer l’analyse.".to_string())?;
    let (mut rapport, mut erreur) = (None, None::<String>);
    if let Some(sortie) = enfant.stdout.take() {
        for ligne in BufReader::new(sortie).split(b'\n').map_while(Result::ok) {
            let ligne = String::from_utf8_lossy(&ligne);
            let Some(m) = ligne.trim_end_matches('\r').strip_prefix("@TCH ").and_then(|t| serde_json::from_str::<Value>(t).ok()) else { continue };
            match m["etape"].as_str() {
                Some("fini") => rapport = Some(m["rapport"].clone()),
                Some("erreur") => erreur = Some(m["message"].as_str().map_or_else(|| m["message"].to_string(), String::from)),
                _ => envoyer(&m["etape"]),
            }
        }
    }
    let _ = enfant.wait();
    match rapport {
        Some(r) if !r.is_null() => Ok(r),
        _ => Err(erreur.unwrap_or_else(|| "L’analyse s’est arrêtée.".into())),
    }
}

/// Ce que `mods.ouvrir(q)` doit ouvrir ; l'appelant fait l'ouverture.
#[derive(Debug, Clone, PartialEq)]
pub enum Cible {
    /// Page Steam Workshop du mod (identifiant numérique seulement) : à ouvrir dans le navigateur.
    Url(String),
    /// Fichier du mod existant : à montrer dans l'Explorateur (sélectionné).
    Montrer(PathBuf),
    /// Dossier des mods du jeu : à ouvrir.
    Dossier(PathBuf),
}

/// Nom simple d'un fichier (`path.basename`, séparateurs `/` et `\`) ; `.` et `..` refusés.
fn nom_simple(t: &str) -> &str {
    let n = t.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or("");
    if n == "." || n == ".." { "" } else { n }
}

/// `mods.ouvrir(q)` avec `q = {game, workshopId?, fichier?}`. `documents` : dossier Documents de l'utilisateur.
pub fn ouvrir_cible(q: &Value, documents: &Path) -> Cible {
    let ws = match &q["workshopId"] { Value::String(s) => s.clone(), Value::Number(n) if n.is_u64() => n.to_string(), _ => String::new() };
    if (1..=20).contains(&ws.len()) && ws.bytes().all(|b| b.is_ascii_digit()) {
        return Cible::Url(format!("https://steamcommunity.com/sharedfiles/filedetails/?id={ws}"));
    }
    let game = if q["game"] == "ats" { "ats" } else { "ets2" };
    let dir = demande::dossier_documents(documents, game).join("mod");
    let nom = nom_simple(q["fichier"].as_str().unwrap_or(""));
    if !nom.is_empty() && dir.join(nom).exists() { return Cible::Montrer(dir.join(nom)); }
    Cible::Dossier(dir)
}

#[cfg(test)]
mod tests;
