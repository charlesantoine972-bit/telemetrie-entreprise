//! Tests de l'aperçu local (rangés à part pour garder `fournisseur.rs` sous ~300 lignes).
use super::*;

fn dossier(nom: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("tch-acces-{nom}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    d
}

fn chef() -> Value {
    json!({"name": "Chef", "color": "#123456", "level": 50, "perms": ["vtc.convois"]})
}

fn ids(v: &Value) -> Vec<String> {
    v.as_array().unwrap().iter().map(|r| r["id"].as_str().unwrap().to_string()).collect()
}

#[test]
fn session_rangs_et_persistance() {
    let d = dossier("session");
    let a = ApercuLocal::new(&d);
    let s = a.session("76561198000000000").unwrap();
    assert_eq!((s["mode"].as_str(), s["rankId"].as_str(), s["steamId"].as_str()), (Some("apercu"), Some("fondateur"), Some("76561198000000000")));
    assert_eq!(s["perms"].as_array().unwrap().len(), 8);
    assert_eq!(a.save_rank(&chef()).unwrap()["id"], "chef");
    assert_eq!(ids(&a.ranks().unwrap()), ["fondateur", "admin", "chef", "testeur", "membre"]);
    assert!(d.join(FICHIER).exists() && !d.join("acces-apercu.json.tmp").exists());
    // Relu depuis le disque par une nouvelle instance.
    assert_eq!(ids(&ApercuLocal::new(&d).ranks().unwrap()).len(), 5);
    // Modification du même rang (même id) : remplacé, pas dupliqué.
    let mut m = chef();
    m["id"] = json!("chef");
    m["level"] = json!(40);
    a.save_rank(&m).unwrap();
    assert_eq!(ids(&a.ranks().unwrap()).len(), 5);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn cycle_des_cles() {
    let d = dossier("cles");
    let a = ApercuLocal::new(&d);
    a.save_rank(&chef()).unwrap();
    let faites = a.create_keys(&json!(2), &json!({"rank": "testeur", "maxUses": 1})).unwrap();
    let k1 = faites[0]["key"].as_str().unwrap().to_string();
    let k2 = faites[1]["key"].as_str().unwrap().to_string();
    assert!(bien_formee(&k1) && k1 != k2);
    assert_eq!(a.keys().unwrap()[0]["key"], k2.as_str()); // la plus récente d'abord
    assert_eq!(a.revoke_key(&json!(k2.to_lowercase())).unwrap(), json!(true));
    assert_eq!(a.revoke_key(&json!("TCH-0000-0000-0000-0")).unwrap_err(), "Clé inconnue.");

    a.preview_as(&json!("membre"), "").unwrap();
    assert_eq!(a.keys().unwrap_err(), "Ton rang ne le permet pas.");
    let r = a.redeem(&json!(k1.to_lowercase().replace('-', " "))).unwrap();
    assert_eq!(r["rank"]["id"], "testeur");
    assert_eq!(r["perms"], json!(["beta.acces", "outils.experimentaux"]));
    assert_eq!(a.redeem(&json!(k1)).unwrap_err(), "Cette clé a déjà été utilisée.");
    assert_eq!(a.redeem(&json!(k2)).unwrap_err(), "Cette clé a été désactivée.");
    assert_eq!(a.redeem(&json!("TCH-0000-0000-0000-1")).unwrap_err(), "Cette clé est mal écrite : vérifie chaque caractère.");
    assert!(a.redeem(&json!("TCH-0000-0000-0000-0")).unwrap_err().starts_with("Clé inconnue."));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn une_cle_ne_fait_jamais_descendre() {
    let d = dossier("descendre");
    let a = ApercuLocal::new(&d);
    let k = a.create_keys(&json!("1"), &json!({"rank": "testeur", "perms": ["vtc.gerer"]})).unwrap()[0]["key"].clone();
    let exp = a.create_keys(&json!(1), &json!({"perms": ["beta.acces"], "expiresAt": "2000-01-01"})).unwrap()[0]["key"].clone();
    a.preview_as(&json!("admin"), "").unwrap();
    let r = a.redeem(&k).unwrap();
    assert_eq!(r["rank"]["id"], "admin");
    assert_eq!(a.redeem(&exp).unwrap_err(), "Cette clé a expiré.");
    let s = a.session("").unwrap();
    assert_eq!(s["extraPerms"], json!(["vtc.gerer"]));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn refus_de_creation() {
    let d = dossier("refus");
    let a = ApercuLocal::new(&d);
    let don = json!({"rank": "testeur"});
    assert_eq!(a.create_keys(&json!(0), &don).unwrap_err(), "De 1 à 50 clés à la fois.");
    assert_eq!(a.create_keys(&json!(51), &don).unwrap_err(), "De 1 à 50 clés à la fois.");
    assert_eq!(a.create_keys(&json!(1), &json!({"rank": "fondateur"})).unwrap_err(), "Tu ne peux donner qu’un rang plus bas que le tien.");
    assert_eq!(a.create_keys(&json!(1), &json!({"rank": "inexistant"})).unwrap_err(), "Rang inconnu.");
    a.preview_as(&json!("admin"), "").unwrap();
    assert_eq!(a.create_keys(&json!(1), &json!({"perms": ["acces.rangs"]})).unwrap_err(), "Tu ne peux pas donner une permission que tu n’as pas.");
    assert_eq!(a.save_rank(&chef()).unwrap_err(), "Ton rang ne permet pas de gérer les rangs.");
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn suppression_et_remise_a_zero() {
    let d = dossier("suppr");
    let a = ApercuLocal::new(&d);
    a.save_rank(&chef()).unwrap();
    let k = a.create_keys(&json!(1), &json!({"rank": "chef"})).unwrap()[0]["key"].clone();
    assert_eq!(a.delete_rank(&json!("admin")).unwrap_err(), "Tu ne peux pas supprimer ce rang.");
    assert_eq!(a.delete_rank(&json!("chef")).unwrap(), json!(true));
    assert_eq!(a.keys().unwrap()[0]["revoked"], true);
    assert_eq!(a.redeem(&k).unwrap_err(), "Cette clé a été désactivée.");
    assert_eq!(a.preview_as(&json!("inconnu"), "").unwrap()["rankId"], "membre");
    assert_eq!(a.reset().unwrap(), json!(true));
    assert_eq!(a.session("").unwrap()["rankId"], "fondateur");
    assert_eq!(ids(&a.ranks().unwrap()).len(), 4);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn fichier_abime_et_echec_d_ecriture() {
    let d = dossier("abime");
    fs::create_dir_all(&d).unwrap();
    fs::write(d.join(FICHIER), r#"{"ranks": [null, 3, {"id": "x", "name": "X", "level": 10}], "keys": "non", "me": 5"#).unwrap();
    assert_eq!(ApercuLocal::new(&d).session("").unwrap()["rankId"], "fondateur"); // JSON coupé → aperçu neuf
    fs::write(d.join(FICHIER), r#"{"ranks": [null, 3, {"id": "x", "name": "X", "level": 10}], "keys": "non", "me": 5}"#).unwrap();
    assert_eq!(ids(&ApercuLocal::new(&d).ranks().unwrap()), ["fondateur", "admin", "testeur", "x", "membre"]);

    // Le dossier de données est un fichier : l'écriture échoue, la mémoire ne change pas.
    let bloque = d.join("bloque");
    fs::write(&bloque, "").unwrap();
    let a = ApercuLocal::new(&bloque);
    assert!(a.save_rank(&chef()).unwrap_err().starts_with("Impossible d’enregistrer"));
    assert_eq!(ids(&a.ranks().unwrap()).len(), 4);
    let _ = fs::remove_dir_all(&d);
}
