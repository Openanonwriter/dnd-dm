//! Finding an option by typing part of its name.

/// Lower case, with punctuation as spaces, so "half elf" finds "Half-Elf"
/// and "folks" finds "Folk's".
fn plain(s: &str) -> String {
    let s: String = s.to_lowercase().chars().filter(|c| !matches!(c, '\'' | '’')).map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// How well a name fits what was typed, best first: 0 it starts so, 1 one of
/// its words does, 2 it is in there somewhere, 3 every word typed is. `None`:
/// it doesn't fit. Nothing typed fits everything.
pub fn fit(name: &str, typed: &str) -> Option<u8> {
    let (name, typed) = (plain(name), plain(typed));
    if name.starts_with(&typed) {
        Some(0)
    } else if name.contains(&format!(" {typed}")) {
        Some(1)
    } else if name.contains(&typed) {
        Some(2)
    } else {
        typed.split(' ').all(|w| name.contains(w)).then_some(3)
    }
}

/// The options that fit what was typed, best first, otherwise in their order.
pub fn matching<T>(options: impl IntoIterator<Item = T>, typed: &str, name: impl Fn(&T) -> String) -> Vec<T> {
    let mut hits: Vec<(u8, T)> = options.into_iter().filter_map(|o| fit(&name(&o), typed).map(|r| (r, o))).collect();
    hits.sort_by_key(|(r, _)| *r);
    hits.into_iter().map(|(_, o)| o).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_finds_names() {
        let names = ["High Elf", "Elf", "Half-Elf", "Shelfling", "Dwarf", "Folk's Hero"];
        let find = |t: &str| matching(names, t, |n| n.to_string());
        assert_eq!(find("elf"), ["Elf", "High Elf", "Half-Elf", "Shelfling"]);
        assert_eq!(find("half elf"), ["Half-Elf"]);
        assert_eq!(find("ELF half"), ["Half-Elf"]);
        assert_eq!(find("folks"), ["Folk's Hero"]);
        assert_eq!(find("  ").len(), names.len());
        assert!(find("orc").is_empty());
    }
}
