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

/// A word, with the marks that open before it and those that close after it.
struct Said<'a> {
    opens: &'a str,
    word: &'a str,
    closes: &'a str,
}

fn said(text: &str) -> Vec<Said<'_>> {
    let part = |whole| {
        let word = str::trim_start_matches(whole, OPENS);
        let (opens, _) = whole.split_at(whole.len() - word.len());
        let (word, closes) = word.split_at(word.trim_end_matches(CLOSES).len());
        Said { opens, word, closes }
    };
    text.split_whitespace().map(part).filter(|s| !s.word.is_empty()).collect()
}

/// The same word, whatever its capitals and its accents.
fn plain(word: &str) -> String {
    let bare = |c: char| match c {
        'á' | 'à' | 'â' | 'ä' | 'ã' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'ö' | 'õ' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        c => c,
    };
    word.to_lowercase().chars().map(bare).collect()
}

fn with_capital(word: &str) -> String {
    let mut letters = word.chars();
    letters.next().map_or_else(String::new, |c| c.to_uppercase().chain(letters).collect())
}

/// How far one word is from the other. Heard wrong, it most often begins the same.
fn apart(a: &str, b: &str) -> usize {
    match () {
        () if a == b => 0,
        () if a.chars().next() == b.chars().next() => GONE,
        () => GONE + 1,
    }
}
/// The same for one that only one of them has.
const GONE: usize = 2;

/// Which word of one is which of the other: with nothing on a side, it is only in the other one.
fn paired(read: &[String], live: &[String]) -> Vec<(Option<usize>, Option<usize>)> {
    // How far the rest of one is from the rest of the other, from each place on.
    let mut left = vec![vec![0_usize; live.len() + 1]; read.len() + 1];
    for i in (0..=read.len()).rev() {
        for j in (0..=live.len()).rev() {
            left[i][j] = match (read.get(i), live.get(j)) {
                (Some(a), Some(b)) => (left[i + 1][j + 1] + apart(a, b))
                    .min(left[i + 1][j] + GONE)
                    .min(left[i][j + 1] + GONE),
                _ => (read.len() - i + live.len() - j) * GONE,
            };
        }
    }
    let (mut i, mut j, mut pairs) = (0, 0, Vec::new());
    while i < read.len() || j < live.len() {
        let is_both = (read.get(i).zip(live.get(j)))
            .is_some_and(|(a, b)| left[i][j] == left[i + 1][j + 1] + apart(a, b));
        let is_read = is_both || i < read.len() && left[i][j] == left[i + 1][j] + GONE;
        let is_live = is_both || !is_read;
        pairs.push((is_read.then_some(i), is_live.then_some(j)));
        i += usize::from(is_read);
        j += usize::from(is_live);
    }
    pairs
}

/// Read again it knows the words, and loses marks: these stay as the person saw them.
pub(super) fn marked(read: &str, live: &str) -> String {
    let (words, seen) = (said(read), said(live));
    if seen.iter().all(|s| s.opens.is_empty() && s.closes.is_empty()) {
        return read.to_owned();
    }
    let ends = |marks: &str| marks.contains(['.', '?', '!']);
    let all = |of: &[Said]| of.iter().map(|s| plain(s.word)).collect::<Vec<_>>();
    // Each word, and what closes after it.
    let mut out: Vec<(String, &str)> = Vec::with_capacity(words.len());
    let mut opens = "";
    for (i, j) in paired(&all(&words), &all(&seen)) {
        let was = j.map(|j| &seen[j]);
        if let Some(was) = was.filter(|w| !w.opens.is_empty()) {
            opens = was.opens;
        }
        if let Some(i) = i {
            let own = words[i].word;
            let is_same = was.is_some_and(|w| plain(w.word) == plain(own));
            let word = was.filter(|_| is_same).map_or(own, |w| w.word);
            let is_capital = |s: &Said| s.word.starts_with(char::is_uppercase);
            // It begins a sentence, or the person saw it so. The first one, as either of them.
            let begins = out.last().is_some_and(|(_, closes)| ends(closes))
                || was.is_some_and(is_capital)
                || out.is_empty()
                    && [&words, &seen].iter().any(|of| of.first().is_some_and(is_capital));
            let word = if begins { with_capital(word) } else { word.to_owned() };
            out.push((std::mem::take(&mut opens).to_owned() + &word, ""));
        }
        // Of a word that is gone, the one before keeps its mark, unless it has one that says more.
        if let (Some(was), Some((_, closes))) = (was, out.last_mut())
            && !was.closes.is_empty()
            && (closes.is_empty() || ends(was.closes) && !ends(closes))
        {
            *closes = was.closes;
        }
    }
    out.iter().map(|(word, closes)| format!("{word}{closes}")).collect::<Vec<_>>().join(" ")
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
    fn read_again_the_words_are_better_and_the_marks_are_those_that_were_seen() {
        for (read, live, expected) in [
            ("que tal como estás", "¿Qué tal? ¿Cómo estás?", "¿Qué tal? ¿Cómo estás?"),
            ("me dices la hora actual", "¿Me dices la hora actual?", "¿Me dices la hora actual?"),
            // What was heard wrong is fixed, also with one word more or less.
            (
                "Oye, cambia Lacrax al modo",
                "Oye, cambia la Acrax al modo.",
                "Oye, cambia Lacrax al modo.",
            ),
            ("haz un commit y abre", "Bien. Hace un commit, and abre", "Haz un commit, y abre"),
            ("está bien haz un commit", "Está bien. Hace un commit", "Está bien. Haz un commit"),
            // Only at the start is a capital of its own: there, what is live begins without it.
            ("No, eso no, mejor así", "no, eso no. Mejor así", "No, eso no. Mejor así"),
            // A word that is gone leaves its mark to the one before, or to the next if it opens.
            ("y como estás bien", "¿Eh y cómo estás, eh? Bien", "¿Y cómo estás? Bien"),
            ("la 3.5 de lacrax.dev", "¿La 3.5 de lacrax.dev?", "¿La 3.5 de lacrax.dev?"),
            // With no mark there was nothing to keep.
            (
                "Lo que quieras, con tus palabras.",
                "lo que quieras con tus palabras",
                "Lo que quieras, con tus palabras.",
            ),
        ] {
            assert_eq!(marked(read, live), expected);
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
