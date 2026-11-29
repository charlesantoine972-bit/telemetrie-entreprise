//! Banc d'essai du launcher : compare les trois versions de Truck & Coach Hub (officielle et bêta en Electron,
//! Diamond en Tauri / Rust) sur le démarrage, la mémoire, le processeur au repos et la taille sur le disque.
//! Sans Tauri : le launcher l'appelle et affiche le résultat.
#[cfg(windows)]
pub mod invisible;
pub mod mesure;
pub mod versions;

use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::Duration;

/// Médiane d'une liste de nombres (`None` si vide).
pub fn mediane(mut v: Vec<f64>) -> Option<f64> {
    if v.is_empty() { return None; }
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    Some(if n % 2 == 1 { v[n / 2] } else { (v[n / 2 - 1] + v[n / 2]) / 2.0 })
}

/// Résumé d'une version à partir de ses essais (médianes).
pub fn resumer(cle: &str, essais: &[Value], taille: Option<u64>) -> Value {
    let col = |k: &str| essais.iter().filter_map(|e| e[k].as_f64()).collect::<Vec<_>>();
    let erreurs: Vec<Value> = essais.iter().filter_map(|e| e["erreur"].as_str().map(|s| json!(s))).collect();
    json!({
        "cle": cle, "nom": versions::nom(cle), "moteur": versions::moteur(cle),
        "demarrage_ms": mediane(col("demarrage_ms")), "memoire_mo": mediane(col("memoire_mo")),
        "processeur_pct": mediane(col("processeur_pct")), "processus": mediane(col("processus")),
        "taille_mo": taille.map(|t| (t as f64 / 1048576.0).round()), "essais": essais.len() - erreurs.len(), "erreurs": erreurs,
    })
}

/// Comparaison Diamond / Electron : écart en % (négatif = Diamond fait mieux, c.-à-d. moins).
pub fn ecart(diamond: Option<f64>, electron: Option<f64>) -> Option<f64> {
    match (diamond, electron) { (Some(d), Some(e)) if e > 0.0 => Some(((d - e) / e * 1000.0).round() / 10.0), _ => None }
}

/// Lance le test complet : `essais` tours, chaque version à son tour (ordre alterné pour ne favoriser personne).
/// `versions` : [(cle, exe, taille)]. `progression` reçoit {cle, nom, essai, total, etape}.
pub fn tester(versions: &[(String, PathBuf, Option<u64>)], essais: usize, invisible: bool, progression: &dyn Fn(Value), arret: &dyn Fn() -> bool) -> Value {
    let mut par_version: Vec<Vec<Value>> = vec![Vec::new(); versions.len()];
    'tours: for tour in 0..essais {
        let ordre: Vec<usize> = if tour % 2 == 0 { (0..versions.len()).collect() } else { (0..versions.len()).rev().collect() };
        for i in ordre {
            if arret() { break 'tours; }
            let (cle, exe, _) = &versions[i];
            progression(json!({ "cle": cle, "nom": versions::nom(cle), "essai": tour + 1, "total": essais, "etape": "mesure" }));
            let r = mesure::mesurer(exe, invisible).unwrap_or_else(|e| json!({ "erreur": e }));
            par_version[i].push(r);
            // Laisse le PC se calmer entre deux lancements (disque, antivirus)
            std::thread::sleep(Duration::from_secs(3));
        }
    }
    let resultats: Vec<Value> = versions.iter().zip(&par_version).map(|((cle, _, t), e)| resumer(cle, e, *t)).collect();
    let trouver = |k: &str| resultats.iter().find(|r| r["cle"] == k);
    let electron = trouver("officielle").or_else(|| trouver("beta"));
    let comparaison = match (trouver("diamond"), electron) {
        (Some(d), Some(e)) => json!({
            "contre": e["nom"],
            "demarrage": ecart(d["demarrage_ms"].as_f64(), e["demarrage_ms"].as_f64()),
            "memoire": ecart(d["memoire_mo"].as_f64(), e["memoire_mo"].as_f64()),
            "processeur": ecart(d["processeur_pct"].as_f64(), e["processeur_pct"].as_f64()),
            "taille": ecart(d["taille_mo"].as_f64(), e["taille_mo"].as_f64()),
        }),
        _ => Value::Null,
    };
    json!({ "essais": essais, "invisible": invisible && cfg!(windows), "resultats": resultats, "comparaison": comparaison })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn medianes_et_ecarts() {
        assert_eq!(mediane(vec![3.0, 1.0, 2.0]), Some(2.0));
        assert_eq!(mediane(vec![4.0, 1.0, 2.0, 3.0]), Some(2.5));
        assert_eq!(mediane(vec![]), None);
        assert_eq!(ecart(Some(80.0), Some(100.0)), Some(-20.0));
        assert_eq!(ecart(Some(80.0), None), None);
    }

    #[test]
    fn resume_avec_erreur() {
        let e = vec![json!({ "demarrage_ms": 900, "memoire_mo": 300 }), json!({ "demarrage_ms": 1100, "memoire_mo": 320 }), json!({ "erreur": "x" })];
        let r = resumer("diamond", &e, Some(30 * 1048576));
        assert_eq!(r["demarrage_ms"], 1000.0);
        assert_eq!(r["essais"], 2);
        assert_eq!(r["taille_mo"], 30.0);
        assert_eq!(r["moteur"], "Tauri / Rust");
    }
}
