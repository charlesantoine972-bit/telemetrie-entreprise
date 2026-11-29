//! Carte du jeu : état de la carte tirée des fichiers du jeu (port de `carteJeu` de main.js, partie lecture).
//! Résultat dans `<données>/TCH Map/<jeu>/<date>/`, désigné par `<données>/TCH Map/<jeu>/courant.txt`
//! (un nouveau dossier à chaque fois : la carte affichée garde ses fichiers ouverts pendant la mise à jour).
//! La préparation elle-même (programme séparé extraire.cjs) est dans extraction.rs.
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::process::Child;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Doit suivre `FORMAT` de tch-map/outils/extraction/tuiles.ts.
pub const CARTE_FORMAT: u64 = 4;

/// Rappel de progression : reçoit `{game, etape, s, mo, fait, total, auto, version, message?}`.
pub type Progression = Arc<dyn Fn(Value) + Send + Sync>;
/// Rappel « fini » : `(jeu, rev)` ; l'appelant prévient le serveur de carte (`{type: 'donnees', game, rev}`)
/// et peut lancer la préparation de l'autre jeu 5 s plus tard s'il en a besoin (`a_preparer`).
pub(crate) type Fini = Arc<dyn Fn(&str, &str) + Send + Sync>;

#[derive(Default)]
pub(crate) struct Etat {
    /// Une préparation est en cours (y compris la seconde d'attente avant le nouvel essai).
    pub actif: bool,
    pub game: &'static str,
    /// Dernier avancement `{etape, s, mo, fait, total, auto, version}`.
    pub avance: Option<Map<String, Value>>,
    pub enfant: Option<Child>,
    pub annule: bool,
}

pub(crate) struct Interne {
    pub donnees: PathBuf,
    pub tch_map: PathBuf,
    pub node: PathBuf,
    pub etat: Mutex<Etat>,
    pub fini: Mutex<Option<Fini>>,
    /// Arrêt si plus rien n'avance pendant ce temps (3 min ; plus court dans les tests).
    pub garde: Duration,
    pub pause_essai: Duration,
}

/// Préparation de la carte du jeu. Partageable entre fils (`Clone` = même préparation).
#[derive(Clone)]
pub struct CarteJeu { pub(crate) i: Arc<Interne> }

/// Liste `[[nom, taille, date ms], …]` des `.scs` du dossier du jeu, triée par nom (`None` si illisible).
pub(crate) fn empreinte(dir: &Path) -> Option<Vec<Value>> {
    let mut v = Vec::new();
    for e in std::fs::read_dir(dir).ok()? {
        let e = e.ok()?;
        let nom = e.file_name().to_string_lossy().into_owned();
        if !nom.ends_with(".scs") { continue; }
        let m = std::fs::metadata(e.path()).ok()?;
        v.push(json!([nom, m.len(), crate::processus::ms(m.modified().ok()?)]));
    }
    v.sort_by(|a, b| a[0].as_str().cmp(&b[0].as_str()));
    Some(v)
}

fn trie(v: &Value) -> Option<Vec<Value>> {
    let mut l = v.as_array()?.clone();
    l.sort_by(|a, b| a[0].as_str().cmp(&b[0].as_str()));
    Some(l)
}

/// `champ` d'`info`, `null` sans `info`, omis s'il manque (comme `info && info.version` puis JSON).
fn copier(m: &mut Map<String, Value>, info: Option<&Value>, champs: &[&str]) {
    for k in champs {
        match info {
            None => { m.insert((*k).into(), Value::Null); }
            Some(i) => if let Some(v) = i.get(*k) { m.insert((*k).into(), v.clone()); },
        }
    }
}

impl CarteJeu {
    /// `donnees` : `<données>/TCH Map` ; `tch_map` : dossier tch-map installé ; `node` : programme Node fourni.
    pub fn new(donnees: PathBuf, tch_map: PathBuf, node: PathBuf) -> Self {
        CarteJeu { i: Arc::new(Interne { donnees, tch_map, node, etat: Mutex::new(Etat::default()), fini: Mutex::new(None),
            garde: Duration::from_secs(180), pause_essai: Duration::from_secs(1) }) }
    }

    #[cfg(test)]
    pub(crate) fn avec_delais(donnees: PathBuf, tch_map: PathBuf, node: PathBuf, garde: Duration) -> Self {
        CarteJeu { i: Arc::new(Interne { donnees, tch_map, node, etat: Mutex::new(Etat::default()), fini: Mutex::new(None),
            garde, pause_essai: Duration::from_millis(50) }) }
    }

    /// Rappel appelé quand une nouvelle carte est prête : `(jeu, rev)`.
    pub fn quand_fini(&self, f: impl Fn(&str, &str) + Send + Sync + 'static) {
        if let Ok(mut g) = self.i.fini.lock() { *g = Some(Arc::new(f)); }
    }

    pub(crate) fn dossier(&self, game: &str) -> PathBuf { self.i.donnees.join(game) }

    /// `info.json` de la carte en service (désignée par courant.txt).
    pub(crate) fn info(&self, game: &str) -> Option<Value> {
        let cur = std::fs::read_to_string(self.dossier(game).join("courant.txt")).ok()?;
        let cur = cur.trim();
        if cur.is_empty() || !cur.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') { return None; }
        serde_json::from_str(&std::fs::read_to_string(self.dossier(game).join(cur).join("info.json")).ok()?).ok()
    }

    /// `tchMap.jeuStatut(g)` : `{game, etat: 'a-faire'|'a-jour'|'perimee'|'en-cours'|'sans-jeu', version?, date?, villes?, …}`.
    /// `dossier_jeu` : dossier d'installation du jeu trouvé par l'appelant (`None` si introuvable).
    pub fn statut(&self, game: &str, dossier_jeu: Option<&Path>) -> Value {
        let game = crate::jeu(game);
        if let Ok(e) = self.i.etat.lock() {
            if e.actif && e.game == game {
                let mut m = Map::new();
                m.insert("game".into(), json!(game));
                m.insert("etat".into(), json!("en-cours"));
                if let Some(a) = &e.avance { m.extend(a.clone()); }
                return Value::Object(m);
            }
        }
        let info = self.info(game);
        let mut m = Map::new();
        m.insert("game".into(), json!(game));
        let Some(dir) = dossier_jeu else {
            m.insert("etat".into(), json!(if info.is_some() { "a-jour" } else { "sans-jeu" }));
            copier(&mut m, info.as_ref(), &["version", "date"]);
            return Value::Object(m);
        };
        let Some(info) = info else {
            m.insert("etat".into(), json!("a-faire"));
            return Value::Object(m);
        };
        if info.get("format").and_then(Value::as_f64) != Some(CARTE_FORMAT as f64) {
            m.insert("etat".into(), json!("perimee")); // nouvelle version de la préparation
            copier(&mut m, Some(&info), &["version", "date"]);
            return Value::Object(m);
        }
        // Jeu ou DLC changés ? (comparaison sans tenir compte de l'ordre des fichiers)
        let a_jour = empreinte(dir) == trie(&info["empreinte"]);
        m.insert("etat".into(), json!(if a_jour { "a-jour" } else { "perimee" }));
        copier(&mut m, Some(&info), &["version", "date", "villes"]);
        Value::Object(m)
    }

    /// Une préparation est en cours (n'importe quel jeu).
    pub fn en_cours(&self) -> bool { self.i.etat.lock().map(|e| e.actif).unwrap_or(false) }

    /// Pour le lancement automatique (`carteJeu.auto`) : rien en cours, et carte à faire ou périmée.
    /// L'appelant vérifie le réglage `carteAuto` et l'ordre des jeux (jeu actif d'abord).
    pub fn a_preparer(&self, game: &str, dossier_jeu: Option<&Path>) -> bool {
        !self.en_cours() && matches!(self.statut(game, dossier_jeu)["etat"].as_str(), Some("a-faire" | "perimee"))
    }

    /// `tchMap.annuler()` : arrête la préparation en cours, sans nouvel essai.
    pub fn annuler(&self) {
        if let Ok(mut e) = self.i.etat.lock() {
            e.annule = e.actif;
            if let Some(c) = e.enfant.as_mut() { let _ = c.kill(); }
        }
    }

    /// Anciennes cartes : supprimées quand elles ne sont plus utilisées.
    pub(crate) fn nettoyer(&self, game: &str, garder: &str) {
        let Ok(l) = std::fs::read_dir(self.dossier(game)) else { return };
        for e in l.flatten() {
            let n = e.file_name();
            if n == garder || n == "courant.txt" || n == "journal.txt" { continue; }
            let p = e.path();
            let _ = if p.is_dir() { std::fs::remove_dir_all(&p) } else { std::fs::remove_file(&p) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::essais::dossier;

    /// Fausse carte déjà préparée (courant.txt + info.json).
    fn fausse_carte(donnees: &Path, game: &str, rev: &str, info: Value) {
        std::fs::create_dir_all(donnees.join(game).join(rev)).unwrap();
        std::fs::write(donnees.join(game).join("courant.txt"), format!("{rev}\n")).unwrap();
        std::fs::write(donnees.join(game).join(rev).join("info.json"), info.to_string()).unwrap();
    }

    #[test]
    fn statuts() {
        let d = dossier("statut");
        let (donnees, jeu) = (d.join("TCH Map"), d.join("jeu"));
        std::fs::create_dir_all(&jeu).unwrap();
        let c = CarteJeu::new(donnees.clone(), d.join("tch-map"), "node".into());
        assert_eq!(c.statut("ats", None), json!({ "game": "ats", "etat": "sans-jeu", "version": null, "date": null }));
        assert_eq!(c.statut("x", Some(&jeu)), json!({ "game": "ets2", "etat": "a-faire" }));
        std::fs::write(jeu.join("base.scs"), b"12345").unwrap();
        std::fs::write(jeu.join("def.scs"), b"1").unwrap();
        std::fs::write(jeu.join("autre.txt"), b"1").unwrap();
        let mut emp = empreinte(&jeu).unwrap();
        assert_eq!(emp.len(), 2);
        assert_eq!(emp[0][1], 5);
        emp.reverse(); // ordre différent dans info.json : sans importance
        fausse_carte(&donnees, "ets2", "2026-01-01T00-00-00-000Z", json!({ "format": CARTE_FORMAT, "version": "1.53", "date": "d", "villes": 300, "empreinte": emp }));
        assert_eq!(c.statut("ets2", Some(&jeu)), json!({ "game": "ets2", "etat": "a-jour", "version": "1.53", "date": "d", "villes": 300 }));
        assert_eq!(c.statut("ets2", None), json!({ "game": "ets2", "etat": "a-jour", "version": "1.53", "date": "d" }));
        assert!(!c.a_preparer("ets2", Some(&jeu)));
        std::fs::write(jeu.join("dlc_x.scs"), b"1").unwrap();
        assert_eq!(c.statut("ets2", Some(&jeu))["etat"], "perimee");
        assert!(c.a_preparer("ets2", Some(&jeu)));
        assert!(c.a_preparer("ats", Some(&jeu)));
        // Ancien format
        fausse_carte(&donnees, "ats", "a", json!({ "format": 2, "version": "1.5" }));
        assert_eq!(c.statut("ats", Some(&jeu)), json!({ "game": "ats", "etat": "perimee", "version": "1.5" }));
        // courant.txt piégé
        std::fs::write(donnees.join("ats/courant.txt"), "../a").unwrap();
        assert_eq!(c.statut("ats", Some(&jeu))["etat"], "a-faire");
    }

    #[test]
    fn nettoyage() {
        let d = dossier("nettoyer");
        let c = CarteJeu::new(d.clone(), d.join("tch-map"), "node".into());
        for n in ["ancienne", "garder"] { std::fs::create_dir_all(d.join("ats").join(n)).unwrap(); }
        for n in ["courant.txt", "journal.txt", "reste.tmp"] { std::fs::write(d.join("ats").join(n), "x").unwrap(); }
        c.nettoyer("ats", "garder");
        let mut l: Vec<String> = std::fs::read_dir(d.join("ats")).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into()).collect();
        l.sort();
        assert_eq!(l, ["courant.txt", "garder", "journal.txt"]);
    }
}
