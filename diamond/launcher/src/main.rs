//! Truck & Coach Hub Launcher : un petit programme à part (portable, sans installation) qui trouve les trois
//! versions installées (officielle, bêta, Diamond), les lance, et les compare avec un test de vitesse.
//! Toute la logique est dans fonctionnalites/banc ; ici, seulement les commandes et la fenêtre.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_dialog::DialogExt;

static ARRET: AtomicBool = AtomicBool::new(false);
static EN_COURS: AtomicBool = AtomicBool::new(false);

fn dossier(app: &AppHandle) -> PathBuf {
    let d = app.path().app_data_dir().unwrap_or_else(|_| std::env::temp_dir().join("tch-launcher"));
    let _ = std::fs::create_dir_all(&d);
    d
}
fn lire(app: &AppHandle, nom: &str, defaut: Value) -> Value {
    std::fs::read_to_string(dossier(app).join(nom)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(defaut)
}
fn ecrire(app: &AppHandle, nom: &str, v: &Value) -> Result<(), String> {
    let f = dossier(app).join(nom);
    let tmp = f.with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(v).unwrap_or_default()).and_then(|_| std::fs::rename(&tmp, &f))
        .map_err(|e| format!("Enregistrement impossible : {e}"))
}
fn local(app: &AppHandle) -> PathBuf { app.path().local_data_dir().unwrap_or_default() }
fn cle_valide(cle: &str) -> Result<&'static str, String> {
    tch_banc::versions::CLES.into_iter().find(|c| *c == cle).ok_or_else(|| "Version inconnue.".to_string())
}
fn exe_de(app: &AppHandle, cle: &str) -> Option<PathBuf> {
    let v = tch_banc::versions::detecter(&local(app), &lire(app, "choisis.json", json!({})));
    v.as_array()?.iter().find(|x| x["cle"] == cle)?["exe"].as_str().map(PathBuf::from)
}

#[tauri::command]
fn versions(app: AppHandle) -> Value { tch_banc::versions::detecter(&local(&app), &lire(&app, "choisis.json", json!({}))) }

/// Ouvre une version normalement (comme son raccourci).
#[tauri::command]
fn lancer(app: AppHandle, cle: String) -> Result<bool, String> {
    let cle = cle_valide(&cle)?;
    let exe = exe_de(&app, cle).ok_or("Version introuvable : choisis son programme.")?;
    std::process::Command::new(&exe).current_dir(exe.parent().unwrap_or(&exe)).spawn().map(|_| true)
        .map_err(|e| format!("Lancement impossible : {e}"))
}

/// Choisir à la main le programme (.exe) d'une version installée ailleurs.
#[tauri::command]
async fn choisir(app: AppHandle, cle: String) -> Result<Value, String> {
    let cle = cle_valide(&cle)?;
    let choix = app.dialog().file().set_title(format!("Programme de la version {}", tch_banc::versions::nom(cle)))
        .add_filter("Programme", &["exe"]).blocking_pick_file();
    if let Some(p) = choix.and_then(|f| f.into_path().ok()) {
        let mut c = lire(&app, "choisis.json", json!({}));
        c[cle] = json!(p.to_string_lossy());
        ecrire(&app, "choisis.json", &c)?;
    }
    Ok(versions(app))
}

/// Test de vitesse : `essais` tours (1 à 5) sur les versions trouvées. Progression par l'événement « progression ».
#[tauri::command]
async fn tester(app: AppHandle, essais: u8, invisible: bool) -> Result<Value, String> {
    if EN_COURS.swap(true, Ordering::SeqCst) { return Err("Un test est déjà en cours.".into()); }
    ARRET.store(false, Ordering::SeqCst);
    let a = app.clone();
    let r = tauri::async_runtime::spawn_blocking(move || {
        let liste: Vec<(String, PathBuf, Option<u64>)> = versions(a.clone()).as_array().cloned().unwrap_or_default().iter()
            .filter_map(|v| Some((v["cle"].as_str()?.to_string(), PathBuf::from(v["exe"].as_str()?), v["taille"].as_u64())))
            .collect();
        if liste.is_empty() { return Err("Aucune version trouvée sur ce PC.".to_string()); }
        let progres = |m: Value| { let _ = a.emit_to("launcher", "progression", m); };
        let mut r = tch_banc::tester(&liste, essais.clamp(1, 5) as usize, invisible, &progres, &|| ARRET.load(Ordering::SeqCst));
        r["date"] = json!(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0));
        let mut h = lire(&a, "historique.json", json!([]));
        if let Some(l) = h.as_array_mut() { l.insert(0, r.clone()); l.truncate(20); }
        ecrire(&a, "historique.json", &h)?;
        Ok(r)
    }).await.map_err(|_| "Erreur interne du launcher.".to_string()).and_then(|r| r);
    EN_COURS.store(false, Ordering::SeqCst);
    r
}

#[tauri::command]
fn arreter() -> bool { ARRET.store(true, Ordering::SeqCst); true }

#[tauri::command]
fn historique(app: AppHandle) -> Value { lire(&app, "historique.json", json!([])) }

/// Mode ligne de commande (vérification par le workflow) : `--mesurer <exe> <sortie.json> [--visible]`.
fn ligne_de_commande() -> bool {
    let a: Vec<String> = std::env::args().collect();
    if a.get(1).map(String::as_str) != Some("--mesurer") || a.len() < 4 { return false; }
    let invisible = !a.iter().any(|x| x == "--visible");
    let r = tch_banc::mesure::mesurer(std::path::Path::new(&a[2]), invisible).unwrap_or_else(|e| json!({ "erreur": e }));
    let _ = std::fs::write(&a[3], serde_json::to_vec_pretty(&r).unwrap_or_default());
    true
}

fn main() {
    if ligne_de_commande() { return; }
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            WebviewWindowBuilder::new(app, "launcher", WebviewUrl::App("index.html".into()))
                .title("Truck & Coach Hub Launcher")
                .inner_size(980.0, 720.0)
                .min_inner_size(720.0, 560.0)
                .on_navigation(|u| u.scheme() == "tauri" || u.host_str() == Some("tauri.localhost"))
                .build()?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![versions, lancer, choisir, tester, arreter, historique])
        .run(tauri::generate_context!())
        .expect("Truck & Coach Hub Launcher n'a pas pu démarrer");
}
