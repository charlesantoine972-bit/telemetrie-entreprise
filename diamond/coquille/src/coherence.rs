//! Vérifie que les quatre listes de commandes restent d'accord : generate_handler! (main.rs),
//! build.rs, capabilities/principale.json et le pont (pont.js). Le HUD n'a aucune commande.
use std::collections::BTreeSet;

fn entre<'a>(texte: &'a str, debut: &str, fin: &str) -> &'a str {
    let i = texte.find(debut).expect(debut) + debut.len();
    &texte[i..i + texte[i..].find(fin).expect(fin)]
}

fn noms(bloc: &str, separateur: char) -> BTreeSet<String> {
    bloc.split(separateur).map(|c| c.trim().trim_matches('"').rsplit("::").next().unwrap_or("").to_string())
        .filter(|c| !c.is_empty()).collect()
}

#[test]
fn listes_de_commandes_identiques() {
    let main = noms(entre(include_str!("main.rs"), "generate_handler![", "]"), ',');
    let build = noms(entre(include_str!("../build.rs"), "COMMANDES: &[&str] = &[", "];"), ',');
    let caps: serde_json::Value = serde_json::from_str(include_str!("../capabilities/principale.json")).unwrap();
    let permis: BTreeSet<String> = caps["permissions"].as_array().unwrap().iter().filter_map(|p| p.as_str())
        .filter_map(|p| p.strip_prefix("allow-")).map(|p| p.replace('-', "_")).collect();
    let pont: BTreeSet<String> = include_str!("pont.js").split("['").skip(1)
        .map(|m| m[..m.find('\'').unwrap()].to_string()).filter(|c| c.contains('_')).collect();
    assert_eq!(main, build, "build.rs");
    assert_eq!(main, permis, "capabilities/principale.json");
    assert_eq!(main, pont, "pont.js");
    let hud: serde_json::Value = serde_json::from_str(include_str!("../capabilities/hud.json")).unwrap();
    assert!(hud["permissions"].as_array().unwrap().iter().all(|p| p.as_str().unwrap().starts_with("core:event:")));
}
