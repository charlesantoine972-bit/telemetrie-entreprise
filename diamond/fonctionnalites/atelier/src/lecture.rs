//! Lecture en texte clair (déchiffrée) du profile.sii d'un profil et du game.sii d'une sauvegarde,
//! pour les programmes qui ont besoin du texte (analyse des mods, `tch-mods`). Lecture seule.
//! Mêmes vérifications que le reste de l'Atelier : id de profil strict, nom de sauvegarde simple.
use crate::dechiffrer::lire_sii;
use crate::{nom_sur, Atelier};

impl Atelier {
    /// Texte clair du `profile.sii` d'un profil (`'<jeu>/<profiles|steam_profiles>/<hex>'`).
    pub fn texte_profil(&self, id: &str) -> Result<String, String> {
        let p = self.resoudre(id)?;
        lire_sii(&p.dir.join("profile.sii"))
    }

    /// Texte clair du `game.sii` d'une sauvegarde (`slot` : nom donné par `slots(id)`).
    pub fn texte_sauvegarde(&self, id: &str, slot: &str) -> Result<String, String> {
        let p = self.resoudre(id)?;
        if !nom_sur(slot, |c| c.is_ascii_alphanumeric() || c == '_' || c == '-') { return Err("Sauvegarde inconnue.".into()); }
        let fichier = p.dir.join("save").join(slot).join("game.sii");
        if !fichier.is_file() { return Err("Sauvegarde introuvable.".into()); }
        lire_sii(&fichier)
    }
}

#[cfg(test)]
mod tests {
    use crate::essais::{atelier, faux_profil, SAVE};

    #[test]
    fn textes_du_profil_et_de_la_sauvegarde() {
        let (a, docs, _) = atelier(&[]);
        let id = faux_profil(&docs, "ats", "profiles", "Jean");
        assert!(a.texte_profil(&id).unwrap().contains("profile_name: \"Jean\""));
        assert_eq!(a.texte_sauvegarde(&id, "autosave").unwrap(), SAVE);
        assert_eq!(a.texte_sauvegarde(&id, "../autosave").unwrap_err(), "Sauvegarde inconnue.");
        assert_eq!(a.texte_sauvegarde(&id, "absente").unwrap_err(), "Sauvegarde introuvable.");
        assert_eq!(a.texte_profil("ats/profiles/..").unwrap_err(), "Profil inconnu.");
        assert_eq!(a.texte_profil("ats/profiles/4B4B").unwrap_err(), "Fichier introuvable ou illisible.");
    }
}
