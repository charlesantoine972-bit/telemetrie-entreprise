//! Mise à jour automatique de Diamond depuis GitHub Releases, comme la bêta (electron-updater) :
//! recherche au démarrage puis toutes les 30 min, téléchargement au clic sur « Mettre à jour »,
//! vérification de l'empreinte SHA-256 annoncée par la fiche `diamond-latest.json`, puis installation
//! silencieuse et redémarrage (fait par la coquille avec `commande_installation`).
//!
//! Même niveau de protection que la version classique (S7) : HTTPS, dépôt fixe, empreinte vérifiée.
//! Une signature (tauri-plugin-updater) protégerait aussi contre un compte GitHub piraté : à faire
//! quand une clé de signature existera.
use crate::canal::{self, Fiche};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

#[derive(Debug, Clone, PartialEq)]
enum Etape { Dev, Repos, Recherche, Rien, Disponible, Telechargement(u8), Prete(PathBuf), Erreur, Echec }

struct Interne { etape: Etape, fiche: Option<(String, Fiche)>, message: Option<String> }

/// Service de mise à jour, partagé entre la coquille et le fil de téléchargement.
#[derive(Clone)]
pub struct MisesAJour { dossier: PathBuf, actuelle: String, interne: Arc<Mutex<Interne>> }

fn agent(delai: u64) -> ureq::Agent {
    let tls = ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build();
    ureq::Agent::config_builder()
        .https_only(true).timeout_global(Some(Duration::from_secs(delai))).http_status_as_error(true)
        .max_redirects(5).user_agent("Truck-and-Coach-Hub-Diamond").tls_config(tls).build().into()
}

fn lire_json(url: &str) -> Result<Value, String> {
    let mut r = agent(15).get(url).header("Accept", "application/vnd.github+json").call().map_err(|e| match e {
        ureq::Error::StatusCode(404) => "La Release ne contient pas de fiche de mise à jour.".to_string(),
        ureq::Error::StatusCode(403 | 429) => "GitHub limite les recherches pour le moment : nouvel essai plus tard.".to_string(),
        ureq::Error::StatusCode(c) => format!("GitHub a répondu une erreur ({c})."),
        _ => "GitHub est injoignable : vérifie la connexion Internet.".to_string(),
    })?;
    let texte = r.body_mut().with_config().limit(2 * 1024 * 1024).read_to_string()
        .map_err(|_| "Réponse de GitHub illisible.".to_string())?;
    serde_json::from_str(&texte).map_err(|_| "Réponse de GitHub illisible.".to_string())
}

impl MisesAJour {
    /// `actif` = faux pour une version de test ou hors Windows : l'état reste « dev » (mode test).
    pub fn new(dossier: PathBuf, actuelle: &str, actif: bool) -> Self {
        let etape = if actif { Etape::Repos } else { Etape::Dev };
        MisesAJour { dossier, actuelle: actuelle.to_string(), interne: Arc::new(Mutex::new(Interne { etape, fiche: None, message: None })) }
    }

    fn verrou(&self) -> MutexGuard<'_, Interne> { self.interne.lock().unwrap_or_else(|e| e.into_inner()) }

    /// Forme de `updateStatus()` du contrat.
    pub fn etat(&self) -> Value {
        let i = self.verrou();
        let version = i.fiche.as_ref().map(|(_, f)| crate::version_affichee(&f.version));
        let (state, progress) = match &i.etape {
            Etape::Dev => ("dev", None), Etape::Repos => ("idle", None), Etape::Recherche => ("checking", None),
            Etape::Rien => ("none", None), Etape::Disponible => ("available", None),
            Etape::Telechargement(p) => ("downloading", Some(*p)), Etape::Prete(_) => ("ready", Some(100)),
            Etape::Erreur => ("error", None), Etape::Echec => ("failed", None),
        };
        let mut e = json!({ "state": state, "version": version, "current": crate::version_affichee(&self.actuelle) });
        if let Some(p) = progress { e["progress"] = json!(p); }
        if let Some((_, f)) = &i.fiche { e["notes"] = json!(f.notes); }
        if let Some(m) = &i.message { e["message"] = json!(m); }
        e
    }

    /// `checkUpdate()` : cherche une Release Diamond plus récente (bloquant : à appeler hors du fil de l'interface).
    pub fn verifier(&self) -> Value {
        {
            let mut i = self.verrou();
            if matches!(i.etape, Etape::Dev | Etape::Telechargement(_) | Etape::Prete(_) | Etape::Recherche) { drop(i); return self.etat(); }
            i.etape = Etape::Recherche;
        }
        let r = (|| -> Result<Option<(String, Fiche)>, String> {
            let Some(etiquette) = canal::plus_recente(&lire_json(&canal::adresse_liste())?, &self.actuelle) else { return Ok(None) };
            let fiche = canal::lire_fiche(&lire_json(&canal::adresse_fichier(&etiquette, canal::FICHE))?)?;
            Ok(Some((etiquette, fiche)))
        })();
        let mut i = self.verrou();
        match r {
            Ok(None) => { i.etape = Etape::Rien; i.fiche = None; i.message = None; }
            Ok(Some(f)) => { i.etape = Etape::Disponible; i.fiche = Some(f); i.message = None; }
            Err(e) => { i.etape = Etape::Erreur; i.message = Some(e); }
        }
        drop(i);
        self.etat()
    }

    /// `downloadUpdate()` : lance le téléchargement en arrière-plan. `true` si lancé.
    pub fn telecharger(&self) -> bool {
        let (etiquette, fiche) = {
            let mut i = self.verrou();
            if !matches!(i.etape, Etape::Disponible | Etape::Echec) { return false; }
            let Some(f) = i.fiche.clone() else { return false };
            i.etape = Etape::Telechargement(0);
            f
        };
        let moi = self.clone();
        std::thread::spawn(move || {
            let r = moi.recevoir(&etiquette, &fiche);
            let mut i = moi.verrou();
            match r {
                Ok(p) => { i.etape = Etape::Prete(p); i.message = None; }
                Err(e) => { i.etape = Etape::Echec; i.message = Some(e); }
            }
        });
        true
    }

    fn recevoir(&self, etiquette: &str, f: &Fiche) -> Result<PathBuf, String> {
        std::fs::create_dir_all(&self.dossier).map_err(|_| "Dossier de téléchargement impossible à créer.".to_string())?;
        let final_ = self.dossier.join(&f.fichier);
        let partiel = self.dossier.join(format!("{}.part", f.fichier));
        let r = (|| -> Result<(), String> {
            let mut rep = agent(600).get(&canal::adresse_fichier(etiquette, &f.fichier)).call()
                .map_err(|_| "Téléchargement impossible : vérifie la connexion Internet.".to_string())?;
            let mut lecteur = rep.body_mut().with_config().limit(f.taille + 1).reader();
            let mut sortie = std::fs::File::create(&partiel).map_err(|_| "Écriture du fichier impossible.".to_string())?;
            let (mut empreinte, mut recu, mut tampon) = (Sha256::new(), 0u64, vec![0u8; 64 * 1024]);
            loop {
                let n = lecteur.read(&mut tampon).map_err(|_| "Téléchargement interrompu.".to_string())?;
                if n == 0 { break; }
                recu += n as u64;
                if recu > f.taille { return Err("Fichier plus gros qu'annoncé : refusé.".into()); }
                empreinte.update(&tampon[..n]);
                sortie.write_all(&tampon[..n]).map_err(|_| "Écriture du fichier impossible.".to_string())?;
                self.verrou().etape = Etape::Telechargement((recu * 100 / f.taille).min(99) as u8);
            }
            sortie.sync_all().map_err(|_| "Écriture du fichier impossible.".to_string())?;
            if recu != f.taille { return Err("Fichier incomplet.".into()); }
            if hex(&empreinte.finalize()) != f.sha256 { return Err("Empreinte du fichier incorrecte : refusé.".into()); }
            std::fs::rename(&partiel, &final_).map_err(|_| "Écriture du fichier impossible.".to_string())
        })();
        if r.is_err() { let _ = std::fs::remove_file(&partiel); }
        r.map(|_| final_)
    }

    /// `installUpdate()` : programme d'installation prêt et ses arguments (NSIS de Tauri : silencieux,
    /// mode mise à jour, relancer l'appli après). `None` si rien n'est prêt.
    pub fn commande_installation(&self) -> Option<(PathBuf, [&'static str; 3])> {
        match &self.verrou().etape { Etape::Prete(p) if p.is_file() => Some((p.clone(), ["/S", "/UPDATE", "/R"])), _ => None }
    }

    /// Range : efface les anciens installateurs téléchargés (sauf celui qui est prêt).
    pub fn nettoyer(&self) {
        let garde = self.commande_installation().map(|(p, _)| p);
        if let Ok(l) = std::fs::read_dir(&self.dossier) {
            for e in l.flatten() {
                let p = e.path();
                if Some(&p) != garde.as_ref() && p.extension().is_some_and(|x| x == "exe" || x == "part") { let _ = std::fs::remove_file(p); }
            }
        }
    }

    pub fn dossier(&self) -> &Path { &self.dossier }
}

fn hex(o: &[u8]) -> String { o.iter().map(|b| format!("{b:02x}")).collect() }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_test_sans_reseau() {
        let m = MisesAJour::new(std::env::temp_dir().join("tch-maj-dev"), "0.4.0", false);
        assert_eq!(m.etat()["state"], "dev");
        assert_eq!(m.verifier()["state"], "dev", "pas de recherche en mode test");
        assert!(!m.telecharger());
        assert!(m.commande_installation().is_none());
        assert_eq!(m.etat()["current"], "Diamond 0.4");
    }

    #[test]
    fn rien_a_telecharger_sans_version_disponible() {
        let m = MisesAJour::new(std::env::temp_dir().join("tch-maj-repos"), "0.4.0", true);
        assert_eq!(m.etat()["state"], "idle");
        assert!(!m.telecharger());
    }

    #[test]
    fn empreinte_hex() {
        assert_eq!(hex(&Sha256::digest(b"abc")), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }

    /// Vrai GitHub (réseau) : `cargo test -p tch-mises-a-jour -- --ignored`.
    #[test]
    #[ignore]
    fn vraie_recherche_github() {
        let m = MisesAJour::new(std::env::temp_dir().join("tch-maj-reseau"), "0.3.0", true);
        let e = m.verifier();
        println!("{e}");
        assert_eq!(e["state"], "available");
        // Téléchargement réel : taille et empreinte SHA-256 de la fiche publiée par le workflow.
        assert!(m.telecharger());
        for _ in 0..600 {
            if !matches!(m.etat()["state"].as_str(), Some("downloading")) { break; }
            std::thread::sleep(Duration::from_millis(200));
        }
        println!("{}", m.etat());
        assert_eq!(m.etat()["state"], "ready");
        assert!(m.commande_installation().is_some());
        m.nettoyer();
        let rien = MisesAJour::new(std::env::temp_dir().join("tch-maj-reseau2"), "99.0.0", true);
        assert_eq!(rien.verifier()["state"], "none");
    }
}
