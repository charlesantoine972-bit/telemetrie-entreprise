//! Le jeu est-il ouvert ? Liste des programmes en cours par la bibliothèque `sysinfo`
//! (la version classique lançait la commande Windows `tasklist`, deux fois, en bloquant l'appli : G6).
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};

/// Noms des programmes en cours, en minuscules (aucune commande lancée, aucun texte interprété).
pub fn programmes_en_cours() -> Vec<String> {
    let mut s = System::new();
    s.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
    s.processes().values().map(|p| p.name().to_string_lossy().to_lowercase()).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn liste_des_programmes() {
        // Le programme de test lui-même est dans la liste.
        assert!(!super::programmes_en_cours().is_empty());
    }
}
