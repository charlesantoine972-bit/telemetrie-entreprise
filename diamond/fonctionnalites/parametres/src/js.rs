//! Petits outils pour reproduire, sur `serde_json::Value`, les règles de JavaScript dont dépend
//! la version classique (valeur « vraie », longueur d'un texte, copie superficielle d'un objet).
use serde_json::{Map, Value};

/// Valeur « vraie » au sens de JavaScript (`!!v`) : faux pour absent, null, false, 0, NaN et "".
pub fn vrai(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_none_or(|f| f != 0.0 && !f.is_nan()),
        Some(Value::String(s)) => !s.is_empty(),
        Some(_) => true,
    }
}

/// Copie de l'objet, ou objet vide si ce n'est pas un objet (`{ ...(v || {}) }`).
pub fn objet(v: Option<&Value>) -> Map<String, Value> {
    v.and_then(Value::as_object).cloned().unwrap_or_default()
}

/// `{ ...a, ...b }` : les clés de `b` remplacent celles de `a`.
pub fn etaler(a: Map<String, Value>, b: Map<String, Value>) -> Map<String, Value> {
    let mut m = a;
    m.extend(b);
    m
}

/// Longueur d'un texte comptée comme `String.length` (unités UTF-16).
pub fn longueur(s: &str) -> usize {
    s.encode_utf16().count()
}

/// Nombre entier au sens de `Number.isInteger` (100.0 compte comme 100), ramené en i64.
pub fn entier(v: &Value) -> Option<i64> {
    let f = v.as_f64()?;
    (f.is_finite() && f.fract() == 0.0 && f.abs() < 9.0e15).then_some(f as i64)
}

/// `String(v)` de JavaScript, pour les valeurs simples (sert aux listes de valeurs permises).
pub fn texte(v: Option<&Value>) -> String {
    match v {
        None => "undefined".into(),
        Some(Value::Null) => "null".into(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Bool(b)) => b.to_string(),
        Some(Value::Number(n)) => match entier(&Value::Number(n.clone())) {
            Some(i) => i.to_string(),
            None => n.to_string(),
        },
        Some(Value::Array(a)) => a.iter().map(|x| if x.is_null() { String::new() } else { texte(Some(x)) }).collect::<Vec<_>>().join(","),
        Some(Value::Object(_)) => "[object Object]".into(),
    }
}

/// `trim()` de JavaScript (espaces Unicode et marque d'ordre des octets).
pub fn rogner(s: &str) -> &str {
    s.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn valeurs_vraies_comme_javascript() {
        assert!(!vrai(None));
        for v in [json!(null), json!(false), json!(0), json!(0.0), json!("")] { assert!(!vrai(Some(&v)), "{v}"); }
        for v in [json!(true), json!(1), json!("x"), json!([]), json!({})] { assert!(vrai(Some(&v)), "{v}"); }
    }

    #[test]
    fn entiers_textes_et_longueurs() {
        assert_eq!(entier(&json!(100.0)), Some(100));
        assert_eq!(entier(&json!(2.5)), None);
        assert_eq!(entier(&json!("5")), None);
        assert_eq!(texte(Some(&json!(115))), "115");
        assert_eq!(texte(Some(&json!(true))), "true");
        assert_eq!(texte(None), "undefined");
        assert_eq!(longueur("é😀"), 3);
        assert_eq!(rogner(" \u{feff}James\n"), "James");
    }
}
