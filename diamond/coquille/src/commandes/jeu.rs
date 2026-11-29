//! Plugin du jeu, lancement par Steam, liens connus, inventaire du jeu installé.
//! Les adresses et dossiers ouverts viennent toujours d'une table fixe (tch-jeu), jamais de l'interface.
use crate::noyau::{bloquant, texte, verrou, Noyau};
use serde_json::{json, Value};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

type Rep = Result<Value, String>;

/// `pluginStatus()`
#[tauri::command]
pub fn plugin_etat(n: State<Noyau>) -> Value { verrou(&n.plugin).clone() }

/// `installPlugin()`
#[tauri::command]
pub async fn plugin_installer(app: AppHandle) -> Rep { bloquant(&app, |n| n.installer_plugin()).await }

/// `chooseGameFolder()` : fenêtre de choix de dossier ; un dossier de jeu est ajouté puis le plugin installé.
#[tauri::command]
pub async fn plugin_choisir(app: AppHandle) -> Rep {
    let a = app.clone();
    bloquant(&app, move |n| {
        let statut = || verrou(&n.plugin).clone();
        let choix = a.dialog().file()
            .set_title("Choisis le dossier du jeu (Euro Truck Simulator 2 ou American Truck Simulator)")
            .blocking_pick_folder();
        let Some(dir) = choix.and_then(|c| c.into_path().ok()) else { return Ok(json!({ "ok": false, "status": statut() })) };
        if !tch_jeu::dossier_de_jeu_valide(&dir) {
            return Ok(json!({ "ok": false, "error": "Ce dossier ne contient pas le jeu.", "status": statut() }));
        }
        let e = verrou(&n.reglages).ajouter_dossier_jeu(&dir.to_string_lossy())?;
        n.apres(&e);
        Ok(json!({ "ok": true, "status": n.installer_plugin() }))
    }).await?
}

/// `launchGame(game)` : plugin vérifié / installé, puis `steam://rungameid/…`.
#[tauri::command]
pub async fn jeu_lancer(app: AppHandle, game: Value) -> Rep {
    let Some(adresse) = tch_jeu::adresse_lancement(&texte(&game)) else { return Ok(json!({ "ok": false, "error": "Jeu inconnu." })) };
    let status = bloquant(&app, |n| n.installer_plugin()).await?;
    Ok(match app.opener().open_url(adresse, None::<&str>) {
        Ok(()) => json!({ "ok": true, "status": status }),
        Err(_) => json!({ "ok": false, "error": "Steam ne s'est pas ouvert. Vérifie que Steam est installé.", "status": status }),
    })
}

/// `openLink(key)` : lien de la table fixe, ou dossier des mods du jeu actif (G16 corrigé).
#[tauri::command]
pub fn lien_ouvrir(app: AppHandle, n: State<Noyau>, key: Value) -> Result<bool, String> {
    let cle = texte(&key);
    if let Some(url) = tch_jeu::lien(&cle) {
        app.opener().open_url(url, None::<&str>).map_err(|e| format!("Le navigateur ne s'est pas ouvert : {e}"))?;
        return Ok(true);
    }
    if cle == "mods" {
        let jeu = n.reglages()["activeGame"].as_str().unwrap_or("ets2").to_string();
        let Some(dir) = tch_jeu::dossier_mods(&n.documents, &jeu) else { return Ok(false) };
        app.opener().open_path(dir.to_string_lossy(), None::<&str>).map_err(|e| e.to_string())?;
        return Ok(true);
    }
    Ok(false)
}

/// `gameContent()` : un seul inventaire à la fois.
#[tauri::command]
pub async fn jeu_contenu(app: AppHandle) -> Rep {
    let noyau = app.state::<Noyau>();
    let _un_seul = noyau.contenu.lock().await;
    bloquant(&app, |n| tch_jeu::contenu(&n.documents, &verrou(&n.reglages).dossiers_de_jeu())).await?
}
