//! Petits outils qui reproduisent les règles de JavaScript (vrai / faux, conversion en nombre et
//! en texte, `Math.round`, ordre des clés…) pour que le portage se comporte comme `src/telemetry.js`.
//! Convention : `Option<&Value>` vaut `None` quand la clé est absente (`undefined` en JavaScript).
use serde_json::{Map, Value};
use std::cmp::Ordering;

/// Valeur d'une clé d'un objet ; `None` si ce n'est pas un objet ou si la clé manque (`undefined`).
pub fn lire<'a>(v: Option<&'a Value>, cle: &str) -> Option<&'a Value> {
    v.and_then(Value::as_object).and_then(|o| o.get(cle))
}

/// « Vrai » au sens de JavaScript : null, false, 0, NaN, "" et l'absence sont faux ; tout objet est vrai.
pub fn vrai(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|f| f != 0.0 && !f.is_nan()),
        Some(Value::String(s)) => !s.is_empty(),
        Some(_) => true,
    }
}

/// `x || defaut`
pub fn ou(v: Option<&Value>, defaut: Value) -> Value {
    if vrai(v) { v.cloned().unwrap_or(Value::Null) } else { defaut }
}

/// Nombre JSON tel que `JSON.stringify` l'écrirait : 25 et non 25.0 ; NaN et l'infini deviennent null.
pub fn nombre(f: f64) -> Value {
    if !f.is_finite() { Value::Null }
    else if f.fract() == 0.0 && f.abs() < 9.0e15 { Value::from(f as i64) }
    else { Value::from(f) }
}

/// `typeof v === 'number' && Number.isFinite(v)` (le JSON n'a ni NaN ni infini).
pub fn fini(v: Option<&Value>) -> Option<f64> {
    v.and_then(Value::as_f64).filter(|f| f.is_finite())
}

/// `str()` de telemetry.js : texte non vide, sans espaces autour, sinon null.
pub fn texte(v: Option<&Value>) -> Option<String> {
    v.and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(String::from)
}

pub fn ou_null(v: Option<String>) -> Value { v.map_or(Value::Null, Value::String) }
pub fn ou_null_f(v: Option<f64>) -> Value { v.map_or(Value::Null, nombre) }

/// Conversion `Number(texte)` de JavaScript.
pub fn texte_en_nombre(s: &str) -> f64 {
    let t = s.trim();
    if t.is_empty() { return 0.0; }
    match t {
        "Infinity" | "+Infinity" => return f64::INFINITY,
        "-Infinity" => return f64::NEG_INFINITY,
        _ => {}
    }
    for (prefixe, base) in [("0x", 16), ("0X", 16), ("0o", 8), ("0O", 8), ("0b", 2), ("0B", 2)] {
        if let Some(reste) = t.strip_prefix(prefixe) {
            return u128::from_str_radix(reste, base).map_or(f64::NAN, |n| n as f64);
        }
    }
    // Rust accepterait « inf » ou « nan » : on n'autorise que les caractères d'un nombre décimal.
    if !t.bytes().all(|c| c.is_ascii_digit() || matches!(c, b'+' | b'-' | b'.' | b'e' | b'E')) { return f64::NAN; }
    t.parse::<f64>().unwrap_or(f64::NAN)
}

/// Conversion en nombre de JavaScript (`x - y`, `x > y`…) : absent → NaN, null → 0, texte → `Number()`.
pub fn en_nombre(v: Option<&Value>) -> f64 {
    match v {
        None => f64::NAN,
        Some(Value::Null) => 0.0,
        Some(Value::Bool(b)) => f64::from(u8::from(*b)),
        Some(Value::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(Value::String(s)) => texte_en_nombre(s),
        Some(v @ Value::Array(_)) => texte_en_nombre(&chaine(v)),
        Some(Value::Object(_)) => f64::NAN,
    }
}

/// `String(nombre)` de JavaScript (notation exponentielle au-delà de 1e21 ou en deçà de 1e-6).
pub fn nombre_en_texte(f: f64) -> String {
    if f.is_nan() { return "NaN".into(); }
    if f.is_infinite() { return if f > 0.0 { "Infinity".into() } else { "-Infinity".into() }; }
    if f == 0.0 { return "0".into(); }
    if f.abs() >= 1e21 || f.abs() < 1e-6 {
        let e = format!("{f:e}");
        return match e.split_once('e') {
            Some((m, x)) if !x.starts_with('-') => format!("{m}e+{x}"),
            _ => e,
        };
    }
    format!("{f}")
}

/// `String(v)` de JavaScript.
pub fn chaine(v: &Value) -> String {
    match v {
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => nombre_en_texte(n.as_f64().unwrap_or(f64::NAN)),
        Value::String(s) => s.clone(),
        Value::Array(a) => a.iter().map(|x| if x.is_null() { String::new() } else { chaine(x) }).collect::<Vec<_>>().join(","),
        Value::Object(_) => "[object Object]".into(),
    }
}

/// Valeur insérée dans un gabarit `${v}` : une clé absente s'écrit « undefined ».
pub fn gabarit(v: Option<&Value>) -> String { v.map_or_else(|| "undefined".into(), chaine) }

/// `${a || ''}` : texte de la valeur si elle est « vraie », sinon rien.
pub fn gabarit_ou_vide(v: Option<&Value>) -> String { if vrai(v) { gabarit(v) } else { String::new() } }

/// `Math.round` de JavaScript (0,5 arrondi vers le haut, même pour les négatifs).
pub fn arrondi(x: f64) -> f64 {
    let b = x.floor();
    if x - b >= 0.5 { b + 1.0 } else { b }
}

/// `Math.max(a, b)` : NaN l'emporte, comme en JavaScript.
pub fn max_js(a: f64, b: f64) -> f64 { if a.is_nan() || b.is_nan() { f64::NAN } else { a.max(b) } }

/// `Math.hypot(a, b)` calculé comme V8 (somme de Kahan, puis racine × maximum) : même résultat au bit près.
pub fn hypot_js(a: f64, b: f64) -> f64 {
    if a.is_infinite() || b.is_infinite() { return f64::INFINITY; }
    if a.is_nan() || b.is_nan() { return f64::NAN; }
    let (a, b) = (a.abs(), b.abs());
    let max = a.max(b);
    if max == 0.0 { return 0.0; }
    let (mut somme, mut compensation) = (0.0f64, 0.0f64);
    for v in [a, b] {
        let n = v / max;
        let terme = n * n - compensation;
        let provisoire = somme + terme;
        compensation = (provisoire - somme) - terme;
        somme = provisoire;
    }
    somme.sqrt() * max
}

/// Égalité stricte `===` (deux objets ou tableaux reçus séparément ne sont jamais égaux).
pub fn egal_strict(a: Option<&Value>, b: Option<&Value>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(Value::Number(x)), Some(Value::Number(y))) => x.as_f64() == y.as_f64(),
        (Some(Value::Null), Some(Value::Null)) => true,
        (Some(Value::Bool(x)), Some(Value::Bool(y))) => x == y,
        (Some(Value::String(x)), Some(Value::String(y))) => x == y,
        _ => false,
    }
}

/// `x += d` sur une clé numérique d'un objet.
pub fn ajouter(o: &mut Map<String, Value>, cle: &str, d: f64) {
    let v = en_nombre(o.get(cle)) + d;
    o.insert(cle.into(), nombre(v));
}

fn est_indice(k: &str) -> Option<u64> {
    if k == "0" { return Some(0); }
    if k.starts_with('0') || k.is_empty() || !k.bytes().all(|c| c.is_ascii_digit()) || k.len() > 10 { return None; }
    k.parse::<u64>().ok().filter(|n| *n < 4_294_967_295)
}

/// `Object.keys(objet)` : les clés « indices » (0, 1, 2…) d'abord, par ordre croissant, puis les autres
/// dans l'ordre d'arrivée.
pub fn cles_js(o: &Map<String, Value>) -> Vec<&String> {
    let mut indices: Vec<(u64, &String)> = o.keys().filter_map(|k| est_indice(k).map(|n| (n, k))).collect();
    indices.sort_by_key(|(n, _)| *n);
    let mut r: Vec<&String> = indices.into_iter().map(|(_, k)| k).collect();
    r.extend(o.keys().filter(|k| est_indice(k).is_none()));
    r
}

/// `Object.keys(v)` pour n'importe quelle valeur (tableau : indices ; texte : positions ; sinon rien).
pub fn cles_valeur(v: Option<&Value>) -> Vec<String> {
    match v {
        Some(Value::Object(o)) => cles_js(o).into_iter().cloned().collect(),
        Some(Value::Array(a)) => (0..a.len()).map(|i| i.to_string()).collect(),
        Some(Value::String(s)) => (0..s.encode_utf16().count()).map(|i| i.to_string()).collect(),
        _ => Vec::new(),
    }
}

/// `v[cle]` pour un objet ou un tableau.
pub fn element<'a>(v: &'a Value, cle: &str) -> Option<&'a Value> {
    match v {
        Value::Object(o) => o.get(cle),
        Value::Array(a) => est_indice(cle).and_then(|i| a.get(i as usize)),
        _ => None,
    }
}

/// Tri par défaut de `Array.prototype.sort()` (unités UTF-16).
pub fn comparer_utf16(a: &str, b: &str) -> Ordering { a.encode_utf16().cmp(b.encode_utf16()) }

/// Longueur et découpe d'un texte en unités UTF-16, comme `texte.length` et `texte.slice(0, n)`.
pub fn longueur_utf16(s: &str) -> usize { s.encode_utf16().count() }
pub fn debut_utf16(s: &str, n: usize) -> String {
    String::from_utf16_lossy(&s.encode_utf16().take(n).collect::<Vec<u16>>())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn verite_comme_en_javascript() {
        assert!(!vrai(None));
        assert!(!vrai(Some(&json!(0))) && !vrai(Some(&json!(""))) && !vrai(Some(&json!(null))));
        assert!(vrai(Some(&json!({}))) && vrai(Some(&json!([]))) && vrai(Some(&json!("0"))));
    }

    #[test]
    fn nombres_et_textes() {
        assert_eq!(nombre(25.0), json!(25));
        assert_eq!(nombre(-0.0).to_string(), "0");
        assert_eq!(nombre(f64::NAN), Value::Null);
        assert_eq!(texte_en_nombre(" 12 "), 12.0);
        assert_eq!(texte_en_nombre("0x1A"), 26.0);
        assert!(texte_en_nombre("inf").is_nan());
        assert_eq!(en_nombre(Some(&json!(null))), 0.0);
        assert!(en_nombre(None).is_nan());
        assert_eq!(nombre_en_texte(1e21), "1e+21");
        assert_eq!(nombre_en_texte(1.5e-7), "1.5e-7");
        assert_eq!(nombre_en_texte(0.1), "0.1");
        assert_eq!(chaine(&json!([1, null, "a"])), "1,,a");
        assert_eq!(gabarit(None), "undefined");
    }

    #[test]
    fn arrondi_et_maximum() {
        assert_eq!(arrondi(-2.5), -2.0);
        assert_eq!(arrondi(2.5), 3.0);
        assert_eq!(arrondi(0.499_999_999_999_999_94), 0.0);
        assert!(max_js(1.0, f64::NAN).is_nan());
        assert_eq!(hypot_js(3.0, 4.0), 5.0);
        assert_eq!(hypot_js(0.0, -0.0), 0.0);
    }

    #[test]
    fn ordre_des_cles_comme_object_keys() {
        let v = json!({ "b": 1, "2": 0, "a": 2, "1": 0, "01": 0 });
        let cles: Vec<&String> = cles_js(v.as_object().unwrap());
        assert_eq!(cles, ["1", "2", "b", "a", "01"]);
        assert_eq!(comparer_utf16("\u{FF61}", "\u{1F600}"), Ordering::Greater, "tri UTF-16");
        assert_eq!(debut_utf16("abcdef", 3), "abc");
    }
}
