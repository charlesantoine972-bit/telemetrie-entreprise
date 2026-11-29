//! Analyse des mods (`mods.*`) : tch-mods prépare la demande, le programme GPL `tch-mods/analyse.js`
//! tourne dans son propre processus Node. Lecture seule.
use crate::commandes::carte::EtatCarte;
use crate::noyau::{bloquant, ok_data, texte, verrou};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_opener::OpenerExt;
use tch_mods::Cible;

static EN_COURS: AtomicBool = AtomicBool::new(false);

/// `mods.analyser(game)` → `{ok, data: rapport}` ; progression par l'événement `mods-progression`.
#[tauri::command]
pub async fn mods_analyser(app: AppHandle, game: Value) -> Value {
    if EN_COURS.swap(true, Ordering::SeqCst) { return json!({ "ok": false, "error": "Une analyse est déjà en cours." }); }
    let g = if texte(&game) == "ats" { "ats" } else { "ets2" };
    let a = app.clone();
    let r = bloquant(&app, move |n| {
        let c = a.state::<EtatCarte>();
        let chemins = verrou(&n.reglages).dossiers_de_jeu();
        let dir = tch_jeu::trouver_jeux(&chemins).into_iter().find(|j| j.id == g).map(|j| PathBuf::from(j.dir));
        let envoyer = |m: Value| { let _ = a.emit_to("principale", "mods-progression", m); };
        tch_mods::analyser(g, &n.atelier, &n.documents, dir.as_deref(), &c.annexes.tch_mods, &c.annexes.node, &envoyer)
    }).await.and_then(|r| r);
    EN_COURS.store(false, Ordering::SeqCst);
    ok_data(r)
}

/// `mods.ouvrir(q)` : page Workshop (identifiant numérique seulement), fichier du mod ou dossier des mods.
#[tauri::command]
pub fn mods_ouvrir(app: AppHandle, n: tauri::State<crate::noyau::Noyau>, quoi: Value) -> Result<Value, String> {
    let o = app.opener();
    let r = match tch_mods::ouvrir_cible(&quoi, &n.documents) {
        Cible::Url(u) => o.open_url(u, None::<&str>),
        Cible::Montrer(f) => o.reveal_item_in_dir(f),
        Cible::Dossier(d) => o.open_path(d.to_string_lossy(), None::<&str>),
    };
    r.map(|_| json!("")).map_err(|e| format!("Ouverture impossible : {e}"))
}
