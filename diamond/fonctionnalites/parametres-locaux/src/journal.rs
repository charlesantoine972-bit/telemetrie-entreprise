//! Journal de l'appli : un fichier texte par jour (`Journaux/journal-AAAA-MM-JJ.txt`), une ligne par message.
//! Trois niveaux : « erreurs » (seulement les erreurs), « normal » (+ ce que fait l'appli), « detaille » (+ le détail).
//! Les fichiers plus vieux que la durée choisie sont effacés. Aucun texte venu de l'interface ne devient un chemin.
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub struct Journal { dossier: PathBuf, verrou: Mutex<()> }

/// Rang d'un niveau : erreur 0, info 1, detail 2 (inconnu → detail).
pub fn rang(niveau: &str) -> u8 {
    match niveau { "erreur" | "erreurs" => 0, "info" | "normal" => 1, _ => 2 }
}

/// Le message de niveau `niveau` est-il écrit avec le réglage `reglage` (« erreurs », « normal », « detaille ») ?
pub fn retenu(niveau: &str, reglage: &str) -> bool { rang(niveau) <= rang(reglage) }

fn date_du_nom(nom: &str) -> Option<chrono::NaiveDate> {
    let d = nom.strip_prefix("journal-")?.strip_suffix(".txt")?;
    chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()
}

impl Journal {
    pub fn new(donnees: &Path) -> Self { Journal { dossier: donnees.join(crate::DOSSIER_JOURNAUX), verrou: Mutex::new(()) } }

    pub fn dossier(&self) -> &Path { &self.dossier }

    /// Ajoute une ligne « HH:MM:SS [niveau] texte » au fichier du jour. Les erreurs d'écriture sont ignorées.
    pub fn ecrire(&self, niveau: &str, texte: &str) {
        let _g = self.verrou.lock().unwrap_or_else(|e| e.into_inner());
        let maintenant = chrono::Local::now();
        let nom = format!("journal-{}.txt", maintenant.format("%Y-%m-%d"));
        let etiquette = match rang(niveau) { 0 => "ERREUR", 1 => "info", _ => "détail" };
        let ligne = format!("{} [{etiquette}] {}\n", maintenant.format("%H:%M:%S"), crate::texte_sur(texte, 2000));
        if std::fs::create_dir_all(&self.dossier).is_err() { return; }
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(self.dossier.join(nom)) {
            let _ = f.write_all(ligne.as_bytes());
        }
    }

    /// Efface les journaux de plus de `jours` jours (d'après la date dans leur nom). Renvoie le nombre effacé.
    pub fn nettoyer(&self, jours: i64, aujourdhui: chrono::NaiveDate) -> usize {
        let Ok(l) = std::fs::read_dir(&self.dossier) else { return 0 };
        l.flatten().filter(|e| {
            date_du_nom(&e.file_name().to_string_lossy()).is_some_and(|d| (aujourdhui - d).num_days() > jours)
        }).filter(|e| std::fs::remove_file(e.path()).is_ok()).count()
    }

    /// Ménage d'aujourd'hui (date locale du PC).
    pub fn menage(&self, jours: i64) -> usize { self.nettoyer(jours, chrono::Local::now().date_naive()) }

    /// Les `n` dernières lignes (tous fichiers confondus, du plus ancien au plus récent), pour le rapport.
    pub fn dernieres_lignes(&self, n: usize) -> Vec<String> {
        let mut fichiers: Vec<(chrono::NaiveDate, PathBuf)> = std::fs::read_dir(&self.dossier).map(|l| l.flatten()
            .filter_map(|e| date_du_nom(&e.file_name().to_string_lossy()).map(|d| (d, e.path()))).collect()).unwrap_or_default();
        fichiers.sort();
        let mut lignes: Vec<String> = Vec::new();
        for (_, f) in fichiers.iter().rev() {
            let texte = std::fs::read_to_string(f).unwrap_or_default();
            let mut l: Vec<String> = texte.lines().map(String::from).collect();
            l.append(&mut lignes);
            lignes = l;
            if lignes.len() >= n { break; }
        }
        let debut = lignes.len().saturating_sub(n);
        lignes.split_off(debut)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::essais::dossier;

    #[test]
    fn niveaux() {
        assert!(retenu("erreur", "erreurs") && !retenu("info", "erreurs"));
        assert!(retenu("info", "normal") && !retenu("detail", "normal"));
        assert!(retenu("detail", "detaille") && retenu("bizarre", "detaille"));
    }

    #[test]
    fn ecriture_nettoyage_et_dernieres_lignes() {
        let d = dossier("journal");
        let j = Journal::new(&d);
        j.ecrire("info", "Démarrage\navec retour à la ligne");
        j.ecrire("erreur", "Oups");
        let l = j.dernieres_lignes(10);
        assert_eq!(l.len(), 2);
        assert!(l[0].contains("[info] Démarrage avec retour"), "{l:?}");
        assert!(l[1].contains("[ERREUR] Oups"));
        std::fs::write(j.dossier().join("journal-2020-01-01.txt"), "vieux\n").unwrap();
        std::fs::write(j.dossier().join("autre.txt"), "garde\n").unwrap();
        assert_eq!(j.dernieres_lignes(3).len(), 3, "les anciens fichiers comptent aussi");
        assert_eq!(j.nettoyer(7, chrono::Local::now().date_naive()), 1);
        assert!(j.dossier().join("autre.txt").exists(), "seulement les journaux datés");
    }
}
