//! HTML as the outside services put it in their answers, read as text.

/// The text of a piece of HTML: its tags left out, its spaces made single. Its entities stay as written.
pub fn plain_text(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut inside = false;
    for c in html.chars() {
        match c {
            '<' => inside = true,
            '>' => inside = false,
            _ if !inside => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_texts_tags_go_and_its_spaces_are_single() {
        assert_eq!(plain_text("<a href=\"x\">Eric de Redelijkheid</a> from  Utrecht &amp; co"), "Eric de Redelijkheid from Utrecht &amp; co");
        assert_eq!(plain_text("\n  Tide Tables\n  <br><span class=\"artist\">\n    Glass Harbour\n  </span>\n"), "Tide Tables Glass Harbour");
    }
}
