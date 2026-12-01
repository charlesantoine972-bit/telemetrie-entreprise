//! Mise à jour automatique (`updateStatus`, `checkUpdate`, `downloadUpdate`, `installUpdate`) :
//! tout est dans tch-mises-a-jour ; ici, le branchement et la fermeture de l'appli pour installer.
use crate::noyau::{bloquant, Noyau};
use serde_json::Value;
use std::time::Duration;
use tauri::{AppHandle, Manager, State};
use tch_mises_a_jour::MisesAJour;

/// Créé au démarrage : actif seulement dans une version installée sous Windows (sinon « mode test »).
pub fn creer(app: &AppHandle) -> MisesAJour {
    let dossier = app.path().app_data_dir().map(|d| d.join("Mises à jour")).unwrap_or_default();
    let actif = cfg!(windows) && !cfg!(debug_assertions);
    let m = MisesAJour::new(dossier, &app.package_info().version.to_string(), actif);
    m.nettoyer();
    m
}

/// Recherche 10 s après le démarrage, puis toutes les 30 min (comme la version classique), si
/// « Rechercher automatiquement » est actif ; téléchargement tout de suite si « Télécharger automatiquement ».
pub fn surveiller(app: &AppHandle) {
    let a = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(10));
        loop {
            if crate::locaux::oui(&a, "majRecherche") {
                let m = a.state::<MisesAJour>();
                let e = m.verifier();
                if e["state"] == "available" {
                    crate::locaux::journaliser(&a, "info", &format!("Mise à jour disponible : {}", e["version"].as_str().unwrap_or("?")));
                    if crate::locaux::oui(&a, "majTelechargement") && m.telecharger() {
                        crate::locaux::journaliser(&a, "info", "Téléchargement automatique de la mise à jour lancé");
                    }
                }
            }
            std::thread::sleep(Duration::from_secs(30 * 60));
        }
    });
}

/// Installateur déjà lancé par « Installer et fermer » : rien à refaire à la fermeture.
static DEJA_LANCEE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// « Installer à la fermeture de l'appli » : une mise à jour déjà téléchargée et vérifiée s'installe en
/// silence quand le joueur ferme l'appli (sans relancer l'appli ensuite).
pub fn installer_a_la_fermeture(app: &AppHandle) {
    if DEJA_LANCEE.load(std::sync::atomic::Ordering::SeqCst) || !crate::locaux::oui(app, "majFermeture") { return; }
    let Some((programme, [silencieux, mise_a_jour, _relancer])) = app.state::<MisesAJour>().commande_installation() else { return };
    crate::locaux::journaliser(app, "info", "Installation de la mise à jour à la fermeture");
    if let Err(e) = std::process::Command::new(&programme).args([silencieux, mise_a_jour]).spawn() {
        eprintln!("Installation de la mise à jour impossible : {e}");
    }
}

#[tauri::command]
pub fn version_etat(m: State<MisesAJour>) -> Value { m.etat() }

#[tauri::command]
pub async fn version_verifier(app: AppHandle) -> Result<Value, String> {
    let a = app.clone();
    bloquant(&app, move |_| a.state::<MisesAJour>().verifier()).await
}

#[tauri::command]
pub fn version_telecharger(m: State<MisesAJour>) -> bool { m.telecharger() }

/// Arrête la télémétrie, lance l'installateur (silencieux, il relance Diamond à la fin) puis ferme l'appli.
#[tauri::command]
pub fn version_installer(app: AppHandle, m: State<MisesAJour>, n: State<Noyau>) -> bool {
    let Some((programme, arguments)) = m.commande_installation() else { return false };
    n.telemetrie.arreter();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(1200));
        match std::process::Command::new(&programme).args(arguments).spawn() {
            Ok(_) => { DEJA_LANCEE.store(true, std::sync::atomic::Ordering::SeqCst); app.exit(0) }
            Err(e) => eprintln!("Installation de la mise à jour impossible : {e}"),
        }
    });
    true
}
