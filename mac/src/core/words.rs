//! Comparing what people write with what screens say.

/// Lowercase words between single spaces, with a space at both ends, so that whole words can be searched for.
/// Accents are dropped, because people type "gonder" for "gönder" and capitals of i differ between Turkish and
/// English. Developer names such as "sendButton" are split.
pub fn fold(text: &str) -> String {
    let mut folded = String::with_capacity(text.len() + 2);
    folded.push(' ');
    let mut previous = ' ';
    for character in text.chars() {
        if character.is_uppercase() && previous.is_lowercase() {
            push(&mut folded, ' ');
        }
        for lower in character.to_lowercase() {
            push(&mut folded, plain(lower));
        }
        previous = character;
    }
    push(&mut folded, ' ');
    folded
}

fn push(folded: &mut String, character: char) {
    match character {
        // the dot that "İ" leaves behind in lowercase
        '\u{307}' => {}
        c if c.is_alphanumeric() => folded.push(c),
        _ if folded.ends_with(' ') => {}
        _ => folded.push(' '),
    }
}

fn plain(character: char) -> char {
    match character {
        'ı' => 'i',
        'ö' => 'o',
        'ü' => 'u',
        'ş' => 's',
        'ç' => 'c',
        'ğ' => 'g',
        'â' => 'a',
        'î' => 'i',
        'û' => 'u',
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spelling_does_not_matter() {
        assert_eq!(fold("Karanlık modu  AÇ!"), " karanlik modu ac ");
        assert_eq!(fold("İLETİŞİM"), fold("iletişim"));
        assert_eq!(fold("sendButton"), " send button ");
        assert_eq!(fold(""), " ");
    }
}
