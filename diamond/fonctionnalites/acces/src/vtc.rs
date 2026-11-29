//! VTC du joueur, lue sur TruckersMP à partir de son SteamID64 (préparation). Port de `src/acces/vtc.js`.
//!
//! TruckersMP : API publique, sans clé. https://api.truckersmp.com/v2/player/{steamID64}
//!   → response.vtc = { id, name, tag, inVTC, memberID }, puis /v2/vtc/{id}/member/{memberID} → rôle dans la VTC.
//! Trucky (jeton fourni par la VTC) et HaulMP (pas d'API publique connue) : plus tard.
//! Non testé avec la vraie API : lecture volontairement tolérante (champs absents → null).
//! Adresses construites uniquement avec des nombres vérifiés (SteamID 17 chiffres, numéros entiers positifs).
use crate::http::{self, Obtenir};
use crate::{js_nombre, js_texte, js_vrai};
use serde_json::{json, Value};

const API: &str = "https://api.truckersmp.com/v2";

/// Entier positif utilisable dans une adresse (sinon `None`).
fn entier(v: &Value) -> Option<u64> {
    let x = js_nombre(v);
    (x.is_finite() && x >= 1.0 && x.fract() == 0.0 && x < 9_007_199_254_740_992.0).then_some(x as u64)
}

fn reponse(v: &Value) -> Option<&Value> {
    (v.is_object() && !js_vrai(&v["error"]) && js_vrai(&v["response"])).then(|| &v["response"])
}

/// `parsePlayerVtc` : la VTC du joueur, ou `None` s'il n'en a pas.
pub fn analyser_vtc_joueur(v: &Value) -> Option<Value> {
    let r = reponse(v)?;
    let vtc = &r["vtc"];
    if !js_vrai(vtc) || !js_vrai(&vtc["inVTC"]) || !js_vrai(&vtc["id"]) {
        return None;
    }
    Some(json!({
        "platform": "truckersmp",
        "vtcId": nombre_json(js_nombre(&vtc["id"])),
        "name": js_texte(&vtc["name"]),
        "tag": js_texte(&vtc["tag"]),
        "memberId": if js_vrai(&vtc["memberID"]) { nombre_json(js_nombre(&vtc["memberID"])) } else { Value::Null },
        "player": js_texte(&r["name"]),
    }))
}

fn nombre_json(x: f64) -> Value {
    if x.fract() == 0.0 && x.is_finite() { json!(x as i64) } else { json!(x) }
}

/// `parseMemberRole` : nom du rôle dans la VTC (`role` texte ou `{name}`).
pub fn analyser_role(v: &Value) -> Option<String> {
    let r = reponse(v)?;
    let role = if r["role"].is_object() { &r["role"]["name"] } else { &r["role"] };
    js_vrai(role).then(|| js_texte(role))
}

/// GET JSON : 404 → `None` ; autre statut d'échec → erreur.
fn lire(obtenir: Obtenir, url: &str) -> Result<Option<Value>, String> {
    let r = obtenir(url).map_err(|e| e.message("TruckersMP"))?;
    if r.statut == 404 {
        return Ok(None);
    }
    if !(200..300).contains(&r.statut) {
        return Err(format!("TruckersMP a répondu {}", r.statut));
    }
    serde_json::from_str(&r.corps).map(Some).map_err(|_| "Réponse JSON TruckersMP invalide.".to_string())
}

/// `acces.vtc()` avec la fonction de requête fournie. `{found, vtc?, reason?}`.
pub fn vtc_avec(steam_id: &str, obtenir: Obtenir) -> Result<Value, String> {
    if !(steam_id.len() == 17 && steam_id.bytes().all(|b| b.is_ascii_digit())) {
        return Err("Renseigne ton SteamID64 dans Steam & Discord.".into());
    }
    let joueur = match lire(obtenir, &format!("{API}/player/{steam_id}"))? {
        Some(p) if !js_vrai(&p["error"]) => p,
        _ => return Ok(json!({ "found": false, "reason": "Aucun compte TruckersMP lié à ce SteamID." })),
    };
    let Some(mut vtc) = analyser_vtc_joueur(&joueur) else {
        return Ok(json!({ "found": true, "vtc": null, "reason": "Ce joueur n’est dans aucune VTC sur TruckersMP." }));
    };
    let mut role = Value::Null;
    if let (Some(id), Some(membre)) = (entier(&vtc["vtcId"]), entier(&vtc["memberId"])) {
        // Comme le JS : un échec ici n'empêche pas d'afficher la VTC.
        if let Ok(Some(m)) = lire(obtenir, &format!("{API}/vtc/{id}/member/{membre}")) {
            role = analyser_role(&m).map(Value::String).unwrap_or(Value::Null);
        }
    }
    vtc["role"] = role;
    Ok(json!({ "found": true, "vtc": vtc }))
}

/// `acces.vtc()` : `steam_id` vient des réglages (fourni par l'appelant). HTTPS, 10 s maximum par requête.
pub fn vtc(steam_id: &str) -> Result<Value, String> {
    vtc_avec(steam_id, &http::obtenir)
}

/// `mapVtcRole` : le fondateur d'une VTC associe ses rôles (« Driver »…) à des rangs de l'appli.
pub fn associer_role_vtc(role: &str, correspondances: &Value) -> Option<Value> {
    let cle = role.trim().to_lowercase();
    if cle.is_empty() {
        return None;
    }
    correspondances.as_object()?.iter().find(|(k, _)| k.trim().to_lowercase() == cle).map(|(_, v)| v.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::{ErreurHttp, Reponse};
    use std::cell::RefCell;

    const ID: &str = "76561198000000000";

    fn joueur() -> Value {
        json!({"error": false, "response": {"id": 1, "name": "Charles", "vtc": {"id": 1234, "name": "Les Routiers", "tag": "LR", "inVTC": true, "memberID": 5678}}})
    }

    #[test]
    fn analyse_tolerante() {
        assert_eq!(analyser_vtc_joueur(&joueur()).unwrap(),
            json!({"platform": "truckersmp", "vtcId": 1234, "name": "Les Routiers", "tag": "LR", "memberId": 5678, "player": "Charles"}));
        assert_eq!(analyser_vtc_joueur(&json!({"error": false, "response": {"vtc": {"id": 0, "inVTC": false}}})), None);
        assert_eq!(analyser_vtc_joueur(&json!({"error": true, "descriptor": "Not found"})), None);
        assert_eq!(analyser_role(&json!({"response": {"role": {"name": "Driver"}}})), Some("Driver".into()));
        assert_eq!(analyser_role(&json!({"response": {"role": "Owner"}})), Some("Owner".into()));
        assert_eq!(analyser_role(&json!({"response": {}})), None);
    }

    #[test]
    fn lecture_complete() {
        let urls = RefCell::new(vec![]);
        let faux = |url: &str| {
            urls.borrow_mut().push(url.to_string());
            let c = if url.contains("/member/") { json!({"error": false, "response": {"role": {"name": "Event Manager"}}}) } else { joueur() };
            Ok(Reponse { statut: 200, corps: c.to_string() })
        };
        let v = vtc_avec(ID, &faux).unwrap();
        assert_eq!(v["found"], true);
        assert_eq!(v["vtc"]["role"], "Event Manager");
        assert_eq!(*urls.borrow(), vec![format!("{API}/player/{ID}"), format!("{API}/vtc/1234/member/5678")]);
    }

    #[test]
    fn cas_d_echec() {
        let jamais = |_: &str| -> Result<Reponse, ErreurHttp> { panic!("pas de requête") };
        assert_eq!(vtc_avec("", &jamais).unwrap_err(), "Renseigne ton SteamID64 dans Steam & Discord.");
        let absent = |_: &str| Ok(Reponse { statut: 404, corps: String::new() });
        assert_eq!(vtc_avec(ID, &absent).unwrap()["found"], false);
        let sans = |_: &str| Ok(Reponse { statut: 200, corps: r#"{"error":false,"response":{"name":"x","vtc":{"inVTC":false}}}"#.into() });
        assert_eq!(vtc_avec(ID, &sans).unwrap(), json!({"found": true, "vtc": null, "reason": "Ce joueur n’est dans aucune VTC sur TruckersMP."}));
        let panne = |_: &str| Ok(Reponse { statut: 500, corps: String::new() });
        assert_eq!(vtc_avec(ID, &panne).unwrap_err(), "TruckersMP a répondu 500");
        let role_hs = |url: &str| if url.contains("/member/") { Err(ErreurHttp::Delai) } else { Ok(Reponse { statut: 200, corps: joueur().to_string() }) };
        assert_eq!(vtc_avec(ID, &role_hs).unwrap()["vtc"]["role"], Value::Null);
    }

    #[test]
    fn correspondance_des_roles() {
        let m = json!({" Driver ": "testeur", "Owner": "admin"});
        assert_eq!(associer_role_vtc("driver", &m), Some(json!("testeur")));
        assert_eq!(associer_role_vtc("Inconnu", &m), None);
    }

    #[test]
    #[ignore = "réseau : interroge la vraie API TruckersMP"]
    fn vraie_api() {
        let r = vtc("76561198000000000");
        assert!(r.is_ok(), "{r:?}");
    }
}
