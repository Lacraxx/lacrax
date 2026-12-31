//! What it writes, as a person would: it sometimes leaves no space after a mark.

const CLOSES: [char; 6] = ['.', ',', '?', '!', ':', ';'];
const OPENS: [char; 2] = ['¿', '¡'];

/// Whether these two go apart. "3.5" and "lacrax.dev" do not.
fn needs_space(before: char, next: char) -> bool {
    let is_mark = |c: char| matches!(c, '?' | '!') && next.is_alphanumeric();
    OPENS.contains(&next) && !before.is_whitespace() && !OPENS.contains(&before) && before != '('
        || is_mark(before)
        || matches!(before, ',' | ';') && next.is_alphabetic()
}

/// What is sure, and what comes after it and can still change.
pub(super) fn tidy(sure: &str, unsure: &str) -> (String, String) {
    let mut last = None;
    let mut spaced = |text: &str| {
        let mut out = String::with_capacity(text.len());
        for c in text.chars() {
            // Two spaces, or one before a mark that closes, are never what was said.
            if c.is_whitespace() && last.is_none_or(char::is_whitespace) {
                continue;
            }
            if CLOSES.contains(&c) && last.is_some_and(char::is_whitespace) && out.ends_with(' ') {
                out.pop();
            } else if last.is_some_and(|before| needs_space(before, c)) {
                out.push(' ');
            }
            out.push(c);
            last = Some(c);
        }
        out
    };
    (spaced(sure), spaced(unsure))
}

/// "TyScript" is no other word. Only with a capital inside: "Calculadora" has a plural.
fn is_almost(said: &str, name: &str) -> bool {
    let is_made_up = name.chars().skip(1).any(char::is_uppercase);
    let (said, name) = (said.to_lowercase(), name.to_lowercase());
    if said == name {
        return true;
    }
    let (said, name): (Vec<char>, Vec<char>) = (said.chars().collect(), name.chars().collect());
    if !is_made_up || name.len() < 9 || said.len().abs_diff(name.len()) > 2 {
        return false;
    }
    // How many letters have to be put, taken away or changed to go from one to the other.
    let mut row: Vec<usize> = (0..=name.len()).collect();
    for (i, a) in said.iter().enumerate() {
        let mut before = std::mem::replace(&mut row[0], i + 1);
        for (j, b) in name.iter().enumerate() {
            let changed = before + usize::from(a != b);
            before = row[j + 1];
            row[j + 1] = changed.min(before + 1).min(row[j] + 1);
        }
    }
    row[name.len()] <= 2
}

/// A name is written as whoever gave it writes it. "react" is also a verb, and stays.
pub(super) fn named(text: &str, words: &[String]) -> String {
    let is_name = |w: &&String| w.as_str() != "React" && w.chars().any(char::is_uppercase);
    let names: Vec<_> = words.iter().filter(is_name).collect();
    let as_named = |said: &str| {
        let own = names.iter().find(|n| is_almost(said, n));
        own.map_or_else(|| said.to_owned(), |n| (*n).clone())
    };
    let mut out = String::with_capacity(text.len());
    let mut word = String::new();
    for c in text.chars() {
        if c.is_alphanumeric() {
            word.push(c);
            continue;
        }
        out += &as_named(&std::mem::take(&mut word));
        out.push(c);
    }
    out + &as_named(&word)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mark_is_never_stuck_to_the_word_that_follows() {
        for (said, expected) in [
            ("Hola¿Qué tal?¿Cómo estás?", "Hola ¿Qué tal? ¿Cómo estás?"),
            ("sus preguntas.¿Me entiendes?", "sus preguntas. ¿Me entiendes?"),
            ("Sí,permítelo", "Sí, permítelo"),
            ("What?Yes", "What? Yes"),
            ("  la  3.5 de lacrax.dev, a las 10:30 ", "la 3.5 de lacrax.dev, a las 10:30 "),
            ("¡¿Qué?!", "¡¿Qué?!"),
            ("Hola , bien", "Hola, bien"),
        ] {
            assert_eq!(tidy(said, "").0, expected);
        }
    }

    #[test]
    fn a_name_is_written_as_it_is() {
        let words = ["Lacrax", "GitHub", "push", "React"].map(String::from);
        let said = named("oye, lacrax: haz push a github. No react", &words);
        assert_eq!(said, "oye, Lacrax: haz push a GitHub. No react");
        assert_eq!(named("", &words), "");
    }

    #[test]
    fn a_long_name_that_was_almost_heard_is_that_one() {
        let words = ["TypeScript", "JavaScript", "Lacrax", "Calculadora"].map(String::from);
        assert_eq!(named("en TyScript y javascrip", &words), "en TypeScript y JavaScript");
        // A short one is too close to words of every day, and a long word can be another one.
        assert_eq!(named("la cras y calculadoras", &words), "la cras y calculadoras");
        assert_eq!(named("transcript y manuscrito", &words), "transcript y manuscrito");
    }

    #[test]
    fn what_can_still_change_goes_on_from_what_is_sure() {
        let as_said = |sure: &str, unsure: &str| {
            let (a, b) = tidy(sure, unsure);
            a + &b
        };
        assert_eq!(as_said("Hola", "¿Qué tal"), "Hola ¿Qué tal");
        assert_eq!(as_said("Hola ", " qué tal"), "Hola qué tal");
        assert_eq!(tidy("", "Oye"), (String::new(), "Oye".into()));
    }
}
