//! Copies de secours faites par le Hub : `<copies>/<jeu>/<profiles|steam_profiles>/<dossier>/<date>`.
//! Création, restauration, suppression ; suppression d'un profil du jeu (après une copie).
use crate::fichiers::{copier_dossier, ecrire_atomique, remplacer_dossier, sous_dossiers};
use crate::{nom_sur, Atelier, Profil, Resultat};
use serde_json::{json, Value};
use std::fs;
use std::io::ErrorKind;

const ETIQUETTE: &str = ".etiquette";

/// Nom de copie : chiffres, « _ » et « - » seulement.
fn verifier_nom_copie(nom: &str) -> Result<(), String> {
    if nom_sur(nom, |c| c.is_ascii_digit() || c == '_' || c == '-') { Ok(()) } else { Err("Sauvegarde inconnue.".into()) }
}

impl Atelier {
    /// Copies d'un profil `[{name, label}]`, de la plus récente à la plus ancienne.
    pub(crate) fn liste_copies(&self, p: &Profil) -> Vec<Value> {
        let mut noms = sous_dossiers(&p.store);
        noms.sort_by(|a, b| b.cmp(a));
        noms.into_iter().map(|n| {
            let label = fs::read(p.store.join(&n).join(ETIQUETTE)).map(|o| String::from_utf8_lossy(&o).into_owned()).unwrap_or_default();
            json!({ "name": n, "label": label })
        }).collect()
    }

    /// Copie tout le dossier du profil. Nom `AAAA-MM-JJ_HH-MM-SS` (heure locale) ; si une copie porte déjà
    /// ce nom (deux copies dans la même seconde, défaut G18), on ajoute `_02`, `_03`… au lieu de les mélanger.
    pub(crate) fn creer_copie(&self, p: &Profil, etiquette: &str) -> Result<String, String> {
        if !p.dir.is_dir() { return Err("Dossier du profil introuvable.".into()); }
        fs::create_dir_all(&p.store).map_err(|_| "Impossible de créer le dossier des copies.".to_string())?;
        let base = chrono::Local::now().format("%Y-%m-%d_%H-%M-%S").to_string();
        let mut essai = 1;
        let (nom, dst) = loop {
            let nom = if essai == 1 { base.clone() } else { format!("{base}_{essai:02}") };
            let dst = p.store.join(&nom);
            match fs::create_dir(&dst) {
                Ok(()) => break (nom, dst),
                Err(e) if e.kind() == ErrorKind::AlreadyExists && essai < 99 => essai += 1,
                Err(_) => return Err("Impossible de créer la copie du profil.".into()),
            }
        };
        let res = copier_dossier(&p.dir, &dst).and_then(|_| ecrire_atomique(&dst.join(ETIQUETTE), etiquette.as_bytes()));
        if res.is_err() {
            let _ = fs::remove_dir_all(&dst);
            return Err("Copie du profil impossible : rien n'a été modifié.".into());
        }
        Ok(nom)
    }

    /// `atelier.backup(id)` : `data` = nom de la copie.
    pub fn backup(&self, id: &str) -> Resultat {
        let p = self.resoudre(id)?;
        Ok(json!(self.creer_copie(&p, "Sauvegarde manuelle")?))
    }

    /// `atelier.restore(id, name)` : le profil actuel est d'abord copié « Avant restauration » (sauf profil
    /// supprimé), puis remplacé d'un coup par la copie (préparée à côté, jamais à moitié recopiée).
    pub fn restore(&self, id: &str, nom: &str) -> Resultat {
        let p = self.resoudre(id)?;
        self.exiger_ferme(p.jeu, "avant de restaurer.")?;
        verifier_nom_copie(nom)?;
        let src = p.store.join(nom);
        if !src.is_dir() { return Err("Sauvegarde introuvable.".into()); }
        if p.dir.exists() { self.creer_copie(&p, "Avant restauration")?; }
        if let Some(parent) = p.dir.parent() { let _ = fs::create_dir_all(parent); }
        remplacer_dossier(&src, &p.dir, &[ETIQUETTE]).map_err(|_| "Restauration impossible : le profil n'a pas été modifié.".to_string())?;
        Ok(json!(true))
    }

    /// `atelier.deleteBackup(id, name)` : supprime une copie du Hub (ne touche pas au jeu).
    pub fn delete_backup(&self, id: &str, nom: &str) -> Resultat {
        let p = self.resoudre(id)?;
        verifier_nom_copie(nom)?;
        let dir = p.store.join(nom);
        if !dir.is_dir() { return Err("Sauvegarde introuvable.".into()); }
        fs::remove_dir_all(&dir).map_err(|_| "Suppression impossible.".to_string())?;
        if fs::read_dir(&p.store).is_ok_and(|mut d| d.next().is_none()) { let _ = fs::remove_dir(&p.store); }
        Ok(json!(true))
    }

    /// `atelier.deleteProfile(id)` : copie « Avant suppression » puis suppression (récupérable dans
    /// « Profils supprimés »). Refuse les profils Steam Cloud.
    pub fn delete_profile(&self, id: &str) -> Resultat {
        let p = self.resoudre(id)?;
        self.exiger_ferme(p.jeu, "avant de supprimer un profil.")?;
        if p.kind == "steam_profiles" {
            return Err("Ce profil est synchronisé par Steam Cloud : supprime-le depuis le jeu (choix du profil), sinon Steam risque de le remettre.".into());
        }
        if !p.dir.is_dir() { return Err("Dossier du profil introuvable.".into()); }
        let backup_name = self.creer_copie(&p, "Avant suppression")?;
        fs::remove_dir_all(&p.dir).map_err(|_| "Suppression du profil impossible (copie gardée).".to_string())?;
        Ok(json!({ "backupName": backup_name }))
    }

    /// `atelier.purgeDeleted(id)` : efface toutes les copies d'un profil déjà supprimé (définitif).
    pub fn purge_deleted(&self, id: &str) -> Resultat {
        let p = self.resoudre(id)?;
        if p.dir.exists() { return Err("Ce profil existe encore : supprime d'abord le profil.".into()); }
        if !p.store.exists() { return Err("Aucune copie à effacer.".into()); }
        fs::remove_dir_all(&p.store).map_err(|_| "Suppression impossible.".to_string())?;
        Ok(json!(true))
    }
}

#[cfg(test)]
mod tests {
    use crate::essais::{atelier, faux_profil};
    use std::fs;

    #[test]
    fn copie_restauration_et_meme_seconde() {
        let (a, docs, _) = atelier(&[]);
        let id = faux_profil(&docs, "ets2", "profiles", "Jean");
        let p = a.resoudre(&id).unwrap();
        let n1 = a.backup(&id).unwrap();
        let n2 = a.backup(&id).unwrap();
        assert_ne!(n1, n2, "deux copies dans la même seconde ne doivent pas se mélanger (G18)");
        let copies = a.liste_copies(&p);
        assert_eq!(copies.len(), 2);
        assert_eq!(copies[0]["label"], "Sauvegarde manuelle");
        // le profil change, puis on restaure la première copie
        fs::write(p.dir.join("profile.sii"), "modifié").unwrap();
        fs::write(p.dir.join("nouveau.txt"), "x").unwrap();
        assert_eq!(a.restore(&id, n1.as_str().unwrap()).unwrap(), true);
        assert!(fs::read_to_string(p.dir.join("profile.sii")).unwrap().starts_with("SiiNunit"));
        assert!(!p.dir.join("nouveau.txt").exists());
        assert!(!p.dir.join(".etiquette").exists());
        let copies = a.liste_copies(&p);
        assert_eq!(copies.len(), 3);
        assert!(copies.iter().any(|c| c["label"] == "Avant restauration"));
        assert_eq!(a.restore(&id, "../x").unwrap_err(), "Sauvegarde inconnue.");
        assert_eq!(a.restore(&id, "2000-01-01_00-00-00").unwrap_err(), "Sauvegarde introuvable.");
        assert_eq!(a.delete_backup(&id, "").unwrap_err(), "Sauvegarde inconnue.");
    }

    #[test]
    fn suppression_profils_supprimes_et_purge() {
        let (a, docs, _) = atelier(&[]);
        let id = faux_profil(&docs, "ats", "profiles", "Bob");
        let cloud = faux_profil(&docs, "ats", "steam_profiles", "Nuage");
        assert!(a.delete_profile(&cloud).unwrap_err().contains("Steam Cloud"));
        assert_eq!(a.purge_deleted(&id).unwrap_err(), "Ce profil existe encore : supprime d'abord le profil.");
        let r = a.delete_profile(&id).unwrap();
        assert!(r["backupName"].is_string());
        assert!(!a.resoudre(&id).unwrap().dir.exists());
        let sup = a.deleted_profiles().unwrap();
        assert_eq!(sup.as_array().unwrap().len(), 1);
        assert_eq!(sup[0]["name"], "Bob");
        assert_eq!(sup[0]["backups"][0]["label"], "Avant suppression");
        // restauration d'un profil supprimé : pas de copie « Avant restauration »
        a.restore(&id, sup[0]["backups"][0]["name"].as_str().unwrap()).unwrap();
        assert!(a.resoudre(&id).unwrap().dir.join("profile.sii").exists());
        assert_eq!(a.deleted_profiles().unwrap(), serde_json::json!([]));
        fs::remove_dir_all(a.resoudre(&id).unwrap().dir).unwrap();
        assert_eq!(a.purge_deleted(&id).unwrap(), true);
        assert_eq!(a.purge_deleted(&id).unwrap_err(), "Aucune copie à effacer.");
        assert_eq!(a.backup(&id).unwrap_err(), "Dossier du profil introuvable.");
    }

    #[test]
    fn suppression_d_une_copie_et_jeu_ouvert() {
        let (a, docs, _) = atelier(&["eurotrucks2.exe"]);
        let id = faux_profil(&docs, "ets2", "profiles", "Lea");
        let n = a.backup(&id).unwrap();
        assert!(a.restore(&id, n.as_str().unwrap()).unwrap_err().starts_with("Ferme Euro Truck Simulator 2"));
        assert!(a.delete_profile(&id).unwrap_err().starts_with("Ferme Euro Truck Simulator 2"));
        assert_eq!(a.delete_backup(&id, n.as_str().unwrap()).unwrap(), true);
        assert!(!a.resoudre(&id).unwrap().store.exists(), "dossier vide retiré");
    }
}
