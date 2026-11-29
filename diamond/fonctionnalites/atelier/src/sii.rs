//! Lecture du texte SII (sauvegardes ETS2 / ATS déchiffrées) : blocs « type : id { … } », clés, listes.
//! Le JS cherche chaque bloc avec une expression régulière sur tout le fichier ; ici on range une fois
//! tous les en-têtes de blocs dans un index (bien plus rapide sur un game.sii de 10 Mo et plus).
use std::collections::HashMap;

/// Un bloc : `debut` = début de la ligne d'en-tête, `fin` = position du « \n} » qui le ferme.
#[derive(Debug, Clone, Copy)]
pub struct Unite<'a> {
    pub typ: &'a str,
    pub id: &'a str,
    pub debut: usize,
    pub fin: usize,
}

pub struct Sii<'a> {
    pub texte: &'a str,
    pub unites: Vec<Unite<'a>>,
    par_id: HashMap<&'a str, usize>,
}

/// En-tête de bloc, comme `^([a-z0-9_]+) : ([^\s{]+) \{$` du JS.
fn entete(ligne: &str) -> Option<(&str, &str)> {
    let ligne = ligne.strip_suffix('\r').unwrap_or(ligne);
    let (typ, reste) = ligne.split_once(" : ")?;
    if typ.is_empty() || !typ.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_') {
        return None;
    }
    let id = reste.strip_suffix(" {")?;
    if id.is_empty() || id.chars().any(|c| c.is_whitespace() || c == '{') { return None; }
    Some((typ, id))
}

impl<'a> Sii<'a> {
    pub fn new(texte: &'a str) -> Self {
        let mut unites = Vec::new();
        let mut par_id = HashMap::new();
        let mut pos = 0;
        for ligne in texte.split('\n') {
            if let Some((typ, id)) = entete(ligne) {
                let fin = texte[pos..].find("\n}").map_or(texte.len(), |i| pos + i);
                par_id.entry(id).or_insert(unites.len());
                unites.push(Unite { typ, id, debut: pos, fin });
            }
            pos += ligne.len() + 1;
        }
        Sii { texte, unites, par_id }
    }

    /// Bloc d'un identifiant (le premier s'il y en a plusieurs, comme le JS).
    pub fn unite(&self, id: Option<&str>) -> Option<Unite<'a>> {
        let id = id.filter(|v| !est_nul(Some(v)))?;
        self.par_id.get(id).map(|&i| self.unites[i])
    }

    pub fn existe(&self, id: &str) -> bool { self.par_id.contains_key(id) }

    pub fn de_type<'s>(&'s self, typ: &'s str) -> impl Iterator<Item = Unite<'a>> + 's {
        self.unites.iter().copied().filter(move |u| u.typ == typ)
    }

    pub fn premiere(&self, typ: &str) -> Option<Unite<'a>> { self.de_type(typ).next() }

    pub fn corps(&self, u: &Unite) -> &'a str { &self.texte[u.debut..u.fin.max(u.debut)] }

    /// Corps du premier bloc d'un type (texte vide s'il manque).
    pub fn corps_de(&self, typ: &str) -> &'a str {
        self.premiere(typ).map_or("", |u| self.corps(&u))
    }
}

/// `null`, texte vide ou `""` : valeur absente.
pub fn est_nul(v: Option<&str>) -> bool {
    matches!(v, None | Some("") | Some("null") | Some("\"\""))
}

/// Valeur d'une clé (` cle: valeur`), sans espaces autour.
pub fn get<'b>(corps: &'b str, cle: &str) -> Option<&'b str> {
    corps.split('\n').find_map(|l| {
        l.strip_prefix(' ')?.strip_prefix(cle)?.strip_prefix(": ").map(str::trim)
    })
}

pub fn has(corps: &str, cle: &str) -> bool { get(corps, cle).is_some() }

/// Taille au-delà de laquelle un rang de liste est jugé absurde (fichier abîmé) et ignoré.
const RANG_MAX: usize = 1_000_000;

/// Liste ` cle[i]: valeur` ; les trous restent `None` (comme un tableau creux en JS).
pub fn arr<'b>(corps: &'b str, cle: &str) -> Vec<Option<&'b str>> {
    let mut out: Vec<Option<&str>> = Vec::new();
    for l in corps.split('\n') {
        let Some(r) = l.strip_prefix(' ').and_then(|r| r.strip_prefix(cle)).and_then(|r| r.strip_prefix('[')) else { continue };
        let Some((rang, reste)) = r.split_once("]: ") else { continue };
        if rang.is_empty() || !rang.bytes().all(|b| b.is_ascii_digit()) { continue; }
        let Ok(i) = rang.parse::<usize>() else { continue };
        if i > RANG_MAX { continue; }
        if out.len() <= i { out.resize(i + 1, None); }
        out[i] = Some(reste.trim());
    }
    out
}

/// Éléments non nuls d'une liste.
pub fn refs<'b>(corps: &'b str, cle: &str) -> Vec<&'b str> {
    arr(corps, cle).into_iter().flatten().filter(|v| !est_nul(Some(v))).collect()
}

pub fn contient(liste: &[Option<&str>], id: &str) -> bool { liste.contains(&Some(id)) }

/// Remplace la valeur de la première ligne ` cle: …` (texte inchangé si la clé manque).
/// Remplacement littéral : un « $ » dans la valeur reste un « $ » (défaut S17 de la version classique).
pub fn set(texte: &str, cle: &str, valeur: &str) -> String {
    let mut pos = 0;
    for l in texte.split('\n') {
        let sans_r = l.strip_suffix('\r').unwrap_or(l);
        if let Some(r) = sans_r.strip_prefix(' ').and_then(|r| r.strip_prefix(cle)) {
            if r.starts_with(": ") {
                let debut = pos + 1 + cle.len() + 2;
                let fin = pos + sans_r.len();
                return format!("{}{}{}", &texte[..debut], valeur, &texte[fin..]);
            }
        }
        pos += l.len() + 1;
    }
    texte.to_string()
}

/// Chaîne SII → texte : guillemets retirés, `\xHH` = octets UTF-8, `\"` = guillemet.
pub fn dec_str(v: Option<&str>) -> String {
    let Some(v) = v else { return String::new() };
    let v = v.trim();
    let v = v.strip_prefix('"').unwrap_or(v);
    let v = v.strip_suffix('"').unwrap_or(v);
    let c: Vec<char> = v.chars().collect();
    let mut octets = Vec::with_capacity(v.len());
    let mut i = 0;
    while i < c.len() {
        if c[i] == '\\' && c.get(i + 1) == Some(&'x') {
            let h: String = c.iter().skip(i + 2).take(2).collect();
            octets.push(u8::from_str_radix(&h, 16).unwrap_or(0));
            i += 4;
        } else if c[i] == '\\' && c.get(i + 1) == Some(&'"') {
            octets.push(b'"');
            i += 2;
        } else {
            let mut tampon = [0u8; 4];
            octets.extend_from_slice(c[i].encode_utf8(&mut tampon).as_bytes());
            i += 1;
        }
    }
    String::from_utf8_lossy(&octets).into_owned()
}

/// Texte → chaîne SII entre guillemets (octets non ASCII, `"` et `\` écrits en `\xHH`).
pub fn enc_str(t: &str) -> String {
    let mut out = String::from("\"");
    for b in t.bytes() {
        if !(0x20..=0x7e).contains(&b) || b == b'"' || b == b'\\' { out.push_str(&format!("\\x{b:02x}")); } else { out.push(b as char); }
    }
    out.push('"');
    out
}

/// Nom de profil ou d'entreprise : 1 à 30 caractères (comptés comme en JS), sans caractère de contrôle.
pub fn verifier_nom(t: &str, libelle: &str) -> Result<String, String> {
    let t = t.trim();
    if t.is_empty() { return Err(format!("{libelle} ne peut pas être vide.")); }
    if t.encode_utf16().count() > 30 { return Err(format!("{libelle} : 30 caractères maximum.")); }
    if t.chars().any(|c| (c as u32) < 0x20) { return Err(format!("{libelle} contient des caractères interdits.")); }
    Ok(t.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: &str = "SiiNunit\n{\neconomy : _nameless.1 {\n bank: _nameless.2\n list: 3\n list[0]: a\n list[2]: c \n}\nbank : _nameless.2 {\n money_account: 5\n}\n}\n";

    #[test]
    fn index_des_blocs() {
        let s = Sii::new(T);
        assert_eq!(s.unites.len(), 2);
        let b = s.unite(Some("_nameless.2")).unwrap();
        assert_eq!(b.typ, "bank");
        assert_eq!(get(s.corps(&b), "money_account"), Some("5"));
        assert!(s.unite(Some("null")).is_none());
        assert_eq!(s.corps_de("absent"), "");
    }

    #[test]
    fn listes_creuses() {
        let s = Sii::new(T);
        let eco = s.corps_de("economy");
        assert_eq!(arr(eco, "list"), vec![Some("a"), None, Some("c")]);
        assert_eq!(refs(eco, "list"), vec!["a", "c"]);
        assert_eq!(get(eco, "list"), Some("3"));
    }

    #[test]
    fn crlf_accepte() {
        let t = T.replace('\n', "\r\n");
        let s = Sii::new(&t);
        assert_eq!(s.unites.len(), 2);
        assert_eq!(get(s.corps_de("bank"), "money_account"), Some("5"));
    }

    #[test]
    fn chaines_et_dollar() {
        assert_eq!(dec_str(Some("\"Fr\\xc3\\xa9d\\\"\"")), "Fréd\"");
        assert_eq!(enc_str("Éa\"$"), "\"\\xc3\\x89a\\x22$\"");
        let t = set(" profile_name: \"x\"\n autre: 1\n", "profile_name", "\"$1 $& A\"");
        assert_eq!(t, " profile_name: \"$1 $& A\"\n autre: 1\n");
        assert_eq!(set(" a: 1\n", "b", "2"), " a: 1\n");
    }

    #[test]
    fn noms() {
        assert!(verifier_nom("  ", "Le nom").unwrap_err().contains("vide"));
        assert!(verifier_nom(&"a".repeat(31), "Le nom").is_err());
        assert!(verifier_nom("a\u{1}", "Le nom").is_err());
        assert_eq!(verifier_nom(" Jean ", "Le nom").unwrap(), "Jean");
    }
}
