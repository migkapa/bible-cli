use std::collections::HashMap;
use std::sync::OnceLock;

use crate::suggest::closest;

pub struct BookDef {
    pub name: &'static str,
    pub aliases: &'static [&'static str],
}

/// Resolve a book name, alias, or OSIS code (`1 Corinthians`, `1 cor`, `1Cor`,
/// `1co`) to its canonical name. Case, punctuation, and the space after a
/// leading book number are all ignored.
pub fn normalize_book(input: &str) -> Option<&'static str> {
    book_lookup().get(&normalize_key(input)).copied()
}

/// The error for a name `normalize_book` rejects, suggesting the book that was
/// probably meant.
pub fn unknown_book(input: &str) -> anyhow::Error {
    match suggest_book(input) {
        Some(book) => anyhow::anyhow!("Unknown book: {}. Did you mean {}?", input, book),
        None => anyhow::anyhow!("Unknown book: {} (`bible books` lists them)", input),
    }
}

fn suggest_book(input: &str) -> Option<&'static str> {
    // Book numbers are compared exactly: "4 John" is not a typo for "1 John".
    fn split_number(key: &str) -> (&str, &str) {
        key.split_at(key.bytes().take_while(u8::is_ascii_digit).count())
    }
    let key = normalize_key(input);
    let (number, name) = split_number(&key);
    let spellings: Vec<(String, &'static str)> = BOOKS
        .iter()
        .flat_map(|book| book_spellings(book).map(|s| (normalize_key(s), book.name)))
        .collect();
    let candidates = spellings.iter().filter_map(|(spelling, book)| {
        let (n, rest) = split_number(spelling);
        // Short abbreviations are one edit away from almost anything.
        (n == number && rest.trim().len() >= 4).then_some((rest.trim(), *book))
    });
    closest(name.trim(), candidates)
}

/// Every accepted spelling of every book, keyed by `normalize_key`. Built once:
/// the cache normalizes a book name per verse while installing a translation.
fn book_lookup() -> &'static HashMap<String, &'static str> {
    static LOOKUP: OnceLock<HashMap<String, &'static str>> = OnceLock::new();
    LOOKUP.get_or_init(|| {
        let mut map = HashMap::new();
        for book in BOOKS {
            for spelling in book_spellings(book) {
                map.insert(normalize_key(spelling), book.name);
            }
        }
        map
    })
}

fn book_spellings(book: &BookDef) -> impl Iterator<Item = &'static str> {
    [book.name, osis_code(book.name)]
        .into_iter()
        .chain(book.aliases.iter().copied())
}

/// Books with a single chapter, where `Jude 5` conventionally means verse 5.
pub fn is_single_chapter(name: &str) -> bool {
    matches!(name, "Obadiah" | "Philemon" | "2 John" | "3 John" | "Jude")
}

/// Number of Old Testament books at the front of `BOOKS`.
pub const OT_BOOK_COUNT: usize = 39;

/// Canonical position of a book (0-based) within `BOOKS`, by canonical name.
pub fn book_position(name: &str) -> Option<usize> {
    BOOKS.iter().position(|b| b.name == name)
}

/// `true` for an Old Testament book, `false` for New Testament, `None` if unknown.
pub fn is_old_testament(name: &str) -> Option<bool> {
    book_position(name).map(|i| i < OT_BOOK_COUNT)
}

/// OSIS book code for a canonical book name (e.g. "John" -> "John", "1 Corinthians"
/// -> "1Cor"). Used to build stable, joinable verse ids like `John.3.16`.
pub fn osis_code(name: &str) -> &'static str {
    match name {
        "Genesis" => "Gen",
        "Exodus" => "Exod",
        "Leviticus" => "Lev",
        "Numbers" => "Num",
        "Deuteronomy" => "Deut",
        "Joshua" => "Josh",
        "Judges" => "Judg",
        "Ruth" => "Ruth",
        "1 Samuel" => "1Sam",
        "2 Samuel" => "2Sam",
        "1 Kings" => "1Kgs",
        "2 Kings" => "2Kgs",
        "1 Chronicles" => "1Chr",
        "2 Chronicles" => "2Chr",
        "Ezra" => "Ezra",
        "Nehemiah" => "Neh",
        "Esther" => "Esth",
        "Job" => "Job",
        "Psalms" => "Ps",
        "Proverbs" => "Prov",
        "Ecclesiastes" => "Eccl",
        "Song of Solomon" => "Song",
        "Isaiah" => "Isa",
        "Jeremiah" => "Jer",
        "Lamentations" => "Lam",
        "Ezekiel" => "Ezek",
        "Daniel" => "Dan",
        "Hosea" => "Hos",
        "Joel" => "Joel",
        "Amos" => "Amos",
        "Obadiah" => "Obad",
        "Jonah" => "Jonah",
        "Micah" => "Mic",
        "Nahum" => "Nah",
        "Habakkuk" => "Hab",
        "Zephaniah" => "Zeph",
        "Haggai" => "Hag",
        "Zechariah" => "Zech",
        "Malachi" => "Mal",
        "Matthew" => "Matt",
        "Mark" => "Mark",
        "Luke" => "Luke",
        "John" => "John",
        "Acts" => "Acts",
        "Romans" => "Rom",
        "1 Corinthians" => "1Cor",
        "2 Corinthians" => "2Cor",
        "Galatians" => "Gal",
        "Ephesians" => "Eph",
        "Philippians" => "Phil",
        "Colossians" => "Col",
        "1 Thessalonians" => "1Thess",
        "2 Thessalonians" => "2Thess",
        "1 Timothy" => "1Tim",
        "2 Timothy" => "2Tim",
        "Titus" => "Titus",
        "Philemon" => "Phlm",
        "Hebrews" => "Heb",
        "James" => "Jas",
        "1 Peter" => "1Pet",
        "2 Peter" => "2Pet",
        "1 John" => "1John",
        "2 John" => "2John",
        "3 John" => "3John",
        "Jude" => "Jude",
        "Revelation" => "Rev",
        // Unreachable for canonical names produced by `normalize_book`.
        _ => "Unknown",
    }
}

fn normalize_key(input: &str) -> String {
    let mut out = String::new();
    for ch in input.chars() {
        if ch.is_ascii_alphanumeric() || ch.is_ascii_whitespace() {
            out.push(ch.to_ascii_lowercase());
        }
    }
    let mut key = out.split_whitespace().collect::<Vec<_>>().join(" ");
    // A leading book number may be written without a space: "1cor" == "1 cor".
    let digits = key.bytes().take_while(|b| b.is_ascii_digit()).count();
    if digits > 0
        && key
            .as_bytes()
            .get(digits)
            .is_some_and(u8::is_ascii_alphabetic)
    {
        key.insert(digits, ' ');
    }
    key
}

pub const BOOKS: &[BookDef] = &[
    BookDef {
        name: "Genesis",
        aliases: &["gen", "ge", "gn"],
    },
    BookDef {
        name: "Exodus",
        aliases: &["ex", "exo", "exod"],
    },
    BookDef {
        name: "Leviticus",
        aliases: &["lev", "le", "lv"],
    },
    BookDef {
        name: "Numbers",
        aliases: &["num", "nu", "nm", "nb"],
    },
    BookDef {
        name: "Deuteronomy",
        aliases: &["deut", "deu", "dt"],
    },
    BookDef {
        name: "Joshua",
        aliases: &["josh", "jos", "js"],
    },
    BookDef {
        name: "Judges",
        aliases: &["judg", "jdg", "jg"],
    },
    BookDef {
        name: "Ruth",
        aliases: &["ruth", "ru"],
    },
    BookDef {
        name: "1 Samuel",
        aliases: &[
            "1 samuel",
            "1 sam",
            "1sa",
            "i samuel",
            "i sam",
            "first samuel",
            "first sam",
        ],
    },
    BookDef {
        name: "2 Samuel",
        aliases: &[
            "2 samuel",
            "2 sam",
            "2sa",
            "ii samuel",
            "ii sam",
            "second samuel",
            "second sam",
        ],
    },
    BookDef {
        name: "1 Kings",
        aliases: &[
            "1 kings",
            "1 kgs",
            "1ki",
            "i kings",
            "first kings",
            "first kgs",
        ],
    },
    BookDef {
        name: "2 Kings",
        aliases: &[
            "2 kings",
            "2 kgs",
            "2ki",
            "ii kings",
            "second kings",
            "second kgs",
        ],
    },
    BookDef {
        name: "1 Chronicles",
        aliases: &[
            "1 chronicles",
            "1 chron",
            "1 chr",
            "1ch",
            "i chronicles",
            "first chronicles",
        ],
    },
    BookDef {
        name: "2 Chronicles",
        aliases: &[
            "2 chronicles",
            "2 chron",
            "2 chr",
            "2ch",
            "ii chronicles",
            "second chronicles",
        ],
    },
    BookDef {
        name: "Ezra",
        aliases: &["ezra", "ezr"],
    },
    BookDef {
        name: "Nehemiah",
        aliases: &["nehemiah", "neh", "ne"],
    },
    BookDef {
        name: "Esther",
        aliases: &["esther", "est", "es"],
    },
    BookDef {
        name: "Job",
        aliases: &["job", "jb"],
    },
    BookDef {
        name: "Psalms",
        aliases: &["psalms", "psalm", "ps", "psa", "pss"],
    },
    BookDef {
        name: "Proverbs",
        aliases: &["proverbs", "prov", "pr", "prv"],
    },
    BookDef {
        name: "Ecclesiastes",
        aliases: &["ecclesiastes", "eccl", "eccles", "ecc", "qoheleth"],
    },
    BookDef {
        name: "Song of Solomon",
        aliases: &[
            "song of solomon",
            "song of songs",
            "song",
            "sos",
            "canticles",
        ],
    },
    BookDef {
        name: "Isaiah",
        aliases: &["isaiah", "isa", "is"],
    },
    BookDef {
        name: "Jeremiah",
        aliases: &["jeremiah", "jer", "je", "jr"],
    },
    BookDef {
        name: "Lamentations",
        aliases: &["lamentations", "lam", "la"],
    },
    BookDef {
        name: "Ezekiel",
        aliases: &["ezekiel", "ezek", "eze", "ezk"],
    },
    BookDef {
        name: "Daniel",
        aliases: &["daniel", "dan", "da", "dn"],
    },
    BookDef {
        name: "Hosea",
        aliases: &["hosea", "hos", "ho"],
    },
    BookDef {
        name: "Joel",
        aliases: &["joel", "jl"],
    },
    BookDef {
        name: "Amos",
        aliases: &["amos", "am"],
    },
    BookDef {
        name: "Obadiah",
        aliases: &["obadiah", "obad", "ob"],
    },
    BookDef {
        name: "Jonah",
        aliases: &["jonah", "jon", "jnh"],
    },
    BookDef {
        name: "Micah",
        aliases: &["micah", "mic", "mc"],
    },
    BookDef {
        name: "Nahum",
        aliases: &["nahum", "nah", "na"],
    },
    BookDef {
        name: "Habakkuk",
        aliases: &["habakkuk", "hab", "hb"],
    },
    BookDef {
        name: "Zephaniah",
        aliases: &["zephaniah", "zeph", "zep", "zp"],
    },
    BookDef {
        name: "Haggai",
        aliases: &["haggai", "hag", "hg"],
    },
    BookDef {
        name: "Zechariah",
        aliases: &["zechariah", "zech", "zec", "zc"],
    },
    BookDef {
        name: "Malachi",
        aliases: &["malachi", "mal", "ml"],
    },
    BookDef {
        name: "Matthew",
        aliases: &["matthew", "matt", "mat", "mt"],
    },
    BookDef {
        name: "Mark",
        aliases: &["mark", "mrk", "mk"],
    },
    BookDef {
        name: "Luke",
        aliases: &["luke", "luk", "lk"],
    },
    BookDef {
        name: "John",
        aliases: &["john", "joh", "jn"],
    },
    BookDef {
        name: "Acts",
        aliases: &["acts", "act", "ac"],
    },
    BookDef {
        name: "Romans",
        aliases: &["romans", "rom", "ro", "rm"],
    },
    BookDef {
        name: "1 Corinthians",
        aliases: &[
            "1 corinthians",
            "1 cor",
            "1co",
            "i corinthians",
            "first corinthians",
        ],
    },
    BookDef {
        name: "2 Corinthians",
        aliases: &[
            "2 corinthians",
            "2 cor",
            "2co",
            "ii corinthians",
            "second corinthians",
        ],
    },
    BookDef {
        name: "Galatians",
        aliases: &["galatians", "gal", "ga"],
    },
    BookDef {
        name: "Ephesians",
        aliases: &["ephesians", "eph", "ep"],
    },
    BookDef {
        name: "Philippians",
        aliases: &["philippians", "phil", "php", "phl"],
    },
    BookDef {
        name: "Colossians",
        aliases: &["colossians", "col", "co"],
    },
    BookDef {
        name: "1 Thessalonians",
        aliases: &[
            "1 thessalonians",
            "1 thess",
            "1th",
            "i thessalonians",
            "first thessalonians",
        ],
    },
    BookDef {
        name: "2 Thessalonians",
        aliases: &[
            "2 thessalonians",
            "2 thess",
            "2th",
            "ii thessalonians",
            "second thessalonians",
        ],
    },
    BookDef {
        name: "1 Timothy",
        aliases: &["1 timothy", "1 tim", "1ti", "i timothy", "first timothy"],
    },
    BookDef {
        name: "2 Timothy",
        aliases: &["2 timothy", "2 tim", "2ti", "ii timothy", "second timothy"],
    },
    BookDef {
        name: "Titus",
        aliases: &["titus", "tit", "ti"],
    },
    BookDef {
        name: "Philemon",
        aliases: &["philemon", "phm", "phile", "pm"],
    },
    BookDef {
        name: "Hebrews",
        aliases: &["hebrews", "heb", "he"],
    },
    BookDef {
        name: "James",
        aliases: &["james", "jas", "jm"],
    },
    BookDef {
        name: "1 Peter",
        aliases: &["1 peter", "1 pet", "1pe", "i peter", "first peter"],
    },
    BookDef {
        name: "2 Peter",
        aliases: &["2 peter", "2 pet", "2pe", "ii peter", "second peter"],
    },
    BookDef {
        name: "1 John",
        aliases: &["1 john", "1 jn", "1jo", "i john", "first john"],
    },
    BookDef {
        name: "2 John",
        aliases: &["2 john", "2 jn", "2jo", "ii john", "second john"],
    },
    BookDef {
        name: "3 John",
        aliases: &["3 john", "3 jn", "3jo", "iii john", "third john"],
    },
    BookDef {
        name: "Jude",
        aliases: &["jude", "jud"],
    },
    BookDef {
        name: "Revelation",
        aliases: &[
            "revelation",
            "revelations",
            "rev",
            "re",
            "revelation of john",
            "apocalypse",
        ],
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_spelling_maps_to_two_books() {
        let mut seen: HashMap<String, &str> = HashMap::new();
        for book in BOOKS {
            for spelling in book_spellings(book) {
                let key = normalize_key(spelling);
                if let Some(other) = seen.insert(key.clone(), book.name) {
                    assert_eq!(other, book.name, "'{}' is ambiguous", key);
                }
            }
        }
    }

    #[test]
    fn suggests_the_book_a_typo_meant() {
        for (input, expected) in [
            ("Jhon", Some("John")),
            ("1 Jhon", Some("1 John")),
            ("Genisis", Some("Genesis")),
            ("Phillipians", Some("Philippians")),
            ("1Corinthans", Some("1 Corinthians")),
            ("Revalation", Some("Revelation")),
            ("4 John", None),
            ("Hezekiah", None),
            ("love", None),
            ("", None),
        ] {
            assert_eq!(suggest_book(input), expected, "{}", input);
        }
    }

    #[test]
    fn osis_codes_round_trip() {
        for book in BOOKS {
            assert_eq!(normalize_book(osis_code(book.name)), Some(book.name));
            assert_eq!(normalize_book(book.name), Some(book.name));
        }
    }

    #[test]
    fn compact_and_spaced_numbered_books() {
        for (input, expected) in [
            ("1Cor", "1 Corinthians"),
            ("1 Co", "1 Corinthians"),
            ("1co", "1 Corinthians"),
            ("1Jn", "1 John"),
            ("3 JOHN", "3 John"),
            ("2Tim", "2 Timothy"),
            ("1Kgs", "1 Kings"),
            ("Esth", "Esther"),
            ("Phlm", "Philemon"),
            ("Ps.", "Psalms"),
            ("Revelations", "Revelation"),
            ("song of songs", "Song of Solomon"),
        ] {
            assert_eq!(normalize_book(input), Some(expected), "{}", input);
        }
        assert_eq!(normalize_book("Hezekiah"), None);
        assert_eq!(normalize_book(""), None);
        assert_eq!(normalize_book("1"), None);
    }
}
