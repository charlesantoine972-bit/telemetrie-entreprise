//! Steam (news, profil, clé chiffrée) et Discord Rich Presence.
use crate::noyau::{bloquant, texte, Noyau};
use serde_json::{json, Value};
use tauri::{AppHandle, State};

type Rep = Result<Value, String>;

/// `steamNews(game)` : jamais de rejet.
#[tauri::command]
pub async fn steam_actus(app: AppHandle, game: Value) -> Rep {
    let jeu = texte(&game);
    let r = bloquant(&app, move |_| tch_steam::steam_news(&jeu)).await?;
    Ok(match r { Ok(items) => json!({ "ok": true, "items": items }), Err(e) => json!({ "ok": false, "error": e }) })
}

/// `integrationStatus()`
#[tauri::command]
pub fn integration_etat(n: State<Noyau>) -> Value {
    tch_steam::statut_integration(&n.dossier, n.reglages()["discordClientId"].as_str().unwrap_or(""))
}

/// `setSteamApiKey(key)` : rejet si format faux ou chiffrement indisponible.
#[tauri::command]
pub async fn steam_cle_ecrire(app: AppHandle, key: Value) -> Rep {
    let cle = texte(&key);
    bloquant(&app, move |n| tch_steam::ecrire_cle(&n.dossier, &cle)).await?
}

/// `clearSteamApiKey()`
#[tauri::command]
pub fn steam_cle_effacer(n: State<Noyau>) -> Rep { tch_steam::effacer_cle(&n.dossier) }

/// `steamProfile()` : rejet si pas de clé, SteamID invalide, profil privé, délai dépassé.
#[tauri::command]
pub async fn steam_profil(app: AppHandle) -> Rep {
    bloquant(&app, |n| {
        let id = n.reglages()["steamId"].as_str().unwrap_or("").to_string();
        tch_steam::profil_steam(&n.dossier, &id)
    }).await?
}

/// `testDiscordPresence(clientId)` : jamais de rejet.
#[tauri::command]
pub async fn discord_tester(app: AppHandle, id: Value) -> Rep {
    let id = texte(&id);
    bloquant(&app, move |n| n.discord.test(&id)).await
}
