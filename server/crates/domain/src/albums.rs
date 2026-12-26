//! Duplicate albums: the same release sitting in two folders (`Melanie - …` and `Mélanie - …`). This module finds
//! candidate folders by name and compares them. It only reads; nothing here changes the library.

/// Lower-case, accents folded to their base letter, everything but letters and digits dropped. Two folder names
/// that fold to the same key are duplicate candidates.
pub fn fold(name: &str) -> String {
    name.chars().flat_map(char::to_lowercase).filter_map(base_letter).collect()
}

fn base_letter(c: char) -> Option<char> {
    let c = unaccented(c);
    c.is_alphanumeric().then_some(c)
}

/// A lower-case letter with its accent taken off ('é' -> 'e'); anything else as it is.
pub fn unaccented(c: char) -> char {
    match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => 'a',
        'ç' | 'ć' | 'č' => 'c',
        'ď' | 'đ' => 'd',
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ę' | 'ě' => 'e',
        'ì' | 'í' | 'î' | 'ï' | 'ī' | 'ı' => 'i',
        'ł' => 'l',
        'ñ' | 'ń' | 'ň' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ő' => 'o',
        'ř' => 'r',
        'ś' | 'š' | 'ş' => 's',
        'ť' => 't',
        'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ů' | 'ű' => 'u',
        'ý' | 'ÿ' => 'y',
        'ź' | 'ż' | 'ž' => 'z',
        c => c,
    }
}

/// What Jellyfin knows about one track; every field is optional because Jellyfin may not have scanned it yet.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Known {
    pub seconds: Option<f64>,
    pub kbps: Option<u32>,
    pub plays: u32,
    pub favourite: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_folds_to_its_plain_letters_and_digits() {
        assert_eq!(fold("Mélanie - Live! (2001)"), "melanielive2001");
    }
}
