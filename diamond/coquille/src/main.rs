//! Coquille Tauri de Truck & Coach Hub Diamond : elle ne fait que brancher les fonctionnalités
//! (dossier ../fonctionnalites) sur l'interface existante (app/index.html). Aucune logique ici.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde_json::Value;
use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindowBuilder};

const PONT: &str = include_str!("pont.js");

struct Noyau {
    telemetrie: tch_telemetrie::Telemetrie,
    reglages: Value,
}

#[tauri::command]
fn parametres_lire(noyau: State<Noyau>) -> Value {
    noyau.reglages.clone()
}

#[tauri::command]
fn telemetrie_instantane(noyau: State<Noyau>) -> Value {
    noyau.telemetrie.snapshot(&noyau.reglages)
}

#[tauri::command]
fn version_etat(app: AppHandle) -> Value {
    tch_mises_a_jour::etat(&app.package_info().version.to_string())
}

/// Seules les pages de l'appli elle-même peuvent s'afficher dans la fenêtre.
fn page_interne(url: &tauri::Url) -> bool {
    url.scheme() == "tauri" || url.host_str() == Some("tauri.localhost")
}

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            // Dossier de données propre à Diamond (identifiant fr.telemetrie.entreprise.diamond).
            let dossier = app.path().app_data_dir()?;
            let (reglages, _etat) = tch_parametres::lire(&dossier);
            app.manage(Noyau { telemetrie: tch_telemetrie::Telemetrie::demarrer(), reglages });
            let version = tch_mises_a_jour::version_affichee(&app.package_info().version.to_string());
            let adresse = format!("index.html?v={}", version.replace(' ', "%20"));
            WebviewWindowBuilder::new(app, "principale", WebviewUrl::App(adresse.into()))
                .title("Truck & Coach Hub Diamond")
                .inner_size(1280.0, 820.0)
                .min_inner_size(720.0, 560.0)
                .initialization_script(PONT)
                .on_navigation(page_interne)
                .build()?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![parametres_lire, telemetrie_instantane, version_etat])
        .run(tauri::generate_context!())
        .expect("Truck & Coach Hub Diamond n'a pas pu démarrer");
}
