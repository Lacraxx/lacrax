//! The short list of commands that only read, and what each one can be given.

use super::line::{Token, VERSIONS};

/// What each value has to be for its command to stay a reading.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Takes {
    /// Inside the folder.
    Path,
    /// The same, or a file of another commit: "HEAD:src/a.ts".
    Revision,
    /// It is searched for, or shown: it opens nothing.
    Text,
    Number,
    /// The name of a property, never an expression.
    Name,
}

pub(super) struct Reader {
    pub(super) names: &'static [&'static str],
    /// Those that take nothing.
    switches: &'static [&'static str],
    flags: &'static [(&'static str, Takes)],
    /// The first value without a flag, and the rest.
    values: Option<(Takes, Takes)>,
    /// PowerShell takes a flag in any case, and `rg` and `git` do not: there, -C and -c differ.
    is_exact: bool,
}

use Takes::{Name, Number, Path as Place, Revision, Text};

/// Those that can open a line.
const SOURCES: &[Reader] = &[
    Reader {
        names: &["get-content", "gc", "cat", "type"],
        switches: &["-raw"],
        flags: &[
            ("-path", Place),
            ("-literalpath", Place),
            ("-totalcount", Number),
            ("-first", Number),
            ("-head", Number),
            ("-tail", Number),
            ("-last", Number),
            ("-encoding", Name),
        ],
        values: Some((Place, Place)),
        is_exact: false,
    },
    Reader {
        names: &["get-childitem", "gci", "ls", "dir"],
        switches: &["-recurse", "-force", "-file", "-directory", "-name", "-hidden"],
        flags: &[
            ("-path", Place),
            ("-literalpath", Place),
            ("-filter", Text),
            ("-include", Text),
            ("-exclude", Text),
            ("-depth", Number),
        ],
        values: Some((Place, Place)),
        is_exact: false,
    },
    Reader {
        names: &["select-string", "sls"],
        switches: &["-simplematch", "-casesensitive", "-list", "-allmatches", "-notmatch"],
        flags: &[
            ("-path", Place),
            ("-literalpath", Place),
            ("-pattern", Text),
            ("-context", Number),
        ],
        values: Some((Text, Place)),
        is_exact: false,
    },
    Reader {
        names: &["test-path"],
        switches: &[],
        flags: &[("-path", Place), ("-literalpath", Place), ("-pathtype", Name)],
        values: Some((Place, Place)),
        is_exact: false,
    },
    Reader {
        names: &["get-location", "pwd"],
        switches: &[],
        flags: &[],
        values: None,
        is_exact: false,
    },
    Reader {
        names: &["write-output", "echo"],
        switches: &[],
        flags: &[],
        values: Some((Text, Text)),
        is_exact: false,
    },
    Reader {
        names: &["rg"],
        switches: &[
            "-n",
            "--line-number",
            "-i",
            "--ignore-case",
            "-l",
            "--files-with-matches",
            "-F",
            "--fixed-strings",
            "-w",
            "--word-regexp",
            "-S",
            "--smart-case",
            "-c",
            "--count",
            "--hidden",
            "--no-heading",
            "-H",
            "--with-filename",
        ],
        flags: &[
            ("-g", Text),
            ("--glob", Text),
            ("-A", Number),
            ("-B", Number),
            ("-C", Number),
            ("-m", Number),
            ("--max-count", Number),
            ("--max-depth", Number),
            ("-t", Name),
            ("--type", Name),
        ],
        values: Some((Text, Place)),
        is_exact: true,
    },
];

/// What the computer says of itself: the hour, what is open in it, and its PowerShell.
const SYSTEM: &[Reader] = &[
    Reader {
        names: &["get-date"],
        switches: &["-asutc"],
        flags: &[("-format", Text), ("-uformat", Text), ("-displayhint", Name)],
        values: None,
        is_exact: false,
    },
    Reader {
        names: &["get-timezone", "gtz"],
        switches: &["-listavailable"],
        flags: &[("-id", Text), ("-name", Text)],
        values: None,
        is_exact: false,
    },
    Reader {
        names: &["get-process", "gps", "ps"],
        switches: &[],
        flags: &[("-name", Text), ("-id", Number)],
        values: Some((Text, Text)),
        is_exact: false,
    },
    Reader { names: &[VERSIONS], switches: &[], flags: &[], values: None, is_exact: false },
];

/// Never npm, yarn, pnpm, cargo or dotnet: a file of the project can say which one to run.
const VERSIONED: &[&str] = &[
    "node", "bun", "deno", "python", "python3", "py", "pip", "git", "gh", "docker", "java", "php",
    "ruby",
];
const VERSION: Reader = Reader {
    names: VERSIONED,
    switches: &["--version", "-v"],
    flags: &[],
    values: None,
    is_exact: true,
};

/// Only that, and once: with nothing behind it, many of them wait to be told what to run.
fn asks_version(name: &str, rest: &[Token]) -> bool {
    let [Token::Word { text, quoted: false }] = rest else { return false };
    // For Python that letter is another thing.
    text == "--version" || (text == "-v" && name == "node")
}

/// With `--files`, or with what it looks for behind `-e`, everything without a flag is a place.
const RG_FILES: Reader = Reader {
    names: &["rg"],
    switches: &["--files", "--hidden", "-n", "-i", "-l", "-S", "-w", "-F"],
    flags: &[
        ("-g", Text),
        ("--glob", Text),
        ("-e", Text),
        ("--regexp", Text),
        ("--max-depth", Number),
    ],
    values: Some((Place, Place)),
    is_exact: true,
};

/// Of git, only what looks. Given a place outside the folder, `git diff` would read it.
const GIT: Reader = Reader {
    names: &["status", "diff", "log", "show", "ls-files", "rev-parse"],
    switches: &[
        "--short",
        "-s",
        "-b",
        "--branch",
        "--porcelain",
        "--stat",
        "--name-only",
        "--name-status",
        "--oneline",
        "--cached",
        "--staged",
        "--abbrev-ref",
        "--show-toplevel",
        "-p",
        "--patch",
        "--",
        "-1",
        "-2",
        "-3",
        "-5",
        "-10",
        "-20",
    ],
    flags: &[("-n", Number)],
    values: Some((Revision, Revision)),
    is_exact: true,
};

/// Those that only get what another one read.
const FILTERS: &[Reader] = &[
    Reader {
        names: &["select-object", "select"],
        switches: &["-unique"],
        flags: &[
            ("-first", Number),
            ("-last", Number),
            ("-skip", Number),
            ("-property", Name),
            ("-expandproperty", Name),
        ],
        values: Some((Name, Name)),
        is_exact: false,
    },
    Reader {
        names: &["sort-object", "sort"],
        switches: &["-descending", "-unique"],
        flags: &[("-property", Name)],
        values: Some((Name, Name)),
        is_exact: false,
    },
    Reader {
        names: &["measure-object", "measure"],
        switches: &["-line", "-word", "-character"],
        flags: &[],
        values: None,
        is_exact: false,
    },
    Reader {
        names: &["select-string", "sls"],
        switches: &["-simplematch", "-casesensitive", "-list", "-allmatches", "-notmatch"],
        flags: &[("-pattern", Text), ("-context", Number)],
        values: Some((Text, Name)),
        is_exact: false,
    },
];

impl Reader {
    /// Each value, with what it has to be. Nothing if there is something that it does not know.
    pub(super) fn asked<'a>(&self, words: &'a [Token]) -> Option<Vec<(Takes, &'a str)>> {
        let same = |a: &str, b: &str| a == b || (!self.is_exact && a.eq_ignore_ascii_case(b));
        // With the pattern behind its flag, what goes loose is a place from the first one.
        let is_pattern =
            |w: &Token| matches!(w, Token::Word { text, quoted: false } if same(text, "-pattern"));
        let mut is_first = !words.iter().any(is_pattern);
        let (mut all, mut words) = (Vec::new(), words.iter());
        while let Some(Token::Word { text, quoted }) = words.next() {
            // PowerShell takes a quoted "-x" as a value. For a program, it is one more flag.
            if text.starts_with('-') && (self.is_exact || !quoted) {
                if self.switches.iter().any(|s| same(text, s)) {
                    continue;
                }
                let (_, takes) = self.flags.iter().find(|(name, _)| same(text, name))?;
                let Some(Token::Word { text: value, .. }) = words.next() else { return None };
                if value.starts_with('-') {
                    return None;
                }
                all.push((*takes, value.as_str()));
            } else {
                let (first, rest) = self.values?;
                all.push((if is_first { first } else { rest }, text.as_str()));
                is_first = false;
            }
        }
        Some(all)
    }

    pub(super) fn reads(&self, words: &[Token], place: &dyn Fn(Takes, &str) -> bool) -> bool {
        let fits = |takes: Takes, text: &str| match takes {
            Text => true,
            Place => place(takes, text),
            Revision => match text.split_once(':') {
                // One letter is a drive, and that is a place.
                Some((commit, path)) if commit.len() > 1 => {
                    place(takes, commit) && place(takes, path)
                }
                _ => place(takes, text),
            },
            Number => text.chars().all(|c| c.is_ascii_digit()),
            Name => text.chars().all(|c| c.is_ascii_alphanumeric()),
        };
        self.asked(words).is_some_and(|all| all.into_iter().all(|(takes, text)| fits(takes, text)))
    }
}

/// Who would run a command, and what it is given. The first of a line opens what the rest get.
pub(super) fn reader_of(
    command: &[Token],
    is_first: bool,
    with_git: bool,
) -> Option<(&'static Reader, &[Token])> {
    let [Token::Word { text: name, quoted: false }, rest @ ..] = command else { return None };
    let name = name.to_lowercase();
    let says = |flags: &[&str]| {
        rest.iter().any(|t| matches!(t, Token::Word { text, .. } if flags.contains(&&**text)))
    };
    match (name.as_str(), rest) {
        (name, rest) if is_first && VERSIONED.contains(&name) && asks_version(name, rest) => {
            Some((&VERSION, rest))
        }
        ("git", [Token::Word { text, quoted: false }, rest @ ..]) if is_first && with_git => {
            GIT.names.contains(&text.as_str()).then_some((&GIT, rest))
        }
        ("rg", rest) if is_first && says(&["--files", "-e", "--regexp"]) => Some((&RG_FILES, rest)),
        (name, rest) => {
            let known = if is_first { [SOURCES, SYSTEM] } else { [FILTERS, &[]] };
            let is_it = |r: &&Reader| r.names.iter().any(|n| n.eq_ignore_ascii_case(name));
            Some((known.into_iter().flatten().find(is_it)?, rest))
        }
    }
}
