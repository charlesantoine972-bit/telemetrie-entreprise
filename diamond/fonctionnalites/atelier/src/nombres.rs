//! Nombres comme en JavaScript : la version classique lit les sauvegardes avec `Number()`,
//! `parseFloat()` et `toLocaleString('fr-FR')`. On reproduit ces règles pour obtenir les mêmes valeurs.
use serde_json::{json, Value};

/// Vrai si `s` est un nombre décimal complet (« 12 », « -0.5 », « .5 », « 1e3 »).
fn decimal_complet(s: &str) -> bool {
    longueur_decimale(s) == Some(s.len())
}

/// Longueur du plus long début de `s` qui forme un nombre décimal (signe, chiffres, point, exposant).
fn longueur_decimale(s: &str) -> Option<usize> {
    let b = s.as_bytes();
    let mut i = 0;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') { i += 1; }
    let debut_chiffres = i;
    while i < b.len() && b[i].is_ascii_digit() { i += 1; }
    let mut chiffres = i - debut_chiffres;
    if i < b.len() && b[i] == b'.' {
        let j = i + 1;
        let mut k = j;
        while k < b.len() && b[k].is_ascii_digit() { k += 1; }
        chiffres += k - j;
        if chiffres > 0 { i = k; }
    }
    if chiffres == 0 { return None; }
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        let mut k = i + 1;
        if k < b.len() && (b[k] == b'+' || b[k] == b'-') { k += 1; }
        let d = k;
        while k < b.len() && b[k].is_ascii_digit() { k += 1; }
        if k > d { i = k; }
    }
    Some(i)
}

fn infini(s: &str) -> Option<f64> {
    match s {
        "Infinity" | "+Infinity" => Some(f64::INFINITY),
        "-Infinity" => Some(f64::NEG_INFINITY),
        _ => None,
    }
}

/// `Number(s)` : texte vide → 0, texte invalide → NaN.
pub fn number(s: &str) -> f64 {
    let t = s.trim();
    if t.is_empty() { return 0.0; }
    if let Some(v) = infini(t) { return v; }
    for (prefixe, base) in [("0x", 16), ("0X", 16), ("0o", 8), ("0O", 8), ("0b", 2), ("0B", 2)] {
        if let Some(r) = t.strip_prefix(prefixe) {
            return u128::from_str_radix(r, base).map(|v| v as f64).unwrap_or(f64::NAN);
        }
    }
    if decimal_complet(t) { t.parse::<f64>().unwrap_or(f64::NAN) } else { f64::NAN }
}

/// `Number(v) || 0` (valeur absente, invalide ou nulle → 0).
pub fn number_ou_0(v: Option<&str>) -> f64 {
    let n = v.map_or(0.0, number);
    if n.is_nan() { 0.0 } else { n }
}

/// `parseFloat(s)` : lit le début du texte, NaN si rien de lisible.
pub fn parse_float(s: &str) -> f64 {
    let t = s.trim_start();
    for (mot, v) in [("Infinity", f64::INFINITY), ("+Infinity", f64::INFINITY), ("-Infinity", f64::NEG_INFINITY)] {
        if t.starts_with(mot) { return v; }
    }
    match longueur_decimale(t) {
        Some(n) => t[..n].parse::<f64>().unwrap_or(f64::NAN),
        None => f64::NAN,
    }
}

/// `parseInt(s, 16) >>> 0` : début hexadécimal du texte, ramené sur 32 bits (0 si illisible).
fn hex_u32(s: &str) -> u32 {
    let t = s.trim_start();
    let (negatif, t) = match t.as_bytes().first() {
        Some(b'-') => (true, &t[1..]),
        Some(b'+') => (false, &t[1..]),
        _ => (false, t),
    };
    let t = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")).unwrap_or(t);
    let mut v: u32 = 0;
    for c in t.chars() {
        match c.to_digit(16) {
            Some(d) => v = v.wrapping_mul(16).wrapping_add(d),
            None => break,
        }
    }
    if negatif { v.wrapping_neg() } else { v }
}

/// Nombre d'une sauvegarde SII : décimal, ou « &hex » (float IEEE 754 sur 32 bits). Absent → 0.
pub fn float_sii(v: Option<&str>) -> f64 {
    let Some(v) = v else { return 0.0 };
    if let Some(h) = v.strip_prefix('&') {
        return f32::from_bits(hex_u32(h)) as f64;
    }
    let n = parse_float(v);
    if n.is_nan() { 0.0 } else { n }
}

/// `Math.round` de JavaScript (les demis vont vers +∞).
pub fn arrondi(x: f64) -> f64 {
    if !x.is_finite() { return x; }
    let f = x.floor();
    if x - f >= 0.5 { f + 1.0 } else { f }
}

/// `Math.max(a, b)` : NaN si l'un des deux l'est.
pub fn max_js(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else { a.max(b) }
}

/// Valeur JSON comme `JSON.stringify` : entier sans « .0 », NaN et infini → null.
pub fn nombre(x: f64) -> Value {
    if !x.is_finite() { return Value::Null; }
    if x.fract() == 0.0 && x.abs() < 9_007_199_254_740_992.0 { json!(x as i64) } else { json!(x) }
}

/// `n.toLocaleString('fr-FR')` : espace fine insécable entre les milliers, virgule, 3 décimales au plus.
pub fn fr(n: f64) -> String {
    if n.is_nan() { return "NaN".into(); }
    if n.is_infinite() { return if n > 0.0 { "∞".into() } else { "-∞".into() }; }
    let millieme = (n.abs() * 1000.0).round() as u128;
    let (entier, decimales) = (millieme / 1000, millieme % 1000);
    let chiffres = entier.to_string();
    let mut groupes = String::new();
    for (i, c) in chiffres.chars().enumerate() {
        if i > 0 && (chiffres.len() - i) % 3 == 0 { groupes.push('\u{202F}'); }
        groupes.push(c);
    }
    if decimales > 0 {
        let d = format!("{decimales:03}");
        groupes.push(',');
        groupes.push_str(d.trim_end_matches('0'));
    }
    if n < 0.0 && millieme > 0 { format!("-{groupes}") } else { groupes }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_comme_javascript() {
        assert_eq!(number("12"), 12.0);
        assert_eq!(number(" 1e3 "), 1000.0);
        assert_eq!(number(""), 0.0);
        assert!(number("12abc").is_nan());
        assert!(number("&3e800000").is_nan());
        assert!(number("inf").is_nan());
        assert_eq!(number("0x10"), 16.0);
        assert_eq!(number_ou_0(None), 0.0);
        assert_eq!(number_ou_0(Some("abc")), 0.0);
    }

    #[test]
    fn parse_float_et_float_sii() {
        assert_eq!(parse_float("0.5abc"), 0.5);
        assert!(parse_float("abc").is_nan());
        assert_eq!(float_sii(Some("&3e800000")), 0.25);
        assert_eq!(float_sii(Some("&bf800000")), -1.0);
        assert_eq!(float_sii(Some("nul")), 0.0);
        assert_eq!(float_sii(None), 0.0);
    }

    #[test]
    fn arrondi_et_json() {
        assert_eq!(arrondi(2.5), 3.0);
        assert_eq!(arrondi(-2.5), -2.0);
        assert_eq!(nombre(5000.0).to_string(), "5000");
        assert_eq!(nombre(0.25).to_string(), "0.25");
        assert_eq!(nombre(f64::NAN), Value::Null);
    }

    #[test]
    fn format_francais() {
        assert_eq!(fr(5000.0), "5\u{202F}000");
        assert_eq!(fr(-1234567.0), "-1\u{202F}234\u{202F}567");
        assert_eq!(fr(12.3456), "12,346");
        assert_eq!(fr(999.0), "999");
        assert_eq!(fr(0.5), "0,5");
    }
}
