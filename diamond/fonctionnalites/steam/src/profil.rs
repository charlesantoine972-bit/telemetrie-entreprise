//! Profil Steam public (pseudo, avatar, heures sur ETS2 / ATS). Port de `src/steam.js`.
//! Les adresses sont construites ici avec une clé (32 hexadécimaux) et un SteamID64 (17 chiffres) déjà vérifiés :
//! rien à échapper, aucune adresse ne vient de l'interface.
use crate::http::{self, Obtenir};
use crate::{js_nombre, js_texte, JEUX};
use serde_json::{json, Value};

const MSG_CLE: &str = "La clé Steam Web API doit contenir 32 caractères hexadécimaux.";
const MSG_STEAMID: &str = "Saisis un SteamID64 valide (17 chiffres).";

/// `validApiKey` : 32 caractères hexadécimaux (majuscules ou minuscules).
pub fn cle_api_valide(cle: &str) -> bool {
    cle.len() == 32 && cle.bytes().all(|b| b.is_ascii_hexdigit())
}

/// `validSteamId` : SteamID64, exactement 17 chiffres.
pub fn steam_id_valide(id: &str) -> bool {
    id.len() == 17 && id.bytes().all(|b| b.is_ascii_digit())
}

pub(crate) fn message_cle_invalide() -> String {
    MSG_CLE.to_string()
}

fn lire_json(obtenir: Obtenir, url: &str) -> Result<Value, String> {
    let r = obtenir(url).map_err(|e| e.message("Steam"))?;
    if !(200..300).contains(&r.statut) {
        return Err(format!("Steam a répondu avec le statut HTTP {}.", r.statut));
    }
    serde_json::from_str(&r.corps).map_err(|_| "Réponse JSON Steam invalide.".to_string())
}

pub(crate) fn adresses(cle: &str, steam_id: &str) -> (String, String) {
    let base = "https://api.steampowered.com";
    let resume = format!("{base}/ISteamUser/GetPlayerSummaries/v2/?key={cle}&steamids={steam_id}");
    let jeux = format!(
        "{base}/IPlayerService/GetOwnedGames/v1/?key={cle}&steamid={steam_id}&include_appinfo=true&include_played_free_games=true&appids_filter%5B0%5D={}&appids_filter%5B1%5D={}",
        JEUX[0].1, JEUX[1].1
    );
    (resume, jeux)
}

/// Assemble la réponse de `steamProfile` à partir des deux réponses Steam.
pub fn analyser_profil(resume: &Value, possedes: &Value) -> Result<Value, String> {
    let joueur = resume.pointer("/response/players/0").filter(|p| p.is_object()).ok_or(
        "Steam n’a pas trouvé ce profil. Vérifie le SteamID64 et la visibilité du profil.",
    )?;
    let jeux = possedes
        .pointer("/response/games")
        .and_then(Value::as_array)
        .ok_or("La liste de jeux Steam est indisponible. Le profil doit être public.")?;
    let liste: Vec<Value> = JEUX
        .iter()
        .map(|(id, appid)| {
            let jeu = jeux.iter().find(|g| js_nombre(&g["appid"]) == *appid as f64);
            let heures = jeu.map(|g| {
                let minutes = js_nombre(&g["playtime_forever"]);
                let minutes = if minutes.is_finite() { minutes } else { 0.0 };
                json!((minutes / 60.0 + 0.5).floor() as i64)
            });
            json!({
                "id": id,
                "name": if *id == "ets2" { "Euro Truck Simulator 2" } else { "American Truck Simulator" },
                "owned": jeu.is_some(),
                "playtimeHours": heures.unwrap_or(Value::Null),
            })
        })
        .collect();
    Ok(json!({
        "name": js_texte(&joueur["personaname"]),
        "profileUrl": js_texte(&joueur["profileurl"]),
        "avatarUrl": js_texte(&joueur["avatarfull"]),
        "games": liste,
    }))
}

/// `getProfile(apiKey, steamId)` avec la fonction de requête fournie (pour les tests).
pub fn profil_avec(cle: &str, steam_id: &str, obtenir: Obtenir) -> Result<Value, String> {
    if !cle_api_valide(cle) {
        return Err(MSG_CLE.into());
    }
    if !steam_id_valide(steam_id) {
        return Err(MSG_STEAMID.into());
    }
    let (url_resume, url_jeux) = adresses(cle, steam_id);
    let resume = lire_json(obtenir, &url_resume)?;
    // Même ordre que le JS : profil introuvable signalé avant de demander la liste des jeux.
    if resume.pointer("/response/players/0").filter(|p| p.is_object()).is_none() {
        return analyser_profil(&resume, &Value::Null);
    }
    let possedes = lire_json(obtenir, &url_jeux)?;
    analyser_profil(&resume, &possedes)
}

/// `getProfile` avec le vrai client HTTPS (10 s maximum par requête).
pub fn profil(cle: &str, steam_id: &str) -> Result<Value, String> {
    profil_avec(cle, steam_id, &http::obtenir)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::{ErreurHttp, Reponse};
    use std::cell::RefCell;

    const CLE: &str = "0123456789abcdef0123456789ABCDEF";
    const ID: &str = "76561198000000000";

    #[test]
    fn validations() {
        assert!(cle_api_valide(CLE));
        assert!(!cle_api_valide("0123456789abcdef0123456789abcdeg"));
        assert!(!cle_api_valide("abc"));
        assert!(steam_id_valide(ID));
        assert!(!steam_id_valide("7656119800000000"));
        assert!(!steam_id_valide("7656119800000000a"));
        assert!(!steam_id_valide("７6561198000000000"));
    }

    #[test]
    fn profil_complet() {
        let urls = RefCell::new(vec![]);
        let faux = |url: &str| {
            urls.borrow_mut().push(url.to_string());
            let corps = if url.contains("GetPlayerSummaries") {
                json!({"response": {"players": [{"personaname": "Charles", "profileurl": "https://steamcommunity.com/id/c/", "avatarfull": "https://avatars.steamstatic.com/a.jpg"}]}})
            } else {
                json!({"response": {"game_count": 1, "games": [{"appid": 227300, "playtime_forever": 6030}]}})
            };
            Ok(Reponse { statut: 200, corps: corps.to_string() })
        };
        let p = profil_avec(CLE, ID, &faux).unwrap();
        assert_eq!(p["name"], "Charles");
        assert_eq!(p["games"][0], json!({"id": "ets2", "name": "Euro Truck Simulator 2", "owned": true, "playtimeHours": 101}));
        assert_eq!(p["games"][1], json!({"id": "ats", "name": "American Truck Simulator", "owned": false, "playtimeHours": null}));
        let urls = urls.borrow();
        assert!(urls.iter().all(|u| u.starts_with("https://api.steampowered.com/")));
        assert!(urls[1].ends_with("appids_filter%5B0%5D=227300&appids_filter%5B1%5D=270880"));
    }

    #[test]
    fn erreurs() {
        let jamais = |_: &str| -> Result<Reponse, ErreurHttp> { panic!("pas de requête") };
        assert_eq!(profil_avec("x", ID, &jamais).unwrap_err(), MSG_CLE);
        assert_eq!(profil_avec(CLE, "1", &jamais).unwrap_err(), MSG_STEAMID);
        let vide = |_: &str| Ok(Reponse { statut: 200, corps: r#"{"response":{"players":[]}}"#.into() });
        assert!(profil_avec(CLE, ID, &vide).unwrap_err().starts_with("Steam n’a pas trouvé ce profil"));
        let prive = |url: &str| {
            let c = if url.contains("GetPlayerSummaries") { r#"{"response":{"players":[{}]}}"# } else { r#"{"response":{}}"# };
            Ok(Reponse { statut: 200, corps: c.into() })
        };
        assert!(profil_avec(CLE, ID, &prive).unwrap_err().contains("Le profil doit être public"));
        let refus = |_: &str| Ok(Reponse { statut: 403, corps: String::new() });
        assert_eq!(profil_avec(CLE, ID, &refus).unwrap_err(), "Steam a répondu avec le statut HTTP 403.");
        let lent = |_: &str| Err(ErreurHttp::Delai);
        assert_eq!(profil_avec(CLE, ID, &lent).unwrap_err(), "Délai de réponse Steam dépassé.");
    }
}
