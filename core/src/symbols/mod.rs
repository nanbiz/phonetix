//! What the symbols of a transcription are, and how one is shown.
//!
//! A transcription is a row of sounds a reader can ask about one at a time, so something has
//! to split it into those sounds, say what each is called, and decide how much detail to show.
//! All three were written twice, once for each platform, which is how one sound gets two
//! names. They are here now, and both platforms ask.
//!
//! The table itself is authored in data/ipa-symbols.json and compiled in, so holding it costs
//! no parser and no file.

mod table;

pub use table::Row;

/// What is known about one symbol, after any marks on it have been accounted for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Symbol {
    /// The symbol as it is written, marks included.
    pub token: String,
    pub name: String,
    /// Vowel, consonant, suprasegmental or diacritic.
    pub kind: String,
    /// A word it is heard in, where the table has one.
    pub example: String,
    /// A Commons recording of it, a Wikipedia article, a sagittal section, a Seeing Speech
    /// deep link. Empty where the table has none, because a row that leads nowhere is worse
    /// than no row.
    pub audio: String,
    pub wiki: String,
    pub diagram: String,
    pub seeing: String,
    /// "long" or "short" for a vowel whose length the transcription carries, in a length mark
    /// after it or, in a language that writes none, in which vowel it is; empty where nothing
    /// says, and for every other symbol.
    pub length: String,
}

impl Symbol {
    fn of(token: &str, row: &Row) -> Symbol {
        Symbol {
            token: token.to_string(),
            name: row.name.to_string(),
            kind: row.kind.to_string(),
            example: row.example.to_string(),
            audio: row.audio.to_string(),
            wiki: row.wiki.to_string(),
            diagram: row.diagram.to_string(),
            seeing: row.seeing.to_string(),
            length: String::new(),
        }
    }
}

fn row(token: &str) -> Option<&'static Row> {
    table::SYMBOLS.iter().find(|row| row.token == token)
}

fn diacritic(c: char) -> Option<&'static str> {
    let mut buffer = [0u8; 4];
    let text = c.encode_utf8(&mut buffer);
    table::DIACRITICS
        .iter()
        .find(|(mark, _)| *mark == text)
        .map(|(_, name)| *name)
}

/// Whether a mark is a symbol of its own rather than something hanging off one.
fn standalone(c: char) -> bool {
    let mut buffer = [0u8; 4];
    let text = c.encode_utf8(&mut buffer);
    table::STANDALONE.iter().any(|mark| *mark == text)
}

fn combining(c: char) -> bool {
    matches!(c as u32, 0x0300..=0x036F)
}

fn modifier(c: char) -> bool {
    matches!(c as u32, 0x02B0..=0x02FF)
}

fn tie(c: char) -> bool {
    c as u32 == 0x0361 || c as u32 == 0x035C
}

/// Split a transcription into the symbols a reader can ask about.
///
/// A base letter takes whatever hangs off it: the marks are not separate sounds, and offering
/// a reader a tap on a mark rather than on a sound is offering them nothing. A tie bar takes
/// the letter after it too, because an affricate is one sound written with two letters.
/// Stress and length stand alone, since those are what they are.
pub fn tokenize(ipa: &str) -> Vec<String> {
    let chars: Vec<char> = ipa.chars().collect();
    let mut out = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        let mut token = String::new();
        token.push(chars[at]);
        at += 1;
        while at < chars.len() {
            let c = chars[at];
            if combining(c) || (modifier(c) && !standalone(c)) {
                token.push(c);
                at += 1;
                if tie(c) && at < chars.len() {
                    token.push(chars[at]);
                    at += 1;
                }
            } else {
                break;
            }
        }
        out.push(token);
    }
    out
}

/// What one symbol is, marks and all.
///
/// A symbol the table holds answers directly. One with marks on it is described rather than
/// looked up: listing every combination would be hopeless, and describing "kʰ" by its first
/// letter presents an aspirated sound as the plain one.
pub fn describe(token: &str) -> Option<Symbol> {
    if let Some(found) = row(token) {
        return Some(Symbol::of(token, found));
    }

    // A vowel with a mark may arrive as one code point, which no table of base sounds can
    // hold; taking it apart separates the sound from the mark on it.
    let mut marks: Vec<&str> = Vec::new();
    let mut base = String::new();
    for c in decomposed(token) {
        match diacritic(c) {
            Some(name) => {
                if !marks.contains(&name) {
                    marks.push(name)
                }
            }
            None => base.push(c),
        }
    }
    let found = row(&recomposed(&base))?;
    if marks.is_empty() {
        return Some(Symbol::of(token, found));
    }

    // A voicing mark replaces the sound's own voicing rather than adding to it: z̥ is
    // voiceless, not "voiceless voiced".
    let mut name = found.name.to_string();
    if marks.contains(&"voiceless") || marks.contains(&"voiced") {
        for lead in ["voiceless ", "voiced "] {
            if let Some(rest) = name.strip_prefix(lead) {
                name = rest.to_string();
                break;
            }
        }
    }
    let said = marks.join(", ");
    Some(Symbol {
        token: token.to_string(),
        name: format!("{said} {name}"),
        // The example belongs to the plain sound, and the mark is what makes this symbol
        // different from it, so the mark is named rather than exemplified.
        example: if found.example.is_empty() {
            String::new()
        } else {
            format!("{} ({said})", found.example)
        },
        ..Symbol::of(token, found)
    })
}

/// Every symbol of a transcription that the table can say something about.
pub fn explain(ipa: &str) -> Vec<Symbol> {
    // Every symbol, described or not: a card draws the transcription out of these, and one
    // left out because the table had no row for it - "a͡ʊ" in "aufgrund" - took its sound out
    // of the word, which then read /fˈɡrʊnt/.
    tokenize(ipa)
        .iter()
        .map(|t| {
            describe(t)
                .or_else(|| joined(t))
                .unwrap_or_else(|| unknown(t))
        })
        .collect()
}

/// Every symbol of a transcription in [lang], with how long each of its vowels is.
///
/// A length mark after a vowel says it is long, in any language. Where none follows, some
/// languages say it in the vowel instead: American English writes /ʃut/ for shoot and /fʊt/
/// for foot, the first long and the second short, and a reader shown both with no mark had no
/// way to tell. A vowel that glides into another is part of a diphthong, whose length is the
/// pair's, and is left unsaid.
pub fn explain_in(ipa: &str, lang: &str) -> Vec<Symbol> {
    with_lengths(explain(ipa), lang)
}

/// [symbols], a transcription in [lang] already explained, with how long each vowel is: see
/// [explain_in].
pub fn with_lengths(mut symbols: Vec<Symbol>, lang: &str) -> Vec<Symbol> {
    let lang = lang.split(['-', '_']).next().unwrap_or("");
    let vowel = |symbol: Option<&Symbol>| symbol.is_some_and(|it| it.kind == "vowel");
    for at in 0..symbols.len() {
        if symbols[at].kind != "vowel" {
            continue;
        }
        let next = symbols.get(at + 1);
        let length = if next.is_some_and(|it| it.token == "ː") {
            "long"
        } else if vowel(next) || (at > 0 && vowel(symbols.get(at - 1))) {
            ""
        } else {
            let base: String = symbols[at]
                .token
                .chars()
                .filter(|c| !combining(*c) && !modifier(*c))
                .collect();
            table::LENGTHS
                .iter()
                .find(|(of, sound, _)| *of == lang && *sound == base)
                .map_or("", |(_, _, long)| if *long { "long" } else { "short" })
        };
        symbols[at].length = length.to_string();
        // And in its name, as the alphabet's own descriptions put it, "long close back rounded
        // vowel": the name is what a card shows of a sound.
        if !length.is_empty() && !symbols[at].name.is_empty() {
            symbols[at].name = format!("{length} {}", symbols[at].name);
        }
    }
    symbols
}

/// Two sounds a tie holds together, where the table names each but not the pair: a diphthong
/// written "a͡ʊ" is the one sound gliding into the other.
fn joined(token: &str) -> Option<Symbol> {
    let parts: Vec<String> = token.split(tie).map(str::to_string).collect();
    if parts.len() < 2 {
        return None;
    }
    let described: Vec<Symbol> = parts
        .iter()
        .map(|part| describe(part))
        .collect::<Option<_>>()?;
    let kind = described[0].kind.clone();
    Some(Symbol {
        token: token.to_string(),
        name: described
            .iter()
            .map(|it| it.name.as_str())
            .collect::<Vec<_>>()
            .join(kind_joint(&kind)),
        kind,
        example: String::new(),
        audio: String::new(),
        wiki: String::new(),
        diagram: String::new(),
        seeing: String::new(),
        length: String::new(),
    })
}

/// How the names of two tied sounds are joined.
fn kind_joint(kind: &str) -> &'static str {
    if kind == "vowel" {
        " gliding into "
    } else {
        " joined to "
    }
}

/// A symbol nothing here can name, kept so the transcription is whole.
fn unknown(token: &str) -> Symbol {
    Symbol {
        token: token.to_string(),
        name: String::new(),
        kind: String::new(),
        example: String::new(),
        audio: String::new(),
        wiki: String::new(),
        diagram: String::new(),
        seeing: String::new(),
        length: String::new(),
    }
}

/// The article on one term of a description, where Wikipedia has one.
///
/// A description stacks independent facts, so each term is linked on its own rather than the
/// whole phrase pointing at one of them.
pub fn term(word: &str) -> Option<&'static str> {
    let lower = word.to_lowercase();
    table::TERMS
        .iter()
        .find(|(term, _)| *term == lower)
        .map(|(_, article)| *article)
}

/// Marks that say how a sound is coloured rather than which sound it is.
///
/// "cause" is /kɔːz/ broadly and [kʰoːz̥] narrowly; dropping these turns the second back into
/// the first. Length, nasalisation and syllabicity are not here: they change the sound rather
/// than its shade.
fn narrow_detail(c: char) -> bool {
    matches!(
        c as u32,
        0x02B0
            | 0x02B1
            | 0x0325
            | 0x032C
            | 0x031D
            | 0x031E
            | 0x031F
            | 0x0320
            | 0x032A
            | 0x033A
            | 0x033B
            | 0x030A
            | 0x0308
            | 0x031A
            | 0x02DE
            | 0x02E0
            | 0x0334
            | 0x0318
            | 0x0319
            | 0x0339
            | 0x031C
    )
}

/// Whether [narrow] is [broad] written in more detail: once every mark that shades a sound,
/// every length and stress mark and every break is set aside, the same consonants in the same
/// order and as many vowels, each of which a narrow transcription may write more exactly.
/// "cause" /kɔːz/ is narrowed by [kʰo̞ːz̥], its vowel written closer; "ranked" /ɹæŋkt/ is not by
/// [ɹeɪŋkt], whose one vowel is two, another accent's, the dictionary's own transcription of a
/// speaker of it.
pub fn narrows(broad: &str, narrow: &str) -> bool {
    fn letters(text: &str) -> String {
        decomposed(text)
            .into_iter()
            .filter(|c| {
                let code = *c as u32;
                // Combining marks and the modifier letters (ʰ ʷ ʲ ː ˈ), and what breaks a
                // transcription up rather than saying a sound.
                !(0x0300..=0x036F).contains(&code)
                    && !(0x02B0..=0x02FF).contains(&code)
                    && !matches!(c, '.' | ' ' | '‿' | '(' | ')' | '-')
            })
            .flat_map(char::to_lowercase)
            .collect()
    }
    const VOWELS: &str = "iyɨʉɯuɪʏʊeøɘɵɤoəɛœɜɞʌɔæɐaɶɑɒɚɝᵻᵿ";
    let shape = |text: &str| -> (String, usize) {
        let letters = letters(text);
        let vowels = letters.chars().filter(|c| VOWELS.contains(*c)).count();
        (
            letters.chars().filter(|c| !VOWELS.contains(*c)).collect(),
            vowels,
        )
    };
    let (broad, narrow) = (shape(broad), shape(narrow));
    broad.1 > 0 && broad == narrow
}

/// How a transcription is shown, given what the reader asked for.
///
/// The card always shows the full form; this is for the line over a word, where a syllable
/// break says nothing a reader cannot see and a length mark in brackets says the vowel may be
/// held or not, which is a fact about the word rather than about this reading of it.
/// Whether two transcriptions are of the same sounds, allowing for how they were written.
///
/// Two tables built from the same dump still write a word differently: one marks stress and
/// the other does not, one separates syllables with a dot, one writes length and one leaves it
/// off. What is being asked here is whether they describe the same word, which is a question
/// about the sounds and not about the notation.
pub fn same_sound(one: &str, other: &str) -> bool {
    fn bare(text: &str) -> String {
        text.chars()
            .filter(|c| {
                !matches!(
                    c,
                    'ˈ' | 'ˌ' | '.' | 'ː' | 'ˑ' | ' ' | '\'' | '/' | '[' | ']'
                )
            })
            .flat_map(|c| c.to_lowercase())
            .collect()
    }
    let (one, other) = (bare(one), bare(other));
    !one.is_empty() && one == other
}

/// How loud a consonant is, for telling where the syllable after it begins; none for anything
/// that is not a consonant.
fn sonority(c: char) -> Option<u8> {
    match c {
        'p' | 'b' | 't' | 'd' | 'k' | 'ɡ' | 'g' | 'c' | 'ɟ' | 'q' | 'ʔ' | 'ʈ' | 'ɖ' => Some(1),
        'f' | 'v' | 's' | 'z' | 'ʃ' | 'ʒ' | 'θ' | 'ð' | 'x' | 'ɣ' | 'h' | 'ç' | 'β' | 'χ' | 'ʁ'
        | 'ɸ' | 'ħ' | 'ʕ' | 'ʂ' | 'ʐ' | 'ɕ' | 'ʑ' => Some(2),
        'm' | 'n' | 'ŋ' | 'ɲ' | 'ɱ' | 'ɴ' | 'ɳ' => Some(3),
        'l' | 'r' | 'ɾ' | 'ɹ' | 'ʎ' | 'ɫ' | 'ʀ' | 'ʟ' | 'ɻ' | 'ɽ' | 'ɭ' => Some(4),
        'j' | 'w' | 'ɥ' | 'ʋ' | 'ɰ' => Some(5),
        _ => None,
    }
}

/// A transcription a voice produced, with its stress marks where a transcription has them.
///
/// The synthesiser puts the mark straight before the stressed vowel, "saljˈo" and "kˈore", and a
/// dictionary and a reader of IPA have it where the syllable starts, "saˈljo" and "ˈkore". All
/// the consonants at the start of a word begin its first syllable; inside a word a syllable
/// takes those that get louder towards its vowel.
pub fn stress_at_syllable(ipa: &str) -> String {
    let mut out = String::with_capacity(ipa.len());
    for (at, word) in ipa.split(' ').enumerate() {
        if at > 0 {
            out.push(' ');
        }
        let mut tokens = tokenize(word);
        for mark in 0..tokens.len() {
            let is_mark = matches!(tokens[mark].as_str(), "ˈ" | "ˌ");
            let before_vowel = tokens
                .get(mark + 1)
                .is_some_and(|next| next.chars().next().is_some_and(|c| sonority(c).is_none()));
            if !is_mark || !before_vowel {
                continue;
            }
            let loudness = |token: &String| token.chars().next().and_then(sonority);
            let mut first = mark;
            while first > 0 && loudness(&tokens[first - 1]).is_some() {
                first -= 1;
            }
            if first > 0 {
                let run = &tokens[first..mark];
                let mut from = run.len();
                while from > 0
                    && (from == run.len() || loudness(&run[from - 1]) < loudness(&run[from]))
                {
                    from -= 1;
                }
                first += from;
            }
            let stress = tokens.remove(mark);
            tokens.insert(first, stress);
        }
        out.push_str(&tokens.concat());
    }
    out
}

pub fn display(ipa: &str, narrow: bool) -> String {
    let mut out = String::with_capacity(ipa.len());
    let chars: Vec<char> = ipa.chars().collect();
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        // "(ː)" keeps the length and loses the brackets.
        if c == '('
            && at + 2 < chars.len()
            && (chars[at + 1] == 'ː' || chars[at + 1] == 'ˑ')
            && chars[at + 2] == ')'
        {
            out.push(chars[at + 1]);
            at += 3;
            continue;
        }
        at += 1;
        if c == '.' {
            continue;
        }
        if !narrow && narrow_detail(c) {
            continue;
        }
        out.push(c);
    }
    out
}

/// A string taken apart into base characters and marks, the way Unicode composes them.
fn decomposed(text: &str) -> Vec<char> {
    let mut out = Vec::new();
    for c in text.chars() {
        match precomposed(c) {
            Some((base, mark)) => {
                out.push(base);
                out.push(mark);
            }
            None => out.push(c),
        }
    }
    out
}

/// The few precomposed vowels a transcription actually carries, as their parts.
///
/// The whole of Unicode's decomposition is a table nobody here needs: what arrives in a
/// transcription is a vowel with a tilde, an acute or a diaeresis on it.
fn precomposed(c: char) -> Option<(char, char)> {
    let (base, mark) = match c {
        'ã' => ('a', '\u{0303}'),
        'ẽ' => ('e', '\u{0303}'),
        'ĩ' => ('i', '\u{0303}'),
        'õ' => ('o', '\u{0303}'),
        'ũ' => ('u', '\u{0303}'),
        'ñ' => ('n', '\u{0303}'),
        'ä' => ('a', '\u{0308}'),
        'ë' => ('e', '\u{0308}'),
        'ï' => ('i', '\u{0308}'),
        'ö' => ('o', '\u{0308}'),
        'ü' => ('u', '\u{0308}'),
        _ => return None,
    };
    Some((base, mark))
}

/// The base of a decomposition put back together, for looking it up in the table.
fn recomposed(base: &str) -> String {
    base.to_string()
}

#[cfg(test)]
mod tests {
    /// A narrow transcription writes the same word in more detail; one with other sounds is
    /// another accent's.
    #[test]
    fn a_narrow_transcription_is_the_broad_one_in_more_detail() {
        assert!(
            super::narrows("kɔːz", "kʰo̞ːz̥"),
            "cause, its vowel written closer"
        );
        assert!(super::narrows("ˈɹæŋk", "ˈɹʷæŋk"), "rank, its r rounded");
        assert!(super::narrows("ˈtɛpɪç", "ˈtʰɛ.pʰɪç"), "Teppich, aspirated");
        assert!(
            super::narrows("ˈtɹænˌskɹɪpt", "ˈtɹ̝̊ʷænˌskɹʷɪpt"),
            "transcript"
        );
        assert!(
            !super::narrows("ɹæŋkt", "ɹeɪŋkt"),
            "ranked: another accent's vowel"
        );
        assert!(
            !super::narrows("ˈwɔːtə", "ˈwɔɾɚ"),
            "water: another accent's t and r"
        );
    }

    use super::*;

    #[test]
    fn a_transcription_is_its_sounds() {
        assert_eq!(tokenize("kæt"), ["k", "æ", "t"]);
    }

    #[test]
    fn every_sound_is_kept_whether_or_not_it_is_named() {
        for ipa in ["a͡ʊfˈɡrʊnt", "ˈhaɪ̯mtiːɐ̯", "t͡ʃa", "x☺y"] {
            let back: String = explain(ipa)
                .into_iter()
                .map(|symbol| symbol.token)
                .collect();
            assert_eq!(back, ipa);
        }
        let diphthong = &explain("a͡ʊf")[0];
        assert_eq!(diphthong.kind, "vowel");
        assert!(
            diphthong.name.contains(" gliding into "),
            "{}",
            diphthong.name
        );
    }

    #[test]
    fn an_affricate_is_one_sound() {
        assert_eq!(tokenize("t͡ʃiz"), ["t͡ʃ", "i", "z"]);
    }

    #[test]
    fn a_voices_stress_mark_goes_where_the_syllable_starts() {
        for (voice, written) in [
            ("saljˈo", "saˈljo"),
            ("kˈore", "ˈkore"),
            ("deskˈansa", "desˈkansa"),
            ("stɹˈiːt", "ˈstɹiːt"),
            ("hɛlˈoʊ", "hɛˈloʊ"),
            ("ˈabɾe", "ˈabɾe"),
            ("aˈeɾo", "aˈeɾo"),
            ("ˈpe.ɾo", "ˈpe.ɾo"),
            ("ˈel pˈoɾ", "ˈel ˈpoɾ"),
        ] {
            assert_eq!(stress_at_syllable(voice), written);
        }
    }

    #[test]
    fn a_vowel_says_how_long_it_is_where_the_transcription_does() {
        let lengths = |ipa: &str, lang: &str| -> Vec<(String, String)> {
            explain_in(ipa, lang)
                .into_iter()
                .filter(|it| it.kind == "vowel")
                .map(|it| (it.token, it.length))
                .collect()
        };
        let pair = |token: &str, length: &str| (token.to_string(), length.to_string());
        // American English writes no length mark: the vowel says it.
        assert_eq!(lengths("ʃut", "en"), vec![pair("u", "long")]);
        assert_eq!(lengths("fʊt", "en-US"), vec![pair("ʊ", "short")]);
        // A mark says it in every language, the mark's own.
        assert_eq!(lengths("ʃuːt", "en"), vec![pair("u", "long")]);
        assert_eq!(lengths("ˈʃtaːt", "de"), vec![pair("a", "long")]);
        // A language with no table says nothing it does not know.
        assert_eq!(lengths("ˈkasa", "es"), vec![pair("a", ""), pair("a", "")]);
        // A diphthong's halves are the pair, not two vowels.
        assert_eq!(lengths("ɡoʊ", "en"), vec![pair("o", ""), pair("ʊ", "")]);
        // Said in its name, which is what a card shows.
        assert_eq!(
            explain_in("ʃut", "en")[1].name,
            "long close back rounded vowel"
        );
        assert_eq!(
            explain_in("fʊt", "en")[1].name,
            "short near-close back rounded vowel"
        );
    }

    #[test]
    fn stress_and_length_stand_alone() {
        assert_eq!(tokenize("ˈhɛloʊ"), ["ˈ", "h", "ɛ", "l", "o", "ʊ"]);
        assert_eq!(tokenize("aː"), ["a", "ː"]);
    }

    #[test]
    fn a_mark_belongs_to_the_sound_it_is_on() {
        assert_eq!(tokenize("kʰæt"), ["kʰ", "æ", "t"]);
        assert_eq!(tokenize("n̩"), ["n̩"]);
    }

    #[test]
    fn a_symbol_the_table_holds_is_named() {
        let found = describe("p").expect("p is in the table");
        assert_eq!(found.name, "voiceless bilabial plosive");
        assert_eq!(found.kind, "consonant");
        assert!(!found.wiki.is_empty());
    }

    #[test]
    fn a_marked_symbol_is_described_rather_than_looked_up() {
        let found = describe("kʰ").expect("k is in the table");
        assert_eq!(found.name, "aspirated voiceless velar plosive");
    }

    #[test]
    fn a_voicing_mark_replaces_the_sounds_own() {
        let found = describe("z̥").expect("z is in the table");
        assert_eq!(found.name, "voiceless alveolar fricative");
    }

    #[test]
    fn a_symbol_nothing_knows_about_is_nothing() {
        assert!(describe("§").is_none());
    }

    #[test]
    fn the_broad_form_drops_what_only_colours_a_sound() {
        assert_eq!(display("kʰoːz̥", false), "koːz");
        assert_eq!(display("kʰoːz̥", true), "kʰoːz̥");
    }

    #[test]
    fn running_text_loses_the_notation_that_is_not_a_sound() {
        assert_eq!(display("ˈtuː(ː)l.tɪp", false), "ˈtuːːltɪp");
    }

    #[test]
    fn every_term_of_a_name_can_be_read_about() {
        assert!(term("plosive").is_some());
        assert!(term("Plosive").is_some());
    }
}
