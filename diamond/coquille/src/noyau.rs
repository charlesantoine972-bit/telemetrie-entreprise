//! État partagé de Diamond : une instance de chaque fonctionnalité, créée au démarrage.
//! Aucune logique ici : tout est dans les bibliothèques de ../fonctionnalites.
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use std::time::Instant;
use tauri::{AppHandle, Manager};
use tch_parametres::{Effet, Lecture, Reglages};

pub struct Noyau {
    pub dossier: PathBuf,
    pub documents: PathBuf,
    pub dll: PathBuf,
    pub reglages: Mutex<Reglages>,
    pub lecture: Lecture,
    pub telemetrie: tch_telemetrie::Telemetrie,
    pub atelier: tch_atelier::Atelier,
    pub acces: tch_acces::ApercuLocal,
    pub discord: tch_discord::DiscordPresence,
    /// Dernier résultat de l'installation du plugin (`pluginStatus()`).
    pub plugin: Mutex<Value>,
    /// Fin du test du HUD (10 s de démonstration).
    pub test_hud: Mutex<Option<Instant>>,
    /// Un seul inventaire du jeu à la fois.
    pub contenu: tauri::async_runtime::Mutex<()>,
}

/// Un verrou empoisonné (fil arrêté en plein travail) ne doit pas bloquer l'appli.
pub fn verrou<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// DLL du plugin du jeu : ressource de l'installateur, ou dossier `resources/` du dépôt en développement.
fn chemin_dll(app: &AppHandle) -> PathBuf {
    let installee = app.path().resource_dir().map(|d| d.join("plugin").join(tch_jeu::DLL_NAME));
    match installee {
        Ok(p) if p.is_file() => p,
        _ => PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../resources/plugin").join(tch_jeu::DLL_NAME),
    }
}

impl Noyau {
    pub fn creer(app: &AppHandle) -> tauri::Result<Self> {
        // Dossier de données propre à Diamond (identifiant fr.telemetrie.entreprise.diamond).
        let dossier = app.path().app_data_dir()?;
        let _ = std::fs::create_dir_all(&dossier);
        // Dossier « Documents » (sans dossier XDG sous Linux : ~/Documents).
        let documents = app.path().document_dir().or_else(|_| app.path().home_dir().map(|h| h.join("Documents")))?;
        let (reglages, lecture) = Reglages::charger(&dossier);
        // Premier lancement : l'historique de la version classique (bêta, sinon normale) est copié.
        tch_telemetrie::reprendre_historique(&dossier, &tch_telemetrie::dossiers_classiques(&dossier));
        let telemetrie = tch_telemetrie::Telemetrie::demarrer_avec(dossier.clone());
        telemetrie.definir_reglages(reglages.valeurs());
        let discord = tch_discord::DiscordPresence::new();
        discord.set_client_id(reglages.valeurs()["discordClientId"].as_str().unwrap_or(""));
        Ok(Noyau {
            atelier: tch_atelier::Atelier::new(documents.clone(), dossier.join("Sauvegardes de profils")),
            acces: tch_acces::ApercuLocal::new(&dossier),
            dll: chemin_dll(app),
            reglages: Mutex::new(reglages),
            plugin: Mutex::new(json!([])),
            test_hud: Mutex::new(None),
            contenu: tauri::async_runtime::Mutex::new(()),
            dossier, documents, lecture, telemetrie, discord,
        })
    }

    /// Copie des réglages actuels (forme de `getSettings()`).
    pub fn reglages(&self) -> Value {
        verrou(&self.reglages).valeurs().clone()
    }

    /// Après une modification enregistrée : la télémétrie et Discord suivent (le HUD se resynchronise seul).
    pub fn apres(&self, effet: &Effet) {
        self.telemetrie.definir_reglages(&effet.reglages);
        if effet.discord {
            self.discord.set_client_id(effet.reglages["discordClientId"].as_str().unwrap_or(""));
        }
    }

    pub fn installer_plugin(&self) -> Value {
        let chemins = verrou(&self.reglages).dossiers_de_jeu();
        let r = tch_jeu::installer(&self.dll, &chemins);
        *verrou(&self.plugin) = r.clone();
        r
    }

    pub fn test_hud_en_cours(&self) -> bool {
        verrou(&self.test_hud).is_some_and(|fin| Instant::now() < fin)
    }
}

/// Lance un travail lent hors du fil de l'interface (déchiffrement, réseau, disque).
pub async fn bloquant<T: Send + 'static>(app: &AppHandle, f: impl FnOnce(&Noyau) -> T + Send + 'static) -> Result<T, String> {
    let a = app.clone();
    tauri::async_runtime::spawn_blocking(move || f(&a.state::<Noyau>()))
        .await
        .map_err(|_| "Erreur interne de Diamond.".to_string())
}

/// Texte d'un argument venant de l'interface (autre chose qu'un texte → texte vide, refusé ensuite).
pub fn texte(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}

/// Enveloppes du contrat.
pub fn ok_data(r: Result<Value, String>) -> Value {
    match r { Ok(d) => json!({ "ok": true, "data": d }), Err(e) => json!({ "ok": false, "error": e }) }
}
pub fn ok_value(r: Result<Value, String>) -> Value {
    match r { Ok(v) => json!({ "ok": true, "value": v }), Err(e) => json!({ "ok": false, "error": e }) }
}
