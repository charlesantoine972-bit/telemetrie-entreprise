//! Réglages, télémétrie, HUD, couleur de Windows, mises à jour : une commande par fonction du contrat.
use crate::noyau::{texte, verrou, Noyau};
use serde_json::{json, Value};
use std::time::{Duration, Instant};
use tauri::{AppHandle, State};

type Rep = Result<Value, String>;

/// `getSettings()`
#[tauri::command]
pub fn parametres_lire(n: State<Noyau>) -> Value { n.reglages() }

/// `setSettings(patch)` : rejet si une valeur est refusée ou si l'écriture échoue (rien n'est enregistré).
#[tauri::command]
pub fn parametres_ecrire(n: State<Noyau>, patch: Value) -> Rep {
    let e = verrou(&n.reglages).set_settings(&patch)?;
    n.apres(&e);
    Ok(e.reglages)
}

/// `setGame(game)`
#[tauri::command]
pub fn parametres_jeu(n: State<Noyau>, game: Value) -> Rep {
    let e = verrou(&n.reglages).set_game(&texte(&game))?;
    n.apres(&e);
    Ok(e.reglages)
}

/// `setGameKey(game, key, value)`
#[tauri::command]
pub fn parametres_cle_jeu(n: State<Noyau>, game: Value, key: Value, value: Value) -> Rep {
    let e = verrou(&n.reglages).set_game_key(&texte(&game), &texte(&key), &value)?;
    n.apres(&e);
    Ok(e.reglages)
}

/// `copyGameSettings(from, to)`
#[tauri::command]
pub fn parametres_copier_jeu(n: State<Noyau>, from: Value, to: Value) -> Rep {
    let e = verrou(&n.reglages).copy_game_settings(&texte(&from), &texte(&to))?;
    n.apres(&e);
    Ok(e.reglages)
}

/// `systemAccent()`
#[tauri::command]
pub fn accent_systeme() -> Value { json!(tch_parametres::systeme::accent()) }

/// `snapshot()`
#[tauri::command]
pub fn telemetrie_instantane(n: State<Noyau>) -> Value { n.telemetrie.snapshot(&n.reglages()) }

/// `journal()`
#[tauri::command]
pub fn telemetrie_journal(n: State<Noyau>) -> Value { n.telemetrie.journal() }

/// `telemetryCapabilities()`
#[tauri::command]
pub fn telemetrie_capacites(n: State<Noyau>) -> Value { n.telemetrie.capacites(&n.reglages()) }

/// `testHud()` : 10 s de démonstration (la boucle du HUD crée la fenêtre).
#[tauri::command]
pub fn hud_test(n: State<Noyau>) -> bool {
    *verrou(&n.test_hud) = Some(Instant::now() + Duration::from_secs(10));
    true
}

/// `updateStatus()` et `checkUpdate()` : Diamond n'a pas encore de canal de mise à jour signé (état « dev »).
#[tauri::command]
pub fn version_etat(app: AppHandle) -> Value {
    tch_mises_a_jour::etat(&app.package_info().version.to_string())
}

/// `downloadUpdate()` / `installUpdate()` : rien à télécharger ni à installer (false, comme le contrat).
#[tauri::command]
pub fn version_rien() -> bool { false }
