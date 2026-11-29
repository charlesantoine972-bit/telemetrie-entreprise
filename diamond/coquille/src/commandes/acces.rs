//! Compte, rangs et clés : aperçu local (AUCUNE protection réelle, S14). Réponses `{ok, value}`.
use crate::noyau::{bloquant, ok_value, Noyau};
use serde_json::Value;
use tauri::{AppHandle, State};

fn steam_id(n: &Noyau) -> String { n.reglages()["steamId"].as_str().unwrap_or("").to_string() }

/// `acces.info()` (sans enveloppe)
#[tauri::command]
pub fn acces_info() -> Value { tch_acces::info() }

#[tauri::command]
pub fn acces_session(n: State<Noyau>) -> Value { ok_value(n.acces.session(&steam_id(&n))) }

#[tauri::command]
pub fn acces_rangs(n: State<Noyau>) -> Value { ok_value(n.acces.ranks()) }

#[tauri::command]
pub fn acces_rang_ecrire(n: State<Noyau>, rank: Value) -> Value { ok_value(n.acces.save_rank(&rank)) }

#[tauri::command]
pub fn acces_rang_supprimer(n: State<Noyau>, id: Value) -> Value { ok_value(n.acces.delete_rank(&id)) }

#[tauri::command]
pub fn acces_cles(n: State<Noyau>) -> Value { ok_value(n.acces.keys()) }

#[tauri::command]
pub fn acces_cles_creer(n: State<Noyau>, count: Value, grant: Value) -> Value { ok_value(n.acces.create_keys(&count, &grant)) }

#[tauri::command]
pub fn acces_cle_revoquer(n: State<Noyau>, key: Value) -> Value { ok_value(n.acces.revoke_key(&key)) }

#[tauri::command]
pub fn acces_cle_utiliser(n: State<Noyau>, key: Value) -> Value { ok_value(n.acces.redeem(&key)) }

#[tauri::command]
pub fn acces_apercu(n: State<Noyau>, id: Value) -> Value { ok_value(n.acces.preview_as(&id, &steam_id(&n))) }

#[tauri::command]
pub fn acces_effacer(n: State<Noyau>) -> Value { ok_value(n.acces.reset()) }

/// `acces.vtc()` : API publique TruckersMP (HTTPS), à partir du SteamID des réglages.
#[tauri::command]
pub async fn acces_vtc(app: AppHandle) -> Result<Value, String> {
    bloquant(&app, |n| ok_value(tch_acces::vtc::vtc(&steam_id(n)))).await
}
