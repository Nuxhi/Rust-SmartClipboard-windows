//! Devine le type d'un texte, avec quelques règles simples (sans IA).

pub fn detect(text: &str) -> &'static str {
    let text = text.trim();
    let one_word = !text.is_empty() && !text.contains(char::is_whitespace);

    if one_word
        && ["http://", "https://", "www."]
            .iter()
            .any(|start| text.starts_with(start))
    {
        "Lien"
    } else if one_word && is_email(text) {
        "Adresse e-mail"
    } else if is_number(text) {
        "Nombre"
    } else if is_code(text) {
        "Code"
    } else {
        "Texte"
    }
}

fn is_email(text: &str) -> bool {
    text.split_once('@').is_some_and(|(name, domain)| {
        !name.is_empty()
            && !domain.contains('@')
            && domain.contains('.')
            && !domain.starts_with('.')
            && !domain.ends_with('.')
    })
}

fn is_number(text: &str) -> bool {
    text.contains(|c: char| c.is_ascii_digit())
        && text
            .chars()
            .all(|c| c.is_ascii_digit() || c.is_whitespace() || "+-.,€$%".contains(c))
}

/// Une fin de ligne ou un symbole qu'on ne trouve pas dans une phrase.
fn is_code(text: &str) -> bool {
    text.lines()
        .any(|line| line.trim_end().ends_with([';', '{', '}']))
        || ["=>", "->", "</", "/>", "==", "!=", "&&", "||", "::"]
            .iter()
            .any(|symbol| text.contains(symbol))
}

#[cfg(test)]
mod tests {
    use super::detect;

    #[test]
    fn kinds_are_detected() {
        for (text, kind) in [
            ("https://slint.dev", "Lien"),
            ("Voir https://slint.dev demain", "Texte"),
            ("camille@exemple.fr", "Adresse e-mail"),
            ("@camille", "Texte"),
            ("06 12 34 56 78", "Nombre"),
            ("let a = 1;", "Code"),
            ("Bonjour ; ça va ?", "Texte"),
            ("24 rue des Martyrs, 75009 Paris", "Texte"),
            ("", "Texte"),
        ] {
            assert_eq!(detect(text), kind, "{text}");
        }
    }
}
