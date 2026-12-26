//! Token pictures for the map. A content pack (a book) keeps them in a
//! `tokens/` folder, in sub-folders if it likes (`tokens/creatures/`,
//! `tokens/players/`); every PNG, WebP or JPEG file in there is a token.
//! The library lists them, and the map draws a creature or character with
//! the one matching it (`World::token_of`).

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The folder of a pack that holds its tokens.
pub const TOKENS_FOLDER: &str = "tokens";

/// The picture files a token may be.
pub const TOKEN_EXTENSIONS: [&str; 4] = ["png", "webp", "jpg", "jpeg"];

/// The creature sizes a token's file name may end with ("Dingpot_Tiny").
pub const SIZES: [&str; 6] = ["Tiny", "Small", "Medium", "Large", "Huge", "Gargantuan"];

/// One token picture.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Token {
    /// Lower-case key from the file name ("c_dingpot_tiny"); a later pack's
    /// token with the same key replaces an earlier one.
    pub id: String,
    /// The file name without its extension ("C_Dingpot_Tiny").
    pub name: String,
    /// The sub-folder of `tokens/` it is in ("creatures"), or "".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub group: String,
    /// The creature size its name ends with ("Tiny"), or "".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub size: String,
    pub path: PathBuf,
}

/// Is this a picture file a token can be?
pub fn is_token_file(path: &Path) -> bool {
    path.extension().map(|e| e.to_string_lossy().to_lowercase()).map(|e| TOKEN_EXTENSIONS.contains(&e.as_str())).unwrap_or(false)
}

/// The size a token's name gives: "C_Tall Man_Huge" is Huge, and so is
/// "TD_The_Tall_Man_huge_fey" (size, then creature type). A part naming two
/// sizes ("smallmedium", a creature that can be either) gives the first.
pub fn size_in_name(name: &str) -> String {
    let size_at_start = |part: &str| SIZES.iter().find(|s| part.get(..s.len()).is_some_and(|p| p.eq_ignore_ascii_case(s))).copied();
    for part in name.rsplit(['_', ' ', '-']) {
        if let Some(s) = size_at_start(part) {
            let rest = &part[s.len()..];
            if rest.is_empty() || SIZES.iter().any(|t| t.eq_ignore_ascii_case(rest)) {
                return s.to_string();
            }
        }
    }
    String::new()
}

/// The key of a token named `name`.
pub fn token_id(name: &str) -> String {
    let mut s: String = name.trim().to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect();
    while s.contains("__") {
        s = s.replace("__", "_");
    }
    s.trim_matches('_').to_string()
}

/// The two kinds of token picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    /// A portrait in a round frame (`tokens/circle/`, or a name starting `C_`).
    Circle,
    /// The creature seen from above, cut out (`tokens/top_down/`, or `TD_`).
    TopDown,
}

impl Token {
    /// Which kind this token is: by its folder, then by how its name starts.
    /// Anything else is drawn as a circle token.
    pub fn kind(&self) -> TokenKind {
        let first = self.group.split('/').next().unwrap_or("").to_lowercase().replace(['-', ' '], "_");
        if first == "top_down" || first == "topdown" {
            return TokenKind::TopDown;
        }
        if first == "circle" {
            return TokenKind::Circle;
        }
        if self.name.get(..3).is_some_and(|p| p.eq_ignore_ascii_case("td_")) {
            TokenKind::TopDown
        } else {
            TokenKind::Circle
        }
    }

    /// What the token is of, as a key to match: the name without its `C_` or
    /// `TD_` start and without the size (and creature type) at its end.
    /// "C_Barrow King_Large" and "TD_Barrow_King_large_undead" are both
    /// "barrow_king".
    pub fn subject(&self) -> String {
        let mut name = self.name.as_str();
        for p in ["TD_", "C_"] {
            if name.get(..p.len()).is_some_and(|s| s.eq_ignore_ascii_case(p)) {
                name = &name[p.len()..];
                break;
            }
        }
        let parts: Vec<&str> = name.split(['_', ' ', '-']).filter(|p| !p.is_empty()).collect();
        // the size, and everything after it, is not part of the name
        let is_size = |part: &str| !size_in_name(part).is_empty();
        let keep = parts.iter().rposition(|p| is_size(p)).filter(|&i| i > 0).unwrap_or(parts.len());
        match_key(&parts[..keep].join(" "))
    }
}

/// A name as a key to match tokens by: lower case, apostrophes dropped,
/// anything else not a letter or digit a single `_` ("Devil's Glove" is
/// "devils_glove").
pub fn match_key(name: &str) -> String {
    token_id(&name.replace(['\'', '’'], ""))
}

/// The token for something named by any of `keys` (creature id, creature
/// name, the combatant's name...), in the kind wanted, else the other kind.
pub fn find<'a>(tokens: impl IntoIterator<Item = &'a Token>, keys: &[String], kind: TokenKind) -> Option<&'a Token> {
    let keys: Vec<String> = keys.iter().map(|k| match_key(k)).filter(|k| !k.is_empty()).collect();
    if keys.is_empty() {
        return None;
    }
    let mut other = None;
    for t in tokens {
        if keys.contains(&t.subject()) {
            if t.kind() == kind {
                return Some(t);
            }
            other.get_or_insert(t);
        }
    }
    other
}

/// Copy a picture into a pack's tokens folder `tokens_dir`, in the sub-folder
/// `group` ("" for none, "creatures/goblins" for deeper), as it is: no
/// resizing, so a token keeps its see-through edges. When `size` is given
/// and the name gives none, `_Size` is put on the end of the name. Never
/// writes over a file: a taken name gets `_2`, `_3`. Returns the new path.
pub fn add_token(from: &Path, tokens_dir: &Path, group: &str, size: &str) -> Result<PathBuf, String> {
    if !is_token_file(from) {
        return Err(format!("{} isn't a PNG, WebP or JPEG picture", from.display()));
    }
    let mut dir = tokens_dir.to_path_buf();
    for part in group.split(['/', '\\']).map(str::trim).filter(|p| !p.is_empty()) {
        if part == "." || part == ".." || part.contains(':') {
            return Err(format!("\"{group}\" can't be a folder name"));
        }
        dir.push(part);
    }
    let stem = from.file_stem().map(|s| s.to_string_lossy().trim().to_string()).unwrap_or_default();
    let stem = stem.trim_start_matches(['.', '_']).to_string();
    let stem = if stem.is_empty() { "token".to_string() } else { stem };
    let stem = if !size.is_empty() && size_in_name(&stem).is_empty() { format!("{stem}_{size}") } else { stem };
    let ext = from.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    std::fs::create_dir_all(&dir).map_err(|e| format!("can't make {}: {e}", dir.display()))?;
    let mut to = dir.join(format!("{stem}.{ext}"));
    let mut n = 2;
    while to.exists() {
        to = dir.join(format!("{stem}_{n}.{ext}"));
        n += 1;
    }
    std::fs::copy(from, &to).map_err(|e| format!("can't copy {}: {e}", from.display()))?;
    Ok(to)
}

/// The plain name in a picture's file name, and the size it gives ("" for
/// none): "C_Ember_Imp_Tiny" is ("Ember Imp", "Tiny").
pub fn plain_name(stem: &str) -> (String, String) {
    let mut name = stem.trim();
    for p in ["TD_", "C_"] {
        if name.get(..p.len()).is_some_and(|s| s.eq_ignore_ascii_case(p)) {
            name = &name[p.len()..];
            break;
        }
    }
    let parts: Vec<&str> = name.split(['_', ' ']).filter(|p| !p.is_empty()).collect();
    let keep = parts.iter().rposition(|p| !size_in_name(p).is_empty()).filter(|&i| i > 0);
    let size = keep.map(|i| size_in_name(parts[i])).unwrap_or_default();
    (parts[..keep.unwrap_or(parts.len())].join(" "), size)
}

/// Where a circle token made for `name` goes in a pack's tokens folder:
/// `circle/C_<name>_<Size>.png`, so the map finds it by the name. `_2`, `_3`
/// is put after the size when the file is there already, or when `taken`
/// says its key is another book's token (one would hide the other).
pub fn circle_path(tokens_dir: &Path, name: &str, size: &str, taken: impl Fn(&str) -> bool) -> PathBuf {
    // what a Windows file name can't have becomes a space
    let clean: String = name.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { ' ' } else { c }).collect();
    let clean: String = clean.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(80).collect();
    let stem = format!("C_{}_{size}", if clean.is_empty() { "token" } else { clean.as_str() });
    let dir = tokens_dir.join("circle");
    let mut n = 1;
    loop {
        let file = if n == 1 { stem.clone() } else { format!("{stem}_{n}") };
        let to = dir.join(format!("{file}.png"));
        if !to.exists() && !taken(&token_id(&file)) {
            return to;
        }
        n += 1;
    }
}

/// Every token under `dir` (a pack's `tokens/` folder), sub-folders too.
pub fn scan(dir: &Path) -> Vec<Token> {
    let mut out = Vec::new();
    scan_into(dir, dir, &mut out);
    out
}

fn scan_into(root: &Path, dir: &Path, out: &mut Vec<Token>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut paths: Vec<PathBuf> = rd.filter_map(|e| e.ok()).map(|e| e.path()).collect();
    paths.sort();
    for p in paths {
        let file = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        if file.starts_with('.') || file.starts_with('_') {
            continue;
        }
        if p.is_dir() {
            scan_into(root, &p, out);
        } else if is_token_file(&p) {
            let name = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            let group = p.parent().and_then(|d| d.strip_prefix(root).ok()).map(|r| r.to_string_lossy().replace('\\', "/")).unwrap_or_default();
            out.push(Token { id: token_id(&name), size: size_in_name(&name), name, group, path: p });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_give_a_key_and_a_size() {
        assert_eq!(size_in_name("C_Dingpot_Tiny"), "Tiny");
        assert_eq!(size_in_name("C_Tall Man_huge"), "Huge");
        assert_eq!(size_in_name("Vex portrait"), "");
        assert_eq!(size_in_name("TD_The_Tall_Man_huge_fey"), "Huge");
        assert_eq!(size_in_name("TD_Old_Ways_Chosen_smallmedium_humanoid"), "Small");
        assert_eq!(size_in_name("Smallwood_token"), "");
        assert_eq!(token_id("C_Tall Man_Huge"), "c_tall_man_huge");
        assert!(is_token_file(Path::new("a/b.WebP")));
        assert!(!is_token_file(Path::new("a/b.toml")));
    }

    fn tok(group: &str, name: &str) -> Token {
        Token { id: token_id(name), name: name.into(), group: group.into(), size: size_in_name(name), path: PathBuf::from(format!("{group}/{name}.webp")) }
    }

    #[test]
    fn tokens_are_matched_by_what_they_are_of() {
        let c = tok("circle", "C_Barrow King_Large");
        let td = tok("top_down", "TD_Barrow_King_large_undead");
        assert_eq!((c.subject(), td.subject()), ("barrow_king".to_string(), "barrow_king".to_string()));
        assert_eq!((c.kind(), td.kind()), (TokenKind::Circle, TokenKind::TopDown));
        assert_eq!(tok("", "TD_Imp_tiny_fiend").kind(), TokenKind::TopDown, "by its name, out of a kind's folder");
        assert_eq!(tok("players", "Vex").kind(), TokenKind::Circle);
        assert_eq!(tok("circle", "C_Devil's Glove_Tiny").subject(), "devils_glove");
        assert_eq!(tok("top_down", "TD_Old_Ways_Chosen_smallmedium_humanoid").subject(), "old_ways_chosen");
        assert_eq!(tok("players", "Vex").subject(), "vex", "a name with no size");
        assert_eq!(tok("", "Large").subject(), "large", "a name that is only a size stays a name");
        let all = vec![c.clone(), td.clone(), tok("circle", "C_Bat Hound_Medium")];
        let keys = |k: &[&str]| k.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(find(&all, &keys(&["barrow_king"]), TokenKind::TopDown), Some(&td));
        assert_eq!(find(&all, &keys(&["Barrow King"]), TokenKind::Circle), Some(&c));
        assert_eq!(find(&all, &keys(&["bat_hound"]), TokenKind::TopDown).map(|t| t.name.as_str()), Some("C_Bat Hound_Medium"), "only a circle one: that one");
        assert_eq!(find(&all, &keys(&["goblin", "Goblin 2"]), TokenKind::Circle), None);
        assert_eq!(find(&all, &keys(&[""]), TokenKind::Circle), None);
    }

    #[test]
    fn a_dropped_token_is_copied_with_its_size_and_never_over_another() {
        let dir = std::env::temp_dir().join(format!("dnd_tokens_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let wolf = dir.join("Dire Wolf.png");
        std::fs::write(&wolf, b"png bytes").unwrap();
        let tokens = dir.join("book").join(TOKENS_FOLDER);
        let a = add_token(&wolf, &tokens, "creatures", "Large").unwrap();
        assert_eq!(a, tokens.join("creatures").join("Dire Wolf_Large.png"));
        assert_eq!(std::fs::read(&a).unwrap(), b"png bytes", "copied as it is");
        let b = add_token(&wolf, &tokens, "creatures", "Large").unwrap();
        assert_eq!(b.file_name().unwrap(), "Dire Wolf_Large_2.png", "the first one stays");
        let imp = dir.join("Imp_Tiny.webp");
        std::fs::write(&imp, b"x").unwrap();
        assert_eq!(add_token(&imp, &tokens, "", "Huge").unwrap(), tokens.join("Imp_Tiny.webp"), "the name's own size wins");
        assert!(add_token(&imp, &tokens, "../out", "").is_err());
        assert!(add_token(&dir.join("notes.txt"), &tokens, "", "").is_err());
        let found = scan(&tokens);
        let big = found.iter().find(|t| t.name == "Dire Wolf_Large").unwrap();
        assert_eq!((big.group.as_str(), big.size.as_str()), ("creatures", "Large"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_made_token_is_found_by_the_name_it_was_made_for() {
        assert_eq!(plain_name("C_Ember_Imp_Tiny"), ("Ember Imp".into(), "Tiny".into()));
        assert_eq!(plain_name("IMG_2041"), ("IMG 2041".into(), String::new()));
        assert_eq!(plain_name("Huge"), ("Huge".into(), String::new()));
        let dir = std::env::temp_dir().join(format!("dnd_circle_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for name in ["Goblin", "Devil's Glove", "Huge Rat", "Half-Ogre: the Elder", "Small Fry"] {
            let first = circle_path(&dir, name, "Medium", |_| false);
            std::fs::create_dir_all(first.parent().unwrap()).unwrap();
            std::fs::write(&first, b"x").unwrap();
            let second = circle_path(&dir, name, "Medium", |_| false);
            assert_ne!(first, second, "never over another");
            std::fs::write(&second, b"x").unwrap();
            for p in [first, second] {
                let t = scan(&dir).into_iter().find(|t| t.path == p).unwrap();
                assert_eq!((t.subject(), t.size.as_str(), t.kind()), (match_key(name), "Medium", TokenKind::Circle), "{}", t.name);
            }
        }
        // another book's token with the same key isn't hidden either
        let p = circle_path(&dir, "Wolf", "Medium", |id| id == "c_wolf_medium");
        assert_eq!(p.file_name().unwrap(), "C_Wolf_Medium_2.png");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
