//! What a word means, decided once.
//!
//! One value per word, produced here and used by the inline layer, the card, the lens and the
//! audio, so those four cannot disagree. The cascade is first hit wins: a spelling that is a
//! lemma answers as one, a spelling that is a form answers through its lemma, a language read
//! in itself answers with its own definitions, and everything that gets no further is handed
//! back as a miss for the host's engines with the state that says why.
//!
//! What is not decided here is anything a guess would decide. Where a gloss reaches two words
//! of the target equally well the answer is the ambiguity itself, because a wrong word wearing
//! a dictionary's authority is worse than an obvious guess, and the card has a state for it.

use lexpack::{Entry, Pack};

use crate::answer::{AnswerState, Lang, Provenance};

/// What the core knows about one word.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    pub state: AnswerState,
    /// What the reader tapped, as it is written on the page.
    pub spelling: String,
    /// The dictionary form it belongs to, where that is a different word.
    pub lemma: Option<String>,
    /// What form the spelling is, where the dump named it: "plural", "past participle".
    ///
    /// The lemma alone does not say. A reader who met "ging" is owed that it is the past of
    /// "gehen" rather than being handed the two words and left to work out the relation.
    pub form: Option<String>,
    pub pos: Option<String>,
    /// How it is said, as the pack records it.
    pub ipa: Vec<String>,
    /// The narrow transcription of the first of those, where the dictionary gives one that
    /// differs: what a reader who asked for narrow transcriptions is shown.
    pub narrow: Option<String>,
    /// The first transcription, symbol by symbol, so a card can offer each sound on its own
    /// without a table of its own to look them up in.
    pub symbols: Vec<crate::symbols::Symbol>,
    /// The answer in the reader's own language, best first. More than one means the join was
    /// ambiguous and the card says so rather than choosing.
    pub says: Vec<String>,
    /// What the word means, in English, which is the anchor the card shows when the join is
    /// ambiguous or absent.
    pub glosses: Vec<String>,
    /// What the dump marks each of those senses as, in the same order: "colloquial",
    /// "archaic", "Latin America". A sense a reader would not use is worth knowing about
    /// before they use it, and the pack has carried these all along with nothing reading them.
    pub marks: Vec<Vec<String>>,
    /// Each word this spelling is, where it is more than one. "book" is a noun and a verb, and
    /// which of them a reader met is theirs to say: the card offers the readings and the
    /// cascade does not choose.
    pub readings: Vec<Reading>,
    /// The applying sense's example, where the dump had one. One line of the word in use is
    /// worth more than a second gloss, and a made-up sentence would be worth less than
    /// nothing, so this is empty rather than invented.
    pub example: Option<String>,
    /// Every sense's example, where the dictionary keeps one, in the order of the glosses: a
    /// word's full entry shows each sense with its own.
    pub examples: Vec<Option<String>>,
    pub provenance: Option<Provenance>,
    pub source: Lang,
    pub target: Lang,
    /// Which form of its lemma the spelling is, by grammatical category, with the meaning said
    /// in that form and the word in every other value of each category: see [crate::paradigm].
    pub paradigm: Option<crate::paradigm::Form>,
    /// The accent the first transcription is said in: the reader's where its own pack holds
    /// the word, the dictionary labels a reading with it, or a rule shifts every word into it;
    /// otherwise whichever accent the dictionary labels the reading shown with. Nothing where
    /// nobody labelled it, which a card names by its language alone rather than claim an
    /// accent for it.
    pub said_in: Option<String>,
    /// The word this spelling is another way of writing, where it is only that: "popup" is
    /// pop-up written without its hyphen, which is no form of it a grammar names.
    pub spelling_of: Option<String>,
    /// The labels the dictionary gives each transcription, in the order of [ipa]: an accent
    /// with how good a name for it the label was (`en-gb:0`), or `?` for one not offered.
    pub ipa_said_in: Vec<Vec<String>>,
    /// The words of an expression read as one, each with what it is on its own: "me gusta" is
    /// "me", to me, and "gusta", it pleases. Empty for a single word.
    pub parts: Vec<(String, String)>,
    /// What the word is, in the reader's language, as their own Wiktionary describes it, where
    /// that says more than the word it answers with: "barco" is "Schiff", a "großes, bauchiges
    /// Wasserfahrzeug".
    pub described: Option<String>,
}

/// One of the words a spelling is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading {
    pub pos: Option<String>,
    pub ipa: Vec<String>,
    /// What this reading answers with, in the reader's language where the join reached one.
    pub says: Vec<String>,
    /// And in English, which is what a reader is left with when it did not.
    pub glosses: Vec<String>,
    /// What the dictionary marks each sense as, in the order of the glosses.
    pub marks: Vec<Vec<String>>,
    /// Each sense's example, where the dictionary keeps one, in the order of the glosses.
    pub examples: Vec<Option<String>>,
    /// What it is, in the reader's language, as [Answer::described].
    pub described: Option<String>,
}

impl Answer {
    fn nothing(state: AnswerState, spelling: &str, source: &Lang, target: &Lang) -> Answer {
        Answer {
            state,
            spelling: spelling.to_string(),
            lemma: None,
            form: None,
            pos: None,
            ipa: Vec::new(),
            narrow: None,
            symbols: Vec::new(),
            says: Vec::new(),
            glosses: Vec::new(),
            marks: Vec::new(),
            readings: Vec::new(),
            example: None,
            examples: Vec::new(),
            provenance: None,
            source: source.clone(),
            target: target.clone(),
            paradigm: None,
            said_in: None,
            spelling_of: None,
            ipa_said_in: Vec::new(),
            parts: Vec::new(),
            described: None,
        }
    }
}

/// The packs a lookup may use. Either may be missing, and which is missing decides the state.
#[derive(Clone, Copy)]
pub struct Open<'a, D: AsRef<[u8]>> {
    /// The language being read.
    pub source: Option<&'a Pack<D>>,
    /// The reader's own language. The same pack as the source when a language is read in
    /// itself, and absent when the reader's language is English, which needs no join.
    pub target: Option<&'a Pack<D>>,
    /// Whether a pronunciation pack is open for the source, which is what separates "no
    /// dictionary yet" from "nothing at all".
    pub ipa_only: bool,
    /// The accent the reader asked to hear the language in, as a code. Empty for the standard.
    pub accent: &'a str,
    /// That accent's own pack, where it has one. A few thousand words a dictionary tagged for
    /// one country, which is the half of an accent that no rule can produce.
    pub accent_pack: Option<&'a Pack<D>>,
    /// What the translator made of the sentence this word is in, where the host had it
    /// translated. The strongest signal there is about which word a spelling is: the engine
    /// read the whole sentence to produce it, which is context no table has.
    pub said: Option<&'a str>,
    /// The trained classifier for this language, where the host has one open.
    ///
    /// It outranks the neighbour rule, because it was trained on how the word is really used
    /// and the rule is a generalisation about parts of speech. Where it says nothing, the rule
    /// still has its say.
    pub classifier: Option<&'a crate::homographs::Classifier>,
    /// Every pack the host holds, by language, for a line in another language than the one
    /// the screen is read in: an English notice on a German page is looked up in English.
    pub others: Option<&'a std::collections::HashMap<String, Pack<D>>>,
    /// What the language's words mean in that language, from the Wiktionary written in it,
    /// where the host holds it (packbuild define, "def-<language>"): a word read in its own
    /// language is defined in it, where its English glosses would be a translation.
    pub defines: Option<&'a Pack<D>>,
    /// What the language's words are in the reader's language, from the Wiktionary written in
    /// the reader's language, where the host holds it (packbuild define, "<language>-in-<the
    /// reader's>"): words people who speak both wrote down, where going through the English
    /// glosses made "hacer", "to do", the German "ja".
    pub in_reader: Option<&'a Pack<D>>,
}

impl<'a, D: AsRef<[u8]>> Open<'a, D> {
    /// The same packs, read as [lang] where it is not the language they were opened for and
    /// the host holds a pack for it.
    ///
    /// [accent] is the accent the reader reads that language in, which a line in it is read in
    /// too: a Portuguese quotation on an English page is read the way the reader reads
    /// Portuguese, not in no accent at all, which is a mix of them.
    pub fn reading<'b>(&self, lang: &str, source: &str, accent: &'b str) -> Open<'b, D>
    where
        'a: 'b,
    {
        match self.others.and_then(|all| all.get(lang)) {
            Some(pack) if lang != source => Open {
                source: Some(pack),
                accent,
                accent_pack: self
                    .others
                    .filter(|_| !accent.is_empty() && accent != lang)
                    .and_then(|all| all.get(accent)),
                classifier: None,
                ..*self
            },
            _ => Open { ..*self },
        }
    }
}

impl<D: AsRef<[u8]>> Default for Open<'_, D> {
    fn default() -> Self {
        Open {
            source: None,
            target: None,
            ipa_only: false,
            accent: "",
            accent_pack: None,
            said: None,
            classifier: None,
            others: None,
            defines: None,
            in_reader: None,
        }
    }
}

/// Several words a reader selected, answered as one.
///
/// A phrase is not a word and no dictionary holds it, so what answers it is always the host's
/// engine and the answer is always a guess. It is built here rather than by either host so
/// that a phrase card and a word card are the same shape, made in the same place, and neither
/// platform can invent an answer of its own.
///
/// There is no transcription: a machine reading a whole clause aloud says nothing a reader
/// asked for, and the card has no row for it.
pub fn phrase(text: &str, said: &str, source: &Lang, target: &Lang) -> Answer {
    let mut answer = Answer::nothing(AnswerState::Phrase, text, source, target);
    if !said.is_empty() {
        answer.says = vec![said.to_string()];
        answer.provenance = Some(Provenance::Guess {
            engine: "bergamot".to_string(),
        });
    }
    answer
}

/// A spelling as the page wrote it, or failing that as the language writes it.
///
/// A page capitalises for its own reasons: the first word of a sentence, every word of a
/// heading, a list of settings written in title case. The dump keys a word the way the
/// language spells it, so "Search" at the top of a screen is not in it and "search" is - and a
/// reader looking at a real app's screen, where most text is a label or a heading, saw nearly
/// nothing answered.
///
/// As written first, because case is not always the page's doing: German capitalises every
/// noun, so "Bank" and "bank" are two different words and the pack holds both.
fn lookup_either_case<D: AsRef<[u8]>>(pack: &Pack<D>, spelling: &str) -> Vec<Entry> {
    // Written all in capitals, as a heading or a title is: the word as it is written in a
    // sentence, after one only ever written so ("NASA"). "SPANISH" looked up in small letters
    // alone was the printing process "spanish", never the language.
    let letters: Vec<char> = spelling.chars().filter(|c| c.is_alphabetic()).collect();
    if letters.len() > 1 && letters.iter().all(|c| c.is_uppercase()) {
        let mut chars = spelling.chars();
        let title: String = chars
            .next()
            .into_iter()
            .chain(chars.flat_map(char::to_lowercase))
            .collect();
        let mut all: Vec<Entry> = pack
            .lookup(spelling)
            .into_iter()
            .filter(|entry| entry.lemma == spelling)
            .collect();
        for entry in lookup_either_case(pack, &title) {
            if !all.contains(&entry) {
                all.push(entry);
            }
        }
        return all;
    }
    let found = pack.lookup(spelling);
    let lowered = spelling.to_lowercase();
    if lowered == spelling {
        return found;
    }
    // Capitalised, so possibly only because it starts a sentence. The word written in small
    // letters is looked up as well and comes before a name that happens to be spelled the
    // same: "Le" at the start of a French sentence is the article, not the surname. A word
    // that is only ever capitalised - a German noun - has no small-letter entry to compete.
    let small = pack.lookup(&lowered);
    if small.is_empty() || keeps_its_capital(pack.lang(), &found, &small) {
        return found;
    }
    let (names, words): (Vec<Entry>, Vec<Entry>) =
        found.into_iter().partition(|entry| entry.pos == "name");
    words.into_iter().chain(small).chain(names).collect()
}

/// Whether a language writes every noun with a capital, so that a capital in it is a word of
/// its own rather than the page's: German "Morgen", "morning", is not "morgen", "tomorrow".
pub fn capitalises_nouns(lang: &str) -> bool {
    matches!(lang, "de" | "lb")
}

/// Whether a capitalised word is that word and not the small one the capital may be the page's
/// on: where it is met more often with its capital than without, in a language that capitalises
/// nothing for its kind. English "I" is, and the small "i" - a letter, a dialect's "in", said
/// /ə/ - is not the word a capital I is on any line. Most capitalised words are the other way
/// round, "Le" and "le", and those the small spelling is read for wherever the capital may be
/// the page's. In German a capital makes a noun, which is commoner than the word it shares a
/// spelling with however the sentence uses it, so there the small word is read as before.
pub fn keeps_its_capital(lang: &str, capital: &[Entry], small: &[Entry]) -> bool {
    let often = |entries: &[Entry]| entries.iter().filter_map(how_often).max().unwrap_or(0);
    !capitalises_nouns(lang) && often(capital) > often(small)
}

/// Where an entry stands among the ones a spelling reaches: the word itself, then what it is
/// an inflection of, then entries that are only notes pointing elsewhere. Among equals a
/// contraction first: a spelling the dictionary files as one is that contraction on nearly
/// every line, and the other words of grammar filed under it are uses of it, Italian "al",
/// "with (an ingredient)", is "al pomodoro", and was "con" for every "al" on a page.
fn rank_of(entry: &Entry, spelling: &str, lang: &str) -> u8 {
    let contraction = entry.pos == "contraction"
        && entry
            .senses
            .first()
            .is_some_and(|sense| crate::annotate::contracted(&sense.gloss).is_some());
    rank_among(entry, spelling, lang) * 2 + u8::from(!contraction)
}

/// Whether a reading is a contraction its note names the words of, which a card draws part
/// by part: Italian "al" is "a + il". Not English "a", "going to", a contraction of nothing.
fn names_its_parts(answer: &Answer) -> bool {
    answer.pos.as_deref() == Some("contraction")
        && answer
            .glosses
            .first()
            .is_some_and(|gloss| crate::annotate::contracted(gloss).is_some())
}

fn rank_among(entry: &Entry, spelling: &str, lang: &str) -> u8 {
    // "form-of" for an inflection, "alt-of" for a spelling of another word: either way the
    // sense is a pointer, not a meaning.
    // Not one that goes on to say what it means: "people" is filed as "plural of person: a
    // body of persons considered generally", and read as a pointer it ranked below the verb
    // "to people", so every people on a page was "poblarse".
    let pointing = |sense: &lexpack::Sense| {
        // Nor one that says in quotation marks what it means: "neuter singular of este
        // (“this”)".
        let defines = sense
            .gloss
            .split_once(": ")
            .is_some_and(|(_, then)| then.split_whitespace().count() > 3)
            || sense.gloss.contains('“');
        !defines
            && sense
                .marks
                .iter()
                .any(|mark| mark == "form-of" || mark == "alt-of")
    };
    let kind = by_kind(&entry.pos);
    // A letter of the alphabet is an entry under every one-letter spelling and under its
    // plural - "es" is the plural of "e" - and a mark like "è" has an entry explaining the
    // accent. Neither is ever the word a reader was reading.
    let about_itself = matches!(entry.pos.as_str(), "character" | "letter" | "symbol")
        || (!entry.senses.is_empty()
            && entry
                .senses
                .iter()
                .all(|sense| names_a_letter(&sense.gloss)));
    if about_itself {
        return 40;
    }
    // An entry that only points at another word says less than the word it points at - except
    // for the words that hold a sentence together, which the dictionary files as forms of each
    // other: German "das" is "neuter singular of der: the", Portuguese "pelo" is "por + o". Those
    // are still the words a reader meets on every line.
    // One that is only another spelling of a word below one that is a word's inflection: "hay"
    // is the present of "haber" on every page and "ahí" written as some speakers say it.
    if kind != 0 && !entry.senses.is_empty() && entry.senses.iter().all(pointing) {
        let only_spelling = entry
            .senses
            .iter()
            .all(|sense| !sense.marks.iter().any(|mark| mark == "form-of"));
        return if only_spelling { 36 } else { 32 } + kind;
    }
    let leads_with_meaning =
        entry.senses.first().is_some_and(|sense| !pointing(sense)) || kind == 0;
    // The word itself, written exactly as it is on the page: a capitalised German noun before
    // the lowercase word it would also match, "Weg" before "weg". Then the word regardless of
    // case - where a sentence's first word competes with a name spelled the same, which is
    // left to the kind of word to decide. Then what the spelling is an inflection of.
    // Only a noun is capitalised for being what it is; any other word written with a capital is
    // more likely starting a sentence, and the word in small letters is the one meant - German
    // "Er" at the start of a line is "er", "he", not the old polite "Er", "you".
    // Only where the language capitalises nouns: in English a capital is a sentence's, and
    // "It" starting one was the noun "it" of the game of tag, "cogida", and "A" the year.
    let capital = spelling.chars().next().is_some_and(char::is_uppercase);
    let as_written = entry.lemma == spelling && entry.pos != "name";
    let noun_by_capital = entry.pos == "noun" && capitalises_nouns(lang);
    let level = if as_written && leads_with_meaning && (!capital || noun_by_capital) {
        0
    } else if same_word(&entry.lemma, spelling) && leads_with_meaning {
        1
    } else {
        2
    };
    // And within that, the kind of word it is. A word that holds a sentence together - an
    // article, a preposition, a contraction of the two - is met on nearly every line, and a
    // word that happens to share its spelling almost never is: "la" the musical note, "sulla"
    // the plant, "verso" the line of verse. A pronoun sharing an article's spelling is met more
    // often than those and less often than the article. The dump lists them in whatever order
    // its pages happen to be in.
    // A rare kind of word is never the likelier reading on the strength of its spelling
    // alone: Portuguese "é" is "is" far more often than it is "é!", "yes", though only the
    // interjection is written exactly so.
    let level = if kind == 3 { level.max(2) } else { level };
    level * 4 + kind
}

/// Whether TRACE is set, where the core runs with an environment: then each word read says on
/// stderr which entries it reached, in which order, and which reading was decided on, which is
/// what finding why a card says what it says needs first.
fn tracing() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("TRACE").is_some())
}

/// How often a kind of word is the reading meant, among readings that are otherwise equal.
fn by_kind(pos: &str) -> u8 {
    match pos {
        "article" | "det" | "contraction" | "prep" | "postp" | "conj" | "particle" => 0,
        "pron" => 1,
        // An interjection spelled like a verb form - Portuguese "é", "is", and "é!", "yes" - is
        // the rarer of the two in anything written.
        "name" | "character" | "letter" | "symbol" | "intj" => 3,
        _ => 2,
    }
}

/// Whether a word is one that holds a sentence together rather than one a reader learns: an
/// article, a preposition, a conjunction, a pronoun, a contraction of those, or one of the
/// verbs English builds its tenses and moods with.
///
/// Such a word is on every line, so any share of its occurrences is still a replacement on
/// every line; replaced, it does not agree with the words around it, which are left as the
/// page wrote them - "el comment", "un comedy" - and it has nothing to teach.
pub fn holds_together(answer: &Answer, spelling: &str, lang: &Lang) -> bool {
    let Some(pos) = answer.pos.as_deref() else {
        return false;
    };
    if by_kind(pos) <= 1 {
        return true;
    }
    if lang.0 != "en" || pos != "verb" {
        return false;
    }
    let lemma = answer
        .lemma
        .clone()
        .unwrap_or_else(|| spelling.to_string())
        .to_lowercase();
    AUXILIARIES.contains(&lemma.as_str())
}

/// The verbs English makes a tense or a mood with that other languages make with an ending.
const TENSE_MARKERS: &[&str] = &["will", "would", "shall"];

/// The verbs English makes its tenses, questions and moods with.
const AUXILIARIES: &[&str] = &[
    "be", "have", "do", "will", "would", "shall", "should", "can", "could", "may", "might", "must",
];

/// Whether a sense is a letter of the alphabet naming itself.
fn names_a_letter(gloss: &str) -> bool {
    let lowered = gloss.to_lowercase();
    lowered.contains("letter")
        && (lowered.contains("name of the")
            || lowered.contains("of the") && lowered.contains("alphabet"))
}

/// Whether two spellings are the same word, which case alone does not decide.
///
/// A word met at the start of a sentence is not an inflected form of itself, and reporting it
/// as one puts "Search" on a card as a form of "search".
fn same_word(one: &str, other: &str) -> bool {
    one == other || one.to_lowercase() == other.to_lowercase()
}

/// How good a word is as the answer to what was typed, best first when sorted.
///
/// How often the word is met decides among the ones that answer equally well: "perro" and the
/// poetic "can" are both "dog", and one of them is the word a Spanish speaker says. Where the
/// pack was built without a frequency list, the number of senses stands in, since the words a
/// language uses most are the ones its dictionary says most about.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Rank {
    // A word of the wrong kind, or one a dictionary marks as not the ordinary word, loses to
    // any plain one, however well its gloss matches: "can" is glossed "dog, hound" exactly and
    // is the formal word, "perro" only "dog" and is the word.
    wrong_part: bool,
    marked: bool,
    /// Whether the answer is a phrase rather than a word: "from" is "de" before it is
    /// "a partir de", and drawn over a page a phrase for every word read like a sentence.
    phrase: bool,
    /// Whether the word is missing from the list of words met in running text, where the pack
    /// has one: "enel" is glossed "in the" exactly and nobody writes it, "Uds" is "you", and
    /// "en el" and "tú" are what a speaker says.
    unheard: bool,
    /// Whether the word shares only some of the terms of the asked gloss and of its own sense
    /// both. "casi", "almost", is all of itself in "almost; nearly". One that shares all of
    /// them is as good an answer to a gloss of one term as to a gloss of two, and the earlier
    /// sense asked about decides between those: Italian "correre" is "to run" first and "to
    /// hurry, to rush" second, and counted by shared terms alone the second's "apurar" beat the
    /// first's "correr".
    partial: bool,
    asked: usize,
    shared: std::cmp::Reverse<usize>,
    /// Whether what was typed is a later sense of the word rather than its first: "caja" is a
    /// box first and a bank somewhere down its list, "banco" a bank first.
    later: bool,
    met: std::cmp::Reverse<u64>,
    sense: u32,
    common: std::cmp::Reverse<usize>,
    kind: u8,
}

/// How often a word is met in running text, as its pack recorded it, or nothing where the
/// pack was built without a frequency list or the list does not have the word.
pub fn how_often(entry: &Entry) -> Option<u64> {
    entry
        .tags
        .iter()
        .find_map(|tag| tag.strip_prefix("count:"))
        .and_then(|count| count.parse().ok())
}

/// How often [word] is met in running text in a pack's language: the count of its commonest
/// entry spelled that way, or nothing where the pack has none. What tells a word two
/// dictionaries both hold ("banco" is in English's too) apart by which language says it more.
pub fn met<D: AsRef<[u8]>>(pack: &Pack<D>, word: &str) -> u64 {
    let lowered = word.to_lowercase();
    pack.lookup(word)
        .into_iter()
        .chain(pack.lookup(&lowered))
        .filter(|entry| entry.lemma.to_lowercase() == lowered)
        .filter_map(|entry| how_often(&entry))
        .max()
        .unwrap_or(0)
}

/// What a recogniser wrote down, with each word the dictionary does not hold put right where it
/// holds one a letter or two away.
///
/// A recogniser hears sounds and writes the spelling it finds likeliest, and on one or two words
/// with nothing around them it misses by a letter: "knädig" for "gnädig", "Diluviava" for
/// "diluviaba", a "b" for a Spanish "v" that sounds the same. The dictionary of the language it
/// was said in knows which spellings are words. A word it holds is kept as heard; one it does
/// not is first tried as two words run together ("Tomfriert" for "Tom friert"), then replaced by
/// the nearest it does hold, by fewest edits and then by how often each is met. Short words are
/// left alone: at three letters most spellings are a letter from some word.
pub fn heard<D: AsRef<[u8]>>(text: &str, pack: &Pack<D>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut word = String::new();
    let flush = |word: &mut String, out: &mut String| {
        if !word.is_empty() {
            out.push_str(&closest_word(pack, word).unwrap_or_else(|| word.clone()));
            word.clear();
        }
    };
    for c in text.chars() {
        if c.is_alphabetic() || (!word.is_empty() && (c == '\'' || c == '-')) {
            word.push(c);
        } else {
            flush(&mut word, &mut out);
            out.push(c);
        }
    }
    flush(&mut word, &mut out);
    out
}

/// The word a pack holds nearest to one it does not, or nothing where it holds this one or
/// none close enough.
fn closest_word<D: AsRef<[u8]>>(pack: &Pack<D>, word: &str) -> Option<String> {
    let lowered = word.to_lowercase();
    if spelt(pack, word).is_some() {
        return None;
    }
    let length = lowered.chars().count();
    if length < 4 {
        return None;
    }
    // One edit first, then two words run together, then two edits for a long word: at two
    // edits a shorter word is near too many others, and a split into two common words beats a
    // single letter wrong too often ("Diluviava" is one from "diluviaba" and "diluvia va").
    let best = nearest(pack, word, &lowered, 1)
        .or_else(|| two_words(pack, word))
        .or_else(|| {
            (length >= 9)
                .then(|| nearest(pack, word, &lowered, 2))
                .flatten()
        })?;
    if best.contains(' ') {
        return Some(best);
    }
    // In the case it was heard in: a sentence's first word comes back capitalised.
    let capital = word.chars().next().is_some_and(char::is_uppercase);
    if capital && best.chars().next().is_some_and(char::is_lowercase) {
        let mut chars = best.chars();
        let first = chars.next()?;
        return Some(first.to_uppercase().chain(chars).collect());
    }
    Some(best)
}

/// The spelling a pack holds within [distance] edits of a word, fewest edits first and then
/// the one met most often.
fn nearest<D: AsRef<[u8]>>(
    pack: &Pack<D>,
    word: &str,
    lowered: &str,
    distance: u32,
) -> Option<String> {
    let mut found = pack.near(lowered, distance);
    // Spelt as heard too, for a language that capitalises its nouns: "Bahnhoff" is near
    // "Bahnhof", and "bahnhoff" is near nothing.
    if lowered != word {
        found.extend(pack.near(word, distance));
    }
    found
        .into_iter()
        .map(|(spelling, edits)| {
            let often = held(pack, &spelling);
            (spelling, (edits, std::cmp::Reverse(often)))
        })
        .min_by(|a, b| a.1.cmp(&b.1))
        .map(|(spelling, _)| spelling)
}

/// The spelling a pack holds a word under: as written, in small letters, or with a capital,
/// which is how German holds its nouns and a recogniser does not always write them.
fn spelt<D: AsRef<[u8]>>(pack: &Pack<D>, spelling: &str) -> Option<String> {
    let lowered = spelling.to_lowercase();
    let mut chars = lowered.chars();
    let capital: String = chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default();
    [spelling.to_string(), lowered, capital]
        .into_iter()
        .find(|it| !pack.lookup(it).is_empty())
}

/// How often a spelling is met as any word the pack holds under it, a form as much as a
/// lemma: 1 where it holds it without a count, 0 where it does not hold it.
fn held<D: AsRef<[u8]>>(pack: &Pack<D>, spelling: &str) -> u64 {
    let Some(found) = spelt(pack, spelling) else {
        return 0;
    };
    pack.lookup(&found)
        .iter()
        .filter_map(how_often)
        .max()
        .unwrap_or(1)
        .max(1)
}

/// A word the pack does not hold, as two it does, run together by the recogniser: the split
/// whose rarer half is met most often, where both halves are words of two letters or more.
fn two_words<D: AsRef<[u8]>>(pack: &Pack<D>, word: &str) -> Option<String> {
    let chars: Vec<char> = word.chars().collect();
    (2..chars.len().saturating_sub(1))
        .filter_map(|at| {
            let first: String = chars[..at].iter().collect();
            let second = spelt(pack, &chars[at..].iter().collect::<String>())?;
            let often = held(pack, &first).min(held(pack, &second));
            (often > 0).then(|| (format!("{first} {second}"), often))
        })
        .max_by_key(|(_, often)| *often)
        .map(|(two, _)| two)
}

/// Whether something a reader typed into the panel is in their own language rather than the
/// one they are learning, which is the way it is answered: from theirs into the other when
/// true.
///
/// What is typed can be in either, and a reader should not have to say which. One word that
/// one dictionary holds and the other does not is in that one; one both hold ("banco" is in
/// English's too, from its tables) is in the language that says it more; a few words are in
/// the language that says them more together; anything else is what the detector makes of it,
/// and the reader's own where it makes nothing.
pub fn typed_in_mine<D: AsRef<[u8]>>(
    text: &str,
    learning: &Lang,
    mine_pack: Option<&Pack<D>>,
    learning_pack: Option<&Pack<D>>,
    model: Option<&crate::detect::Model>,
) -> bool {
    let text = text.trim();
    let single = !text.is_empty() && !text.contains(char::is_whitespace);
    if single {
        let lowered = text.to_lowercase();
        let holds = |pack: Option<&Pack<D>>| {
            pack.is_some_and(|pack| {
                !pack.lookup(text).is_empty() || !pack.lookup(&lowered).is_empty()
            })
        };
        match (holds(mine_pack), holds(learning_pack)) {
            (true, false) => return true,
            (false, true) => return false,
            (true, true) => {
                let (Some(mine), Some(theirs)) = (mine_pack, learning_pack) else {
                    return true;
                };
                return met(mine, text) >= met(theirs, text);
            }
            (false, false) => {}
        }
    }
    // A few words are no language to a detector, which reads letters: "El libro rojo." on an
    // English page came out English, its "el" a railway. They are in whichever language uses
    // them more, word by word, a word a dictionary holds only as a form of another counting
    // as one it holds at all.
    let words: Vec<&str> = text
        .split(|c: char| !c.is_alphabetic() && c != '\'' && c != '’')
        .filter(|word| !word.is_empty())
        .collect();
    if !single && (2..=SHORT_RUN).contains(&words.len()) {
        if let (Some(mine), Some(theirs)) = (mine_pack, learning_pack) {
            let weight = |pack: &Pack<D>, word: &str| -> f64 {
                let often = met(pack, word);
                if often > 0 {
                    (often as f64).ln_1p()
                } else if !pack.lookup(word).is_empty()
                    || !pack.lookup(&word.to_lowercase()).is_empty()
                {
                    1.0
                } else {
                    0.0
                }
            };
            let ours: f64 = words.iter().map(|word| weight(mine, word)).sum();
            let other: f64 = words.iter().map(|word| weight(theirs, word)).sum();
            if ours != other {
                return ours > other;
            }
        }
    }
    let read = model.map(|model| model.detect(text));
    read.and_then(|read| read.language)
        .is_none_or(|language| language != learning.0)
}

/// The most words a run is read word by word in, rather than by what a detector makes of it.
const SHORT_RUN: usize = 6;

/// An entry's narrow transcription, where its dictionary gave one beside the broad: the pack
/// records which of its transcriptions that is as a `narrow:<index>` tag.
pub fn narrow_of(entry: &Entry) -> Option<String> {
    let at = entry
        .tags
        .iter()
        .find_map(|tag| tag.strip_prefix("narrow:"))
        .and_then(|at| at.parse::<usize>().ok())?;
    let narrow = entry.ipa.get(at)?;
    // Only a narrowing of a broad transcription before it: one that says other sounds is a
    // variant, in whichever accent its writer speaks, and shown to a reader who chose another
    // it was that accent's word.
    entry.ipa[..at]
        .iter()
        .any(|broad| crate::symbols::narrows(broad, narrow))
        .then(|| narrow.clone())
}

/// Put first the reading that is said in the accent the reader wants, shift it by that
/// accent's rule where it has one, and say which accent the reading shown is in.
///
/// One the dictionary labels with that accent first, by the best of its labels. Failing that,
/// one it labels with another accent this product offers, named as that accent's: a rule
/// written for unlabelled readings would make another accent's half one thing. Failing that,
/// one nobody labelled, which the rule shifts and which is the default accent's own where the
/// language reads a dictionary's reading in it. A reading labelled only with accents not
/// offered is shown last of all, and named by its language.
fn in_accent(
    answer: &mut Answer,
    wanted: &str,
    lang: &str,
    default: Option<&str>,
    spelling: &str,
) -> Option<String> {
    let count = answer.ipa.len();
    let mut said_in = answer.ipa_said_in.clone();
    said_in.resize(count, Vec::new());
    let rank = |labels: &[String], accent: &str| {
        labels
            .iter()
            .filter_map(|label| label.split_once(':'))
            .filter(|(id, _)| *id == accent)
            .filter_map(|(_, rank)| rank.parse::<usize>().ok())
            .min()
    };
    let offered = |labels: &[String]| -> Option<(usize, String)> {
        let best = labels
            .iter()
            .filter_map(|label| label.split_once(':'))
            .filter_map(|(id, rank)| rank.parse::<usize>().ok().map(|rank| (rank, id)))
            .min_by_key(|(rank, _)| *rank)?;
        // Named as the language's default where that is one of its accents: a reading both
        // General American and Received Pronunciation is the one an English reader expects.
        let id = default
            .filter(|it| rank(labels, it) == Some(best.0))
            .unwrap_or(best.1);
        Some((best.0, id.to_string()))
    };
    let best = |score: &dyn Fn(&[String]) -> Option<usize>| {
        (0..count)
            .filter_map(|at| score(&said_in[at]).map(|score| (score, at)))
            .min()
            .map(|(_, at)| at)
    };
    let labelled = (!wanted.is_empty())
        .then(|| best(&|labels| rank(labels, wanted)))
        .flatten();
    let other = best(&|labels| offered(labels).map(|(rank, _)| rank));
    // Nobody labelled it with an accent offered here: no label at all, or, for the reading the
    // dictionary leads with, labels that are no accent this product names. Wiktionary writes
    // General American's "water" with only a note, "without the cot-caught merger".
    let unlabelled = (0..count).find(|at| {
        said_in[*at].is_empty() || (*at == 0 && said_in[0].iter().all(|label| label == "?"))
    });
    // An accent that is a rule, or the language's own, makes an unlabelled reading its own;
    // any other has none to make, and another accent's labelled reading is the truer answer.
    let own = wanted == lang || default == Some(wanted);
    let shifts = !wanted.is_empty() && (own || crate::accent::is_a_rule(wanted));
    let at = if shifts {
        labelled.or(unlabelled).or(other)
    } else {
        labelled.or(other).or(unlabelled)
    }
    .unwrap_or(0);
    if at != 0 {
        answer.ipa.swap(0, at);
        said_in.swap(0, at);
        // The narrow form is of the reading that led; it stays only if it narrows this one.
        if let Some(narrow) = &answer.narrow {
            if !crate::symbols::narrows(&answer.ipa[0], narrow) {
                answer.narrow = None;
            }
        }
    }
    answer.ipa_said_in = said_in;
    if labelled.is_some() {
        return Some(wanted.to_string());
    }
    if let Some((_, id)) = offered(&answer.ipa_said_in[0]) {
        return Some(id);
    }
    if Some(at) != unlabelled {
        return None;
    }
    if wanted.is_empty() {
        return None;
    }
    if crate::accent::is_a_rule(wanted) {
        answer.ipa[0] = crate::accent::apply(&answer.ipa[0], wanted, spelling);
        answer.narrow = answer
            .narrow
            .as_deref()
            .map(|ipa| crate::accent::apply(ipa, wanted, spelling));
        return Some(wanted.to_string());
    }
    own.then(|| wanted.to_string())
}

/// The labels the dictionary gives each of an entry's transcriptions, in their order: the pack
/// keeps them as `accent:<index>:<id>:<rank>` tags, and `accent:<index>:?` for a reading
/// labelled only with an accent not offered, here `<id>:<rank>` and `?`.
pub fn said_in_of(entry: &Entry) -> Vec<Vec<String>> {
    let mut out = vec![Vec::new(); entry.ipa.len()];
    for tag in &entry.tags {
        let Some((at, label)) = tag
            .strip_prefix("accent:")
            .and_then(|rest| rest.split_once(':'))
        else {
            continue;
        };
        if let Some(said) = at.parse::<usize>().ok().and_then(|at| out.get_mut(at)) {
            said.push(label.to_string());
        }
    }
    out
}

impl Answer {
    /// The transcription a surface draws, at the detail the reader asked for.
    pub fn shown_ipa(&self, narrow: bool) -> Option<&str> {
        match (&self.narrow, narrow) {
            (Some(detail), true) => Some(detail.as_str()),
            _ => self.ipa.first().map(String::as_str),
        }
    }
}

/// Senses a dictionary marks as no longer in use.
const GONE: &[&str] = &["obsolete", "archaic"];

/// Senses a dictionary marks as not the ordinary word for something.
const UNUSUAL: &[&str] = &[
    "slang",
    "colloquial",
    "informal",
    "formal",
    "vulgar",
    "derogatory",
    "rare",
    "archaic",
    "obsolete",
    "dated",
    "dialectal",
    "neologism",
    "regional",
    "poetic",
    "literary",
    "nonstandard",
    "humorous",
    "euphemistic",
    "figuratively",
    "Internet",
];

/// Senses a dictionary marks as seldom met: another age's, a region's, a poem's. Not a
/// register, which says how a word is said and not how often: "papá" is colloquial in every
/// sense, and dropped as a word nobody meets, it was read as the masculine of "mamá", "Mama".
const SELDOM: &[&str] = &[
    "rare",
    "archaic",
    "obsolete",
    "dated",
    "dialectal",
    "neologism",
    "regional",
    "poetic",
    "literary",
    "nonstandard",
    "humorous",
];

/// The word for something a reader wants to say, out of the dictionaries alone.
///
/// The panel asks the translation engine first, which reads a whole phrase and knows which
/// word is commonest. Where there is no model for the direction - not every pair of languages
/// has one, and one has to be fetched - the dictionaries still know: every sense in every pack
/// is glossed in English, so "dog" typed by a reader of English is found through the gloss
/// index of the language they are learning, and "Hund" typed by a reader of German is looked
/// up in German first and found through its English gloss.
///
/// Best first: the words whose senses share the most with what was typed, then those where it
/// is an earlier sense, since a dictionary lists a word's commonest meanings first. Nothing
/// that is only a pointer to another word, a name or a letter.
pub fn word_for<D: AsRef<[u8]>>(
    text: &str,
    typed_in: &Lang,
    wanted: &Pack<D>,
    typed: Option<&Pack<D>>,
) -> Vec<String> {
    let text = text.trim();
    if text.is_empty() {
        return Vec::new();
    }
    // What was typed, as English glosses to look for, each with the part of speech it had.
    let glosses: Vec<(String, Option<String>)> = if typed_in.0 == "en" {
        vec![(text.to_string(), None)]
    } else {
        let Some(pack) = typed else {
            return Vec::new();
        };
        let mut found = lookup_either_case(pack, text);
        found.sort_by_key(|entry| rank_of(entry, text, pack.lang()));
        let Some(entry) = found.into_iter().next() else {
            return Vec::new();
        };
        entry
            .senses
            .iter()
            .filter(|sense| !crate::annotate::about_grammar(&sense.gloss))
            .take(3)
            .map(|sense| (sense.gloss.clone(), Some(entry.pos.clone())))
            .collect()
    };
    // Typed in English without "to", it is not a verb: "house" is a house, not "to house".
    let typed_verb = typed_in.0 == "en" && text.to_lowercase().starts_with("to ");
    glossed_as(
        &glosses,
        (typed_in.0 == "en").then_some(typed_verb),
        wanted,
        3,
    )
}

/// The words of [wanted] whose senses are glossed as [glosses], best first.
///
/// [verb] says whether what is looked for is a verb, where only that is known: an English word
/// with no part of speech, where a gloss that is a verb is written with "to".
fn glossed_as<D: AsRef<[u8]>>(
    glosses: &[(String, Option<String>)],
    verb: Option<bool>,
    wanted: &Pack<D>,
    most: usize,
) -> Vec<String> {
    // The same question comes back all the time: a page says "the" and "a" dozens of times
    // and is read again whenever it moves, and a common English word reaches hundreds of
    // senses in the other pack, each one unpacked to be weighed. Answered once per pack.
    let key = format!(
        "{}\u{1}{}\u{1}{}\u{1}{:?}\u{1}{most}\u{1}{glosses:?}",
        wanted.lang(),
        wanted.built(),
        wanted.len(),
        verb
    );
    if let Some(had) = GLOSSED.with(|memo| memo.borrow().get(&key).cloned()) {
        return had;
    }
    let words = weighed(glosses, verb, wanted, most);
    GLOSSED.with(|memo| {
        let mut memo = memo.borrow_mut();
        if memo.len() >= GLOSSED_KEPT {
            memo.clear();
        }
        memo.insert(key, words.clone());
    });
    words
}

thread_local! {
    /// What [glossed_as] answered, by question. Cleared whole when it fills rather than kept
    /// in order: what a reader reads again is the page in front of them, which refills it.
    static GLOSSED: std::cell::RefCell<std::collections::HashMap<String, Vec<String>>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}
const GLOSSED_KEPT: usize = 8192;

/// How many of the senses a gloss term reaches are unpacked to be weighed. The best of them
/// share the most terms with it and are early senses of their word, and a term like "a"
/// reaches thousands.
const WEIGHED_AT_MOST: usize = 160;

fn weighed<D: AsRef<[u8]>>(
    glosses: &[(String, Option<String>)],
    verb: Option<bool>,
    wanted: &Pack<D>,
    most: usize,
) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    for (_, entry, _) in ranked_senses(glosses, verb, wanted) {
        if !words.contains(&entry.lemma) {
            words.push(entry.lemma);
        }
        if words.len() == most {
            break;
        }
    }
    words
}

/// The senses of [wanted] glossed as [glosses], each with its entry, best first.
fn ranked_senses<D: AsRef<[u8]>>(
    glosses: &[(String, Option<String>)],
    verb: Option<bool>,
    wanted: &Pack<D>,
) -> Vec<(Rank, Entry, u32)> {
    let mut scored: Vec<(Rank, Entry, u32)> = Vec::new();
    for (asked, (gloss, pos)) in glosses.iter().enumerate() {
        let terms = lexpack::gloss_terms(gloss).len().max(1);
        let mut hits = wanted.senses_matching(gloss);
        hits.sort_by_key(|((which, sense), shared)| (std::cmp::Reverse(*shared), *sense, *which));
        hits.truncate(WEIGHED_AT_MOST);
        for ((which, sense), shared) in hits {
            let Some(entry) = wanted.entry(which) else {
                continue;
            };
            if let Some(pos) = pos {
                if !pos.is_empty() && !entry.pos.is_empty() && !same_part(&entry.pos, pos) {
                    continue;
                }
            }
            if is_affix(&entry) {
                continue;
            }
            let kind = by_kind(&entry.pos);
            // An entry that only points at another word is not the word - except a function
            // word, which a dictionary describes by its grammar: "el" is "masculine singular
            // definite article; the".
            // One whose notes end in a meaning is the word for it: "tú" is "second person
            // pronoun in singular tense; you".
            let pointer = kind != 0
                && entry
                    .senses
                    .iter()
                    .all(|sense| meaning_of(&sense.gloss).is_none());
            // Nor a name, a letter or an interjection, unless one is asked for: Spanish "chao"
            // is "bye", and German "tschüss" is the answer.
            let asked_so = pos
                .as_deref()
                .is_some_and(|pos| by_kind(pos) == 3 && same_part(pos, &entry.pos));
            if (kind == 3 && !asked_so) || pointer {
                continue;
            }
            let marks: &[String] = entry
                .senses
                .get(sense as usize)
                .map(|sense| sense.marks.as_slice())
                .unwrap_or(&[]);
            // A sense nobody uses any more is not handed to a reader at all, even where it is
            // the only one that answers: "enel" is "in the" and has not been written for
            // centuries.
            if marks.iter().any(|mark| GONE.contains(&mark.as_str())) {
                continue;
            }
            // Nor a sense that is another word's form: "la" as the accusative of "ella" is
            // "her", and the count it carries is the article's.
            if marks.iter().any(|mark| mark == "form-of") {
                continue;
            }
            // How formal a pronoun is, is which pronoun it is rather than a register it is in:
            // "tú" is marked informal and is the ordinary word for "you".
            let pronoun = entry.pos == "pron";
            let marked = marks.iter().any(|mark| {
                UNUSUAL.contains(&mark.as_str())
                    && !(pronoun && matches!(mark.as_str(), "formal" | "informal"))
            });
            let wrong_part = verb.is_some_and(|verb| (entry.pos == "verb") != verb);
            scored.push((
                Rank {
                    wrong_part,
                    marked,
                    // A phrase answers a word less well than a word, and a phrase as well:
                    // "there is" is "es gibt".
                    phrase: entry.lemma.contains(' ') && !lexpack::gloss_head(gloss).contains(' '),
                    unheard: how_often(&entry).is_none(),
                    partial: shared
                        < terms.min(
                            entry
                                .senses
                                .get(sense as usize)
                                .map(|it| lexpack::gloss_terms(&it.gloss).len().max(1))
                                .unwrap_or(terms),
                        ),
                    asked,
                    shared: std::cmp::Reverse(shared),
                    later: sense > 0,
                    met: std::cmp::Reverse(how_often(&entry).unwrap_or(0)),
                    sense,
                    common: std::cmp::Reverse(entry.senses.len()),
                    kind,
                },
                entry,
                sense,
            ));
        }
    }
    scored.sort_by(|a, b| a.0.cmp(&b.0));
    scored
}

/// One thing a word can mean, in the language it is wanted in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Meaning {
    /// The word for it.
    pub word: String,
    /// What kind of word that is.
    pub pos: String,
    /// Which meaning this is, in a few words: "financial institution", "of a river".
    pub hint: String,
    /// How the word is said, where its pack records it.
    pub ipa: Option<String>,
}

/// How many meanings a word is answered with.
const MEANINGS: usize = 8;

/// Everything a typed word can mean in [wanted]'s language, the commonest first, each with the
/// few words that say which meaning it is.
///
/// Typed in English, the words of [wanted] glossed as it, ranked the way a single answer is,
/// and told apart by what their own gloss qualifies them with: "banco" is "bank (financial
/// institution)" and "orilla" is "bank (of a river)". Typed in another language, each sense of
/// the word in the order its dictionary lists them, answered in [wanted] and told apart by the
/// sense itself.
///
/// Into English [wanted] may be missing: every dictionary glosses in English, so the typed
/// word's own senses are the answer and English's pack only says how each is said.
pub fn meanings<D: AsRef<[u8]>>(
    text: &str,
    typed_in: &Lang,
    wanted_in: &Lang,
    wanted: Option<&Pack<D>>,
    typed: Option<&Pack<D>>,
) -> Vec<Meaning> {
    let text = text.trim();
    if text.is_empty() {
        return Vec::new();
    }
    let mut out: Vec<Meaning> = Vec::new();
    let add = |word: String, pos: String, hint: String, out: &mut Vec<Meaning>| {
        // A word or a short phrase, never a definition: a sense that takes a sentence to say
        // is not a word to hand a reader.
        if word.is_empty()
            || word.split_whitespace().count() > ANSWER_WORDS
            || out.iter().any(|m| m.word == word)
        {
            return;
        }
        let ipa = wanted.and_then(|wanted| {
            wanted
                .lookup(&word)
                .into_iter()
                .find(|entry| entry.lemma == word && !entry.ipa.is_empty())
                .and_then(|entry| entry.ipa.first().cloned())
        });
        out.push(Meaning {
            word,
            pos,
            hint,
            ipa,
        });
    };
    if typed_in.0 == "en" {
        let Some(wanted) = wanted else {
            return out;
        };
        let asked = vec![(text.to_string(), None)];
        for (_, entry, sense) in ranked_senses(&asked, None, wanted) {
            let gloss = entry
                .senses
                .get(sense as usize)
                .map(|sense| sense.gloss.clone())
                .unwrap_or_default();
            add(
                entry.lemma.clone(),
                entry.pos.clone(),
                qualifier(&gloss, text),
                &mut out,
            );
            if out.len() == MEANINGS {
                break;
            }
        }
        return out;
    }
    let Some(pack) = typed else {
        return out;
    };
    let mut entries = lookup_either_case(pack, text);
    entries.sort_by_key(|entry| rank_of(entry, text, pack.lang()));
    let entries: Vec<Entry> = if entries.iter().any(|entry| !is_minor(entry)) {
        entries
            .into_iter()
            .filter(|entry| !is_minor(entry))
            .collect()
    } else {
        entries
    };
    // The word as it was typed, where the dictionary has it: "banco" is its own entry, and
    // the verb "bancar" it is also a form of means something else. Written exactly so before
    // regardless of case, since German "Reifen" is tyres and "reifen" is to ripen.
    let exactly: Vec<Entry> = entries
        .iter()
        .filter(|e| e.lemma == text)
        .cloned()
        .collect();
    let entries = if !exactly.is_empty() {
        exactly
    } else {
        let itself: Vec<Entry> = entries
            .iter()
            .filter(|e| same_word(&e.lemma, text))
            .cloned()
            .collect();
        if itself.is_empty() {
            entries
        } else {
            itself
        }
    };
    for entry in entries {
        for sense in entry.senses.iter().take(SENSES_ASKED) {
            if sense.marks.iter().any(|mark| GONE.contains(&mark.as_str())) {
                continue;
            }
            let Some(meant) = meaning_of(&sense.gloss) else {
                continue;
            };
            // Into English the sense is the answer already: every dictionary glosses in it.
            if wanted_in.0 == "en" {
                // "doggy or doggish" is two answers, of which the first is the word.
                let head = crate::gloss::terms(&meant)
                    .into_iter()
                    .next()
                    .unwrap_or_default()
                    .split(" or ")
                    .next()
                    .unwrap_or_default()
                    .to_string();
                let hint = qualifier(&sense.gloss, &head);
                add(head, entry.pos.clone(), hint, &mut out);
                if out.len() == MEANINGS {
                    return out;
                }
                continue;
            }
            let Some(wanted) = wanted else {
                return out;
            };
            let asked = [(meant.clone(), Some(entry.pos.clone()))];
            if let Some((_, found, _)) = ranked_senses(&asked, None, wanted).into_iter().next() {
                add(found.lemma, entry.pos.clone(), short_hint(&meant), &mut out);
            }
            if out.len() == MEANINGS {
                return out;
            }
        }
    }
    out
}

/// The most words an answer in the list runs to.
const ANSWER_WORDS: usize = 3;

/// How many senses of each entry of a typed word are answered.
const SENSES_ASKED: usize = 6;

/// What a gloss says about which meaning it is, beside the word it was found by: what its
/// parentheses qualify it with, or its other terms.
fn qualifier(gloss: &str, found_by: &str) -> String {
    if let (Some(open), Some(close)) = (gloss.find('('), gloss.rfind(')')) {
        if open < close {
            return short_hint(&gloss[open + 1..close]);
        }
    }
    let by = found_by.trim().to_lowercase();
    let others: Vec<String> = crate::gloss::terms(gloss)
        .into_iter()
        .filter(|term| *term != by)
        .take(2)
        .collect();
    others.join(", ")
}

/// A meaning cut to the few words that tell it from the others.
fn short_hint(text: &str) -> String {
    let words: Vec<&str> = text
        .split([';', '('])
        .next()
        .unwrap_or(text)
        .split_whitespace()
        .collect();
    let cut: Vec<&str> = words.iter().take(HINT_WORDS).copied().collect();
    let mut hint = cut.join(" ").trim_end_matches(['.', ',', ':']).to_string();
    if words.len() > HINT_WORDS {
        hint.push('…');
    }
    hint
}

/// How many words a meaning's hint runs to.
const HINT_WORDS: usize = 5;

/// How many of an English word's translations are looked for in its translated line.
const LOOKED_FOR_IN_LINE: usize = 12;

/// Which of the words [glosses] could be in [wanted]'s language the translated line uses, the
/// likeliest first where the line holds several, in the form the line has it: "the beans are
/// roasted" is "tostados" there, and the infinitive over it read as "the beans are to roast".
fn in_line<D: AsRef<[u8]>>(
    glosses: &[(String, Option<String>)],
    wanted: &Pack<D>,
    said: &str,
) -> Option<String> {
    in_line_of(
        glossed_as(glosses, None, wanted, LOOKED_FOR_IN_LINE),
        wanted,
        said,
        None,
    )
}

/// Which of [words], in [wanted]'s language and likeliest first, the translated line uses, in
/// the form the line has it, each looked for in its forms as [pos] where that is known.
fn in_line_of<D: AsRef<[u8]>>(
    words: Vec<String>,
    wanted: &Pack<D>,
    said: &str,
    pos: Option<&str>,
) -> Option<String> {
    let sentence = normalised(said);
    if sentence.is_empty() {
        return None;
    }
    // In a language that writes its nouns with a capital, a word written small is not the noun
    // written large, except where the line starts with it: the verb "buchen", form "buch", is
    // not the "Buch" a German line has a book as.
    let cased = capitalises_nouns(wanted.lang()).then(|| cased_words(said));
    words.into_iter().find_map(|word| {
        forms_as(wanted, &word, pos)
            .into_iter()
            .find(|form| match &cased {
                Some(line) => holds_cased(line, form),
                None => holds(&sentence, &normalised(form)),
            })
    })
}

/// A line's words as written, each with whether it starts a sentence, where any word may be
/// written with a capital.
fn cased_words(text: &str) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    let mut starts = true;
    let mut word = String::new();
    for c in text.chars().chain(std::iter::once(' ')) {
        if c.is_alphanumeric() {
            word.push(c);
            continue;
        }
        if !word.is_empty() {
            out.push((std::mem::take(&mut word), starts));
            starts = false;
        }
        if matches!(c, '.' | '!' | '?' | ':' | '"' | '«' | '„') {
            starts = true;
        }
    }
    out
}

/// Whether a line, as [cased_words] gives it, holds [answer] as written, a word at the start
/// of a sentence matching whatever its case.
fn holds_cased(line: &[(String, bool)], answer: &str) -> bool {
    let wanted: Vec<&str> = answer
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    if wanted.is_empty() || wanted.len() > line.len() {
        return false;
    }
    line.windows(wanted.len()).any(|window| {
        window.iter().zip(&wanted).all(|((word, starts), want)| {
            word == want || (*starts && word.to_lowercase() == want.to_lowercase())
        })
    })
}

/// A word of [wanted]'s language and its forms, as the pack spells them (the case is the
/// word's own: a German noun), as the kind of word [pos] is where the pack has the word as
/// that kind. Where it has it only as a word of grammar and [pos] is not one, the word alone:
/// the archaic noun "were", "a man", answers "Er", and looked for as every form of the
/// pronoun "er" it was found in any line with an "es" or a "sie" in it, so every "were" was
/// "Er".
fn forms_as<D: AsRef<[u8]>>(wanted: &Pack<D>, word: &str, pos: Option<&str>) -> Vec<String> {
    let mut forms = vec![word.to_string()];
    let entries: Vec<Entry> = wanted
        .lookup(word)
        .into_iter()
        .filter(|entry| same_word(&entry.lemma, word))
        .collect();
    let pos = pos.filter(|pos| !pos.is_empty());
    if let Some(pos) = pos {
        let grammar_only =
            !entries.is_empty() && entries.iter().all(|entry| by_kind(&entry.pos) <= 1);
        if by_kind(pos) >= 2 && grammar_only {
            return forms;
        }
    }
    let as_kind = pos.is_some_and(|pos| entries.iter().any(|it| same_part(&it.pos, pos)));
    // Asked for as a kind of word the pack does not file it as, the word alone: the forms are
    // another word's. German "dem", reached as a preposition, carried every form of the
    // article, and "a" was "das" in any line with a "das" in it.
    if pos.is_some() && !as_kind {
        return forms;
    }
    for entry in &entries {
        if as_kind && !pos.is_some_and(|pos| same_part(&entry.pos, pos)) {
            continue;
        }
        // Forms written today, each a word. A spelling nobody uses any more is some other
        // word now: "das" is listed as an obsolete spelling of "dass", and every line with the
        // article in it said "que" was "das". The dump also files notes as forms ("older also:
        // daß"), which no line holds.
        // A pronoun's table is every person's: German "Sie" lists "ich", "du" and "er" among
        // its forms, and "vosotros" was "ich" in a line that began with it. Only its own
        // person's forms are it, where its own row says which that is; and no row the dump
        // could not read.
        forms.extend(
            entry
                .forms
                .iter()
                .filter(|form| {
                    !form
                        .label
                        .split_whitespace()
                        .any(|mark| GONE.contains(&mark))
                        && !form.label.contains("error-")
                        && !form.spelling.contains(':')
                        && !form.spelling.starts_with('-')
                        && (by_kind(&entry.pos) != 1 || in_own_person(entry, &form.label))
                })
                .map(|form| form.spelling.clone()),
        );
    }
    forms
}

/// Whether a form of a pronoun, by its label, is in the pronoun's own person, where its own
/// row says which that is. A German pronoun's table is every person's: "Sie" lists "ich",
/// "du" and "er" among its forms, and "ihr" lists "euch" beside "dich".
fn in_own_person(entry: &Entry, label: &str) -> bool {
    let persons = |label: &str| -> Vec<String> {
        words_of(label)
            .into_iter()
            .filter(|it| it.ends_with("-person"))
            .collect()
    };
    let own: Vec<String> = entry
        .forms
        .iter()
        .filter(|form| form.spelling == entry.lemma)
        .flat_map(|form| persons(&form.label))
        .collect();
    persons(label).iter().all(|person| own.contains(person))
}

/// The words an English word's translation table gives in [wanted]'s language, in the order
/// the pack filed them: senses as the page has them, and the likeliest word of each first.
///
/// Each with whether the word's own dictionary gives the English word back, in a word of one
/// of its glosses ("abrigo" is an "overcoat"), which is how a word filed under the wrong sense
/// is told from one filed rightly.
fn translated<D: AsRef<[u8]>>(
    english: &str,
    pos: &str,
    wanted: &Pack<D>,
    entry: &Entry,
    reorder: bool,
) -> Vec<(String, bool)> {
    let lower = english.to_lowercase();
    // The English word's own senses, each as a head: a word whose own dictionary says one of
    // them is as plainly this word as one that says the word itself. "poder" is "to be able
    // to, can", and "can" is "to be able to"; weighed only by the word, "enlatar", "to can",
    // was the plainer answer to the modal.
    let own: Vec<String> = entry
        .senses
        .iter()
        .take(3)
        .map(|sense| {
            lexpack::gloss_head(&sense.gloss)
                .trim_end_matches('.')
                .to_string()
        })
        .filter(|head| head.split_whitespace().count() >= 2)
        .collect();
    let mut words: Vec<(String, u8)> = Vec::new();
    for (which, _) in wanted.translations(english, pos) {
        if let Some(found) = wanted.entry(which) {
            if words.iter().any(|(had, _)| *had == found.lemma) || is_affix(&found) {
                continue;
            }
            // How plainly its own dictionary gives the English back: as the whole of a sense
            // ("casa": "house") beats somewhere inside one ("casinha": "cottage, little
            // house"), which beats not at all.
            let back = found
                .senses
                .iter()
                .map(|sense| {
                    let gloss = sense.gloss.to_lowercase();
                    let head = gloss
                        .split([',', ';', '('])
                        .next()
                        .unwrap_or("")
                        .trim()
                        .trim_end_matches('.')
                        .trim_start_matches("a ")
                        .trim_start_matches("an ")
                        .trim_start_matches("to ")
                        .trim()
                        .to_string();
                    // Narrowed by a parenthesis that is a definition of its own, it is a
                    // narrower thing: German "Bundestagspräsident" is "speaker (the chair or
                    // presiding officer of the Bundestag)", and led every speaker.
                    let narrowed = gloss
                        .split_once('(')
                        .is_some_and(|(_, inside)| inside.split_whitespace().count() >= 3);
                    // And one of the English word's own senses with more after it is that
                    // sense: "Sprecher" is "one who speaks in a presentation or performance".
                    let starts_own = own.iter().any(|own| {
                        head.strip_prefix(own.as_str())
                            .is_some_and(|rest| rest.starts_with(' '))
                    });
                    if (head == lower && !narrowed) || own.contains(&head) || starts_own {
                        2
                    } else if gloss
                        .split(|c: char| !c.is_alphanumeric())
                        .any(|word| word.contains(lower.as_str()))
                    {
                        1
                    } else {
                        0
                    }
                })
                .max()
                .unwrap_or(0);
            words.push((found.lemma, back));
        }
    }
    // The plainest first, the table's own order among equals. Not for a word of grammar,
    // whose table lists several words that each are exactly it, in the order its editors put
    // them: "you" is "tú" before "vos".
    let ordered = reorder && by_kind(pos) > 1;
    let (mut plain, rest): (Vec<_>, Vec<_>) = words
        .into_iter()
        .partition(|(_, back)| ordered && *back == 2);
    // Among words that each are just the English word, the one the reader's language says
    // most: "last" is "postrero" and "último" alike, and "postrero" is a word of old books.
    let met = |word: &str| -> u64 {
        wanted
            .lookup(word)
            .iter()
            .filter(|entry| same_word(&entry.lemma, word))
            .filter_map(how_often)
            .max()
            .unwrap_or(0)
    };
    plain.sort_by_cached_key(|(word, _)| std::cmp::Reverse(met(word)));
    plain
        .into_iter()
        .chain(rest)
        .map(|(word, back)| (word, back > 0))
        .collect()
}

/// Which form of an English word a spelling is, where another language has the same form to
/// put its own word into: a noun's plural, a verb's past or present participle. The past
/// tense and the present's third person are not, since English does not say whose they are
/// and the other language does.
fn english_place(entry: &Entry, spelling: &str) -> Option<&'static [&'static str]> {
    // Not a label only a dialect or another age gives it: "went" is also filed as a dialect's
    // past participle, and carried that way "went" was "ido", "gone".
    let labels: Vec<Vec<String>> = entry
        .forms
        .iter()
        .filter(|form| same_word(&form.spelling, spelling))
        .flat_map(|form| form.label.split("; ").map(words_of).collect::<Vec<_>>())
        .filter(|label| !label.iter().any(|it| ODD_FORMS.contains(&it.as_str())))
        .collect();
    let has = |wanted: &[&str]| {
        labels
            .iter()
            .any(|label| wanted.iter().all(|word| label.iter().any(|it| it == word)))
    };
    if entry.pos == "verb" && has(&["participle", "past"]) {
        Some(&["participle", "past"])
    } else if entry.pos == "verb" && has(&["participle", "present"]) {
        Some(&["participle", "present"])
    } else if entry.pos == "noun" && has(&["plural"]) {
        Some(&["plural"])
    } else {
        None
    }
}

/// Which form of its word a spelling of a language other than English is, where the reader's
/// language has the same form to put its own word into: a noun's plural, a verb's
/// participles, and its present by person and number. Not a past tense: German has one where
/// Spanish has two, and nothing in "war" says whether it is "fue" or "era". Where a spelling
/// is several persons - "sind" is "we are" and "they are" - the third, which is what prose
/// is mostly written in.
fn place_of(entry: &Entry, spelling: &str) -> Option<Vec<&'static str>> {
    let labels: Vec<Vec<String>> = entry
        .forms
        .iter()
        .filter(|form| same_word(&form.spelling, spelling))
        .flat_map(|form| form.label.split("; ").map(words_of).collect::<Vec<_>>())
        .filter(|label| !label.iter().any(|it| ODD_FORMS.contains(&it.as_str())))
        .collect();
    let has = |label: &Vec<String>, word: &str| label.iter().any(|it| it == word);
    match entry.pos.as_str() {
        "noun" if labels.iter().any(|label| has(label, "plural")) => Some(vec!["plural"]),
        "verb" => {
            if labels
                .iter()
                .any(|label| has(label, "participle") && has(label, "past"))
            {
                return Some(vec!["participle", "past"]);
            }
            const NOT_PLAIN: [&str; 6] = [
                "subjunctive",
                "imperative",
                "conditional",
                "preterite",
                "imperfect",
                "past",
            ];
            // A tense of the indicative, in its person and number: "ist" is "es", and "war"
            // "fue" and "era" alike.
            ["present", "preterite", "imperfect", "future"]
                .into_iter()
                .find_map(|tense| {
                    let in_tense: Vec<&Vec<String>> = labels
                        .iter()
                        .filter(|label| has(label, tense))
                        .filter(|label| !NOT_PLAIN.iter().any(|it| *it != tense && has(label, it)))
                        .collect();
                    let person = ["third-person", "first-person", "second-person"]
                        .into_iter()
                        .find(|person| in_tense.iter().any(|label| has(label, person)))?;
                    let number = ["singular", "plural"].into_iter().find(|number| {
                        in_tense
                            .iter()
                            .any(|label| has(label, person) && has(label, number))
                    })?;
                    Some(vec![tense, person, number, "indicative"])
                })
        }
        _ => None,
    }
}

/// Labels that make a form one a reader is not owed: a dialect's, another age's, a joke's, or
/// a word made smaller or bigger, which is another word. And a voseo form, which is a region's:
/// "bebé" is the vos imperative of "beber" in Argentina and a baby everywhere.
pub(crate) const ODD_FORMS: [&str; 12] = [
    "vos-form",
    "dialectal",
    "dialect",
    "humorous",
    "archaic",
    "obsolete",
    "rare",
    "nonstandard",
    "colloquial",
    "diminutive",
    "augmentative",
    "proscribed",
];

fn words_of(label: &str) -> Vec<String> {
    label
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric() && c != '-')
        .filter(|word| !word.is_empty())
        .map(str::to_string)
        .collect()
}

/// Which gender and number an article is in, as the reader's article would be: its form's
/// label, or its own entry's marks where the spelling is the entry ("la", "feminine
/// singular"). Masculine and singular are what a dictionary names an article by, so neither is
/// asked for. Gender only between languages with two: German "die Sonne" is "el sol".
fn article_in_kind(
    entry: &Entry,
    spelling: &str,
    inflected: bool,
    source: &str,
    target: &str,
) -> Option<Vec<&'static str>> {
    const TWO_GENDERS: [&str; 5] = ["es", "fr", "it", "pt", "ca"];
    let marks: Vec<String> = if inflected {
        entry
            .forms
            .iter()
            .filter(|form| same_word(&form.spelling, spelling))
            .flat_map(|form| words_of(&form.label))
            .collect()
    } else {
        let first = entry.senses.first()?;
        let mut marks = first.marks.clone();
        // A gender the note says and the marks leave out: Spanish "lo" is a "neuter definite
        // article used only before nominalized adjectives", marked as nothing.
        if crate::annotate::about_grammar(&first.gloss) {
            let note = first.gloss.split([':', ';']).next().unwrap_or("");
            marks.extend(words_of(note).into_iter().filter(|word| word == "neuter"));
        }
        marks
    };
    let has = |word: &str| marks.iter().any(|it| it == word);
    let mut place = Vec::new();
    // Into German too, which has a feminine of its own: "la" said "der" read as a mistake,
    // though which German article a noun takes is the German noun's.
    if has("feminine")
        && !has("masculine")
        && TWO_GENDERS.contains(&source)
        && (TWO_GENDERS.contains(&target) || target == "de")
    {
        place.push("feminine");
    }
    // A neuter, into a language that has one: Spanish "lo bueno" is "das Gute". Where the
    // reader's language has none its table lists no such form, and the word stays as it is.
    if has("neuter") && !has("masculine") && !has("feminine") {
        place.push("neuter");
    }
    if has("plural") && !has("singular") {
        // German's plural has no gender: "las" is "die".
        if target == "de" {
            place.clear();
        }
        place.push("plural");
    }
    (!place.is_empty()).then_some(place)
}

/// A word of the reader's language put into the form the English word is in, from that
/// word's own table of forms: "publicar" as a past participle is "publicado", "Haus" in the
/// plural "Häuser". Of several, the plainest: the one whose label says least besides the form
/// asked for, with the masculine singular and the nominative counted as saying nothing, since
/// they are the forms a dictionary names a word by.
fn in_form<D: AsRef<[u8]>>(
    word: &str,
    pos: &str,
    place: &[&str],
    pack: &Pack<D>,
) -> Option<String> {
    // A language's present participle is its gerund where it has one: "publicando".
    // And a language with one past where this has two takes it for either: German "war" is
    // the preterite, for Spanish "era", the imperfect, too.
    let as_preterite: Vec<&str> = place
        .iter()
        .map(|it| if *it == "imperfect" { "preterite" } else { *it })
        .collect();
    let wanted: Vec<&[&str]> = if place == ["participle", "present"] {
        vec![&["gerund"], place]
    } else if place.contains(&"imperfect") {
        vec![place, &as_preterite]
    } else {
        vec![place]
    };
    const PLAIN: [&str; 5] = [
        "masculine",
        "singular",
        "nominative",
        "indefinite",
        "strong",
    ];
    // Every entry of the word of that kind, since a dictionary can file one twice and only
    // one with its table: German "ein" is an article twice, and the first lists no "eine".
    let all: Vec<Entry> = lookup_either_case(pack, word)
        .into_iter()
        .filter(|entry| same_word(&entry.lemma, word))
        .collect();
    let mut entries: Vec<Entry> = all
        .iter()
        .filter(|entry| same_part(&entry.pos, pos))
        .cloned()
        .collect();
    // A word of grammar as whichever kind of one the reader's dictionary files it as: German
    // "dieser" is a pronoun there, and Spanish "esta", the determiner, is "diese".
    if entries.is_empty() && by_kind(pos) <= 1 {
        entries = all
            .into_iter()
            .filter(|entry| by_kind(&entry.pos) <= 1)
            .collect();
    }
    wanted
        .iter()
        .find_map(|wanted| {
            entries
                .iter()
                .flat_map(|entry| entry.forms.iter())
                .flat_map(|form| {
                    form.label
                        .split("; ")
                        .map(move |label| (form, words_of(label)))
                })
                .filter(|(_, label)| wanted.iter().all(|word| label.iter().any(|it| it == word)))
                .filter(|(_, label)| !label.iter().any(|it| ODD_FORMS.contains(&it.as_str())))
                .filter(|(form, _)| !form.spelling.contains(' '))
                .min_by_key(|(_, label)| {
                    label
                        .iter()
                        .filter(|it| {
                            !wanted.contains(&it.as_str()) && !PLAIN.contains(&it.as_str())
                        })
                        .count()
                })
                .map(|(form, label)| {
                    // Only another case where none was asked for: the plain form is then the
                    // word itself, whose row the pack leaves out for repeating it. German
                    // "Sprecher" is its own plural, and the table's one plural row is
                    // "Sprechern", the dative.
                    const OBLIQUE: [&str; 3] = ["genitive", "dative", "accusative"];
                    let oblique = label.iter().any(|it| OBLIQUE.contains(&it.as_str()))
                        && !wanted.iter().any(|it| OBLIQUE.contains(it));
                    if oblique {
                        word.to_string()
                    } else {
                        form.spelling.clone()
                    }
                })
        })
        // A pronoun's case, where its table's row does not say it in words the dump reads, by the
        // note of each form: German "ihr" lists "euch" in a row it cannot read, and "euch" is
        // "accusative and dative of ihr".
        .or_else(|| {
            let cases: Vec<String> = place
                .iter()
                .filter(|it| ["nominative", "accusative", "dative", "genitive"].contains(it))
                .map(|it| it.to_string())
                .collect();
            (by_kind(pos) == 1 && !cases.is_empty())
                .then(|| in_case_of(pack, word, &cases, pos))
                .flatten()
        })
}

/// An English sense that is a word or two rather than a definition - "An error.", "To
/// preserve." - as that word.
fn synonym(gloss: &str) -> Option<String> {
    if crate::annotate::about_grammar(gloss) {
        return None;
    }
    let head = gloss.split('(').next()?.trim().trim_end_matches('.').trim();
    let words: Vec<&str> = head.split_whitespace().collect();
    let words: Vec<&str> = match words.first().map(|w| w.to_lowercase()) {
        Some(first) if ["a", "an", "the", "to"].contains(&first.as_str()) => words[1..].to_vec(),
        _ => words,
    };
    (!words.is_empty() && words.len() <= 2 && !head.contains([',', ';']))
        .then(|| words.join(" ").to_lowercase())
}

/// What a sense means, where it can be looked for in another language: the sense itself, or
/// where it is a note about grammar, the meaning it ends with - "nominative masculine singular
/// definite article, the", "dative masculine/neuter singular of der: the". A German article is
/// filed that way, and skipped as grammar it reached no Spanish word at all.
fn meaning_of(gloss: &str) -> Option<String> {
    if !crate::annotate::about_grammar(gloss) {
        return Some(gloss.to_string());
    }
    let short = |part: &str| {
        !part.is_empty()
            && part.split_whitespace().count() <= 3
            && !crate::annotate::about_grammar(part)
    };
    // The one it starts with, where that is a meaning: "él" is "he, him, masculine personal
    // third person subject and disjunctive pronoun", and read as nothing but grammar it was no
    // answer to "he", and German "er" was "ella"; "du" is "you (singular familiar), thou".
    let head = gloss.split([',', ';', '(']).next().unwrap_or("").trim();
    if short(head) {
        return Some(head.to_string());
    }
    // Or what it says the word it is a form of means, in quotation marks: "esto" is "neuter
    // singular of este (“this”)".
    if let Some((_, quoted)) = gloss.split_once('“') {
        // A list of them too: "al" is "contraction of a + el, literally “at the, to the”".
        if let Some((meant, _)) = quoted.split_once('”') {
            if meant.split([',', ';']).all(|each| short(each.trim())) {
                return Some(meant.trim().to_string());
            }
        }
    }
    // Or the first after it that is one, after a colon, a comma or a full stop: Italian "a"
    // is "Indicates the indirect object. to", and German "sich" "Reflexive pronoun of the
    // third person singular or plural: herself, himself, itself, ...", which read by its last
    // part was nothing.
    gloss
        .trim_end_matches('.')
        .split(". ")
        .flat_map(|part| part.split([':', ',', ';']))
        .skip(1)
        .map(|part| part.trim().trim_end_matches('.'))
        .find(|part| short(part))
        .map(str::to_string)
}

/// The English word a definition says the word is translated with: French "pas" is "The most
/// common adverb of negation in French, typically translating into English as not, don't,
/// doesn't, etc.", which is "not".
fn rendered_as(gloss: &str) -> Option<String> {
    let lowered = gloss.to_lowercase();
    let at = [
        "into english as ",
        "translated as ",
        "translates as ",
        "translating as ",
    ]
    .iter()
    .find_map(|marker| lowered.find(marker).map(|at| at + marker.len()))?;
    let term = lowered[at..]
        .split([',', ';', '.', '('])
        .next()?
        .trim()
        .trim_matches(['"', '“', '”']);
    (!term.is_empty() && term.split_whitespace().count() <= 3).then(|| term.to_string())
}

/// Whether two parts of speech are the same kind of word, as two dictionaries file them: one
/// calls "the" a determiner and another calls "el" an article.
fn same_part(one: &str, other: &str) -> bool {
    fn kind(pos: &str) -> &str {
        match pos {
            "article" | "det" => "det",
            other => other,
        }
    }
    kind(one) == kind(other)
}

/// Whether an entry is a piece of a word rather than a word: an ending or a beginning, which
/// a table can list and a reader can never be handed. "to" marking an infinitive is listed
/// in Spanish as the endings "-ar", "-er" and "-ir", and was "-a" on a hundred and thirty-nine
/// of a thousand lines.
fn is_affix(entry: &Entry) -> bool {
    matches!(
        entry.pos.as_str(),
        "suffix" | "prefix" | "affix" | "infix" | "interfix" | "circumfix"
    ) || entry.lemma.starts_with('-')
        || (entry.lemma.ends_with('-') && entry.lemma.chars().count() > 1)
}

/// Whether an entry is a reading nobody means in ordinary text: a letter or a symbol, only a
/// pointer to how another word is or once was spelled, or a word every sense of which the dictionary marks
/// as dialectal, obsolete, slang and the like.
fn is_minor(entry: &Entry) -> bool {
    if by_kind(&entry.pos) == 3 && entry.pos != "name" && entry.pos != "intj" {
        return true;
    }
    if entry.senses.is_empty() {
        return false;
    }
    // A letter's name filed as a noun: French "a" is "a, the name of the Latin-script letter
    // A", which answers Spanish "a", and how often Spanish says "a", the preposition, made
    // the letter what "il a" meant.
    if entry
        .senses
        .iter()
        .all(|sense| names_a_letter(&sense.gloss))
    {
        return true;
    }
    let spelled_elsewhere = entry.senses.iter().all(|sense| {
        let gloss = sense.gloss.to_lowercase();
        crate::annotate::about_grammar(&gloss)
            && ["spelling of", "obsolete form of", "archaic form of"]
                .iter()
                .any(|note| gloss.contains(note))
    });
    let unusual = entry.senses.iter().all(|sense| {
        sense
            .marks
            .iter()
            .any(|mark| SELDOM.contains(&mark.as_str()))
    });
    spelled_elsewhere || unusual
}

/// The word a note about a form says it is a form of: "nominative/accusative plural of mein" is
/// "mein". Only for a note that is nothing but that, since "of" in a meaning is any "of".
pub(crate) fn form_of_word(gloss: &str) -> Option<String> {
    if gloss.contains(':') || !crate::annotate::about_grammar(gloss) {
        return None;
    }
    let (gloss, _) = joined(gloss);
    // Not what follows it: "Alternative form of further. (See also the usage notes at
    // further.)" points at "further".
    let gloss = gloss
        .split(". ")
        .next()
        .unwrap_or(gloss)
        .split(" (")
        .next()
        .unwrap_or(gloss);
    let (label, word) = gloss.rsplit_once(" of ")?;
    // The label is a few names of a form, never a sentence: "used to express the future
    // tense, sometimes with an implication of volition" is a definition.
    if label.contains(',') || label.split_whitespace().count() > 6 {
        return None;
    }
    let word = word.trim().trim_end_matches('.');
    (!word.is_empty() && !word.contains(' ')).then(|| word.to_string())
}

/// A form of [lemma] in the reader's language, where a sense of the lemma quotes what the form
/// means: "hay" is "there is", "es gibt". The line's word for it first.
fn form_said_by_lemma<D: AsRef<[u8]>>(
    lemma: &Entry,
    spelling: &str,
    line: Option<&str>,
    other: &Pack<D>,
) -> Option<String> {
    let english = lemma
        .senses
        .iter()
        .find_map(|sense| meant_as_form(&sense.gloss, spelling))?;
    let asked = vec![(english, Some(lemma.pos.clone()))];
    line.and_then(|line| in_line(&asked, other, line))
        .or_else(|| glossed_as(&asked, None, other, 1).into_iter().next())
}

/// The English a sense quotes for one of its word's forms, by the form named after it in
/// parentheses: "to exist; there be; “there is”, “there are” (hay)" says "hay" is "there is".
fn meant_as_form(gloss: &str, spelling: &str) -> Option<String> {
    let named = format!("({spelling})");
    let at = gloss.find(&named)?;
    let before = &gloss[..at];
    let run = before.rsplit(';').next().unwrap_or(before);
    let (_, quoted) = run.split_once('“')?;
    let (meant, _) = quoted.split_once('”')?;
    let meant = meant.trim();
    (!meant.is_empty()).then(|| meant.to_string())
}

/// The form of the pronoun [theirs] whose own note says it is [cases] of it, naming no case
/// besides where one does: German "du" lists "dir", "dative of du", and "dich". Read from the
/// forms' notes rather than the rows of the pronoun's table, which the dump reads least.
fn in_case_of<D: AsRef<[u8]>>(
    pack: &Pack<D>,
    theirs: &str,
    cases: &[String],
    pos: &str,
) -> Option<String> {
    lookup_either_case(pack, theirs)
        .into_iter()
        .filter(|it| same_word(&it.lemma, theirs) && same_part(&it.pos, pos))
        .flat_map(|it| it.forms.into_iter().map(|form| form.spelling))
        .filter_map(|form| Some((case_named(pack, &form, theirs, cases)?, form)))
        .min_by_key(|(fit, _)| *fit)
        .map(|(_, form)| form)
}

/// How well [form]'s own note says it is [cases] of [theirs], best first when sorted: the
/// most of those cases one of its notes names, then the fewest others. "dir" is "dative of
/// du"; "euch", accusative and dative, meets Spanish "les", "dative of ustedes", in one.
fn case_named<D: AsRef<[u8]>>(
    pack: &Pack<D>,
    form: &str,
    theirs: &str,
    cases: &[String],
) -> Option<(std::cmp::Reverse<usize>, usize)> {
    lookup_either_case(pack, form)
        .iter()
        .filter(|it| same_word(&it.lemma, form))
        .flat_map(|it| it.senses.iter())
        .filter_map(|sense| case_of(&sense.gloss))
        .filter(|(_, of)| of.iter().any(|word| same_word(word, theirs)))
        .map(|(named, _)| {
            let shared = cases.iter().filter(|it| named.contains(it)).count();
            (std::cmp::Reverse(shared), named.len() - shared)
        })
        .filter(|(std::cmp::Reverse(shared), _)| *shared > 0)
        .min()
}

/// The cases a pronoun's note says it is of other pronouns, and those: German "euch" is
/// "accusative and dative of ihr; you, yourselves", Spanish "te" "dative of tú and vos: to
/// you". Only a note that names nothing but cases before its "of".
fn case_of(gloss: &str) -> Option<(Vec<String>, Vec<String>)> {
    const CASES: [&str; 5] = [
        "nominative",
        "accusative",
        "dative",
        "genitive",
        "prepositional",
    ];
    // In any part of the gloss: Spanish "os" is "you, to you, for you; dative and accusative
    // of vosotros".
    gloss.split([':', ';']).find_map(|note| {
        let note = note.trim().trim_end_matches('.');
        let (label, of) = note.split_once(" of ")?;
        let named = words_of(label);
        if !named
            .iter()
            .all(|it| CASES.contains(&it.as_str()) || it == "and" || it == "or")
        {
            return None;
        }
        let cases: Vec<String> = named
            .into_iter()
            .filter(|it| CASES.contains(&it.as_str()))
            .collect();
        let words: Vec<String> = of
            .split(" and ")
            .flat_map(|it| it.split(" or "))
            .map(|it| it.trim().to_string())
            .filter(|it| !it.is_empty() && !it.contains(' '))
            .collect();
        (!cases.is_empty() && !words.is_empty()).then_some((cases, words))
    })
}

/// A note about a form with a pronoun written onto its end, and that pronoun: Spanish
/// "bañarme" is filed as "infinitive of bañar combined with me", which is the infinitive of
/// bañar, with "me".
pub(crate) fn joined(gloss: &str) -> (&str, Option<&str>) {
    match gloss.split_once(" combined with ") {
        Some((form, with)) => {
            let with = with.trim().trim_end_matches('.');
            (form, (!with.is_empty()).then_some(with))
        }
        None => (gloss, None),
    }
}

/// The words a gloss says its entry is a spelling of: "Eye dialect spelling of have and 've,
/// chiefly in depictions of colloquial speech." is "have" and "'ve".
fn spelled_as(gloss: &str) -> Vec<String> {
    let lower = gloss.to_lowercase();
    let Some(at) = lower.find("spelling of ") else {
        return Vec::new();
    };
    let named = &gloss[at + "spelling of ".len()..];
    let named = named.split([',', ';', ':', '(']).next().unwrap_or("");
    named
        .trim_end_matches('.')
        .split(" and ")
        .flat_map(|part| part.split(" or "))
        .map(|word| word.trim().to_string())
        .filter(|word| !word.is_empty() && !word.contains(' '))
        .collect()
}

/// Look one word up.
pub fn look_up<D: AsRef<[u8]>>(
    spelling: &str,
    source: &Lang,
    target: &Lang,
    open: &Open<D>,
) -> Answer {
    read_in_context(spelling, None, source, target, open)
}

/// The words of a line, around the one at [at], that the dictionary holds as one entry:
/// "a través de" is "through", where "través" alone is a bend, and "a lo lejos" is "in the
/// distance". The longest such run wins, from two words to [PHRASE_WORDS], as the start and
/// end (exclusive) of it in [words]. Only an entry under exactly those words, and one that is
/// more than a pointer at another word.
pub fn phrase_around<D: AsRef<[u8]>>(
    pack: &Pack<D>,
    words: &[&str],
    at: usize,
) -> Option<(usize, usize)> {
    if at >= words.len() {
        return None;
    }
    for size in (2..=PHRASE_WORDS.min(words.len())).rev() {
        let first = at.saturating_sub(size - 1);
        let last = at.min(words.len() - size);
        for start in first..=last {
            let joined = words[start..start + size].join(" ");
            let held = pack
                .lookup(&joined.to_lowercase())
                .into_iter()
                .any(|entry| {
                    same_word(&entry.lemma, &joined)
                        && entry.senses.iter().any(|sense| {
                            !sense.marks.iter().any(|mark| {
                                mark == "form-of"
                                    || mark == "alt-of"
                                    || GONE.contains(&mark.as_str())
                            })
                        })
                });
            if held {
                return Some((start, start + size));
            }
        }
    }
    // Or a pronoun and the verb it goes with, which the dictionary does not hold as one.
    crate::expression::around(pack, words, at)
}

/// The most words a phrase the dictionary holds is looked for as.
const PHRASE_WORDS: usize = 5;

/// Where the words around the one at [at] are an expression the reader means, as the start and
/// end (exclusive) of it in [words]; nothing where the word is meant alone.
///
/// A dictionary holds runs of words as one, "a través de" is "through" and "you're right" is
/// "tener razón", and as often they are not meant together: "del brazo" is arm in arm, and
/// "debajo del brazo" is under the arm. So an expression is meant where the line translated,
/// [Open::said], says one of its meanings, in any form of its words ("Tienes razón" says "tener
/// razón"), and says something other than the word alone does; and a pronoun and its verb read
/// as one ("me gusta") are one whatever the line says, since the rule that joins them is the
/// grammar's. Read in its own language, a word has no meaning a line could say, and the
/// expression stands. With no line yet, the word alone.
pub fn meant_around<D: AsRef<[u8]>>(
    words: &[&str],
    at: usize,
    source: &Lang,
    target: &Lang,
    open: &Open<D>,
) -> Option<(usize, usize)> {
    let (start, end) = phrase_around(open.source?, words, at)?;
    let phrase = words[start..end].join(" ");
    let before = |at: usize| at.checked_sub(1).map(|it| words[it]);
    let looked = card_in_context(&phrase, before(start), source, target, open);
    if looked.pos.as_deref() == Some("expression") || source == target {
        return Some((start, end));
    }
    let said = open.said.filter(|it| !it.is_empty())?;
    let alone = card_in_context(words[at], before(at), source, target, open);
    let first = |says: &[String]| says.first().map(|it| it.to_lowercase()).unwrap_or_default();
    let same = first(&looked.says) == first(&alone.says);
    (!same && says_in(&looked.says, said, open.target)).then_some((start, end))
}

/// Whether a translated line says one of the meanings in [says]: each word of it as a word of
/// the line or the start of one ("Arm" in "unter dem Arm", "Arme" for "Arm"), or as a word the
/// line has in another form, which [wanted]'s dictionary says is a form of it. Any of the
/// meanings: "a través de" is "across" first and "through" in "He looked through the window".
fn says_in<D: AsRef<[u8]>>(says: &[String], line: &str, wanted: Option<&Pack<D>>) -> bool {
    let words: Vec<String> = line
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_string)
        .collect();
    // Each word of a meaning by its own stem.
    let said = |part: &str| {
        let length = part.chars().count();
        let stem: String = part.chars().take(length.saturating_sub(2).max(4)).collect();
        words
            .iter()
            .any(|word| word == part || (length >= 5 && word.starts_with(&stem)))
    };
    // What each of the line's words is a form of, looked up once and only where it is needed.
    let mut lemmas: Option<Vec<String>> = None;
    let meanings = says
        .iter()
        .flat_map(|it| it.split([',', ';', '/']))
        .map(str::trim)
        .filter(|it| !it.is_empty());
    for meaning in meanings {
        let lowered = meaning.to_lowercase();
        let missing: Vec<&str> = lowered
            .split_whitespace()
            .filter(|part| !said(part))
            .collect();
        if missing.is_empty() {
            return true;
        }
        let Some(wanted) = wanted else { continue };
        let lemmas = lemmas.get_or_insert_with(|| {
            words
                .iter()
                .filter_map(|word| crate::expression::lemma_of(wanted, word))
                .map(|lemma| lemma.to_lowercase())
                .collect()
        });
        if missing
            .iter()
            .all(|part| lemmas.iter().any(|lemma| lemma == part))
        {
            return true;
        }
    }
    false
}

/// What a card says about a word, knowing the word before it: the word read in context, or
/// where the word before it is a pronoun that makes one expression with it ("Me" before
/// "gusta"), that expression. The card's alone: the page draws over the word itself, and an
/// expression's sound and meaning drawn over one of its words would be the other word's too.
pub fn card_in_context<D: AsRef<[u8]>>(
    spelling: &str,
    before: Option<&str>,
    source: &Lang,
    target: &Lang,
    open: &Open<D>,
) -> Answer {
    if let Some(before) = before.filter(|it| !it.is_empty() && !spelling.contains(' ')) {
        if let Some(answer) =
            crate::expression::read(&format!("{before} {spelling}"), source, target, open)
        {
            return answer;
        }
    }
    read_in_context(spelling, before, source, target, open)
}

/// Look one word up, knowing the word before it.
///
/// A spelling that is several words is decided by what surrounds it. The neighbour is the
/// signal that works in every language: a determiner is followed by a noun, an infinitive
/// marker by a verb. Where it decides, the card leads with that reading and offers the others
/// quietly; where it does not, the reader is asked, because a wrong word wearing a
/// dictionary's authority is what the whole cascade is shaped to avoid.
pub fn read_in_context<D: AsRef<[u8]>>(
    spelling: &str,
    before: Option<&str>,
    source: &Lang,
    target: &Lang,
    open: &Open<D>,
) -> Answer {
    // A pronoun and a verb read as one, which the dictionary holds as two words.
    if spelling.contains(' ') {
        if let Some(answer) = crate::expression::read(spelling, source, target, open) {
            return answer;
        }
    }
    let answer = read_found(spelling, before, source, target, open);
    in_its_own_words(answer, source, target, open)
}

/// A word read in its own language, defined in it where the host holds what its Wiktionary
/// says ([Open::defines]): "pensó", read by a reader of Spanish, is what "pensar" is in
/// Spanish, rather than its English gloss, which is a translation they did not ask for.
fn in_its_own_words<D: AsRef<[u8]>>(
    mut answer: Answer,
    source: &Lang,
    target: &Lang,
    open: &Open<D>,
) -> Answer {
    let Some(defines) = open.defines else {
        return answer;
    };
    if source != target {
        return answer;
    }
    let lemma = answer
        .lemma
        .clone()
        .unwrap_or_else(|| answer.spelling.clone());
    let own = own_words(defines, &lemma, answer.pos.as_deref().unwrap_or(""));
    if !own.is_empty() {
        answer.says = own;
    }
    // And each other word the spelling can be, which the card names by what it means.
    for reading in &mut answer.readings {
        let own = own_words(defines, &lemma, reading.pos.as_deref().unwrap_or(""));
        if !own.is_empty() {
            reading.says = own;
        }
    }
    answer
}

/// What [defines] says [lemma] is, as the kind of word [pos] is where it has that one.
fn own_words<D: AsRef<[u8]>>(defines: &Pack<D>, lemma: &str, pos: &str) -> Vec<String> {
    let mut entries = defines.lookup(lemma);
    if entries.is_empty() {
        entries = defines.lookup(&lemma.to_lowercase());
    }
    let same: Vec<&Entry> = entries.iter().filter(|entry| entry.pos == pos).collect();
    let chosen: Vec<&Entry> = if same.is_empty() {
        entries.iter().collect()
    } else {
        same
    };
    chosen
        .iter()
        .flat_map(|entry| entry.senses.iter().map(|sense| sense.gloss.clone()))
        .collect()
}

/// What [read_in_context] reads, before a word read in its own language is put in its words.
fn read_found<D: AsRef<[u8]>>(
    spelling: &str,
    before: Option<&str>,
    source: &Lang,
    target: &Lang,
    open: &Open<D>,
) -> Answer {
    // Read in its own language, the sentence as written is where its senses are looked for
    // (see [own_line_sense]); what follows looks for answers in another language in a
    // translated line, and is handed none.
    let own_line = (source == target).then_some(open.said).flatten();
    let unsaid;
    let open: &Open<D> = if own_line.is_some() {
        unsaid = Open {
            said: None,
            ..*open
        };
        &unsaid
    } else {
        open
    };
    let Some(pack) = open.source else {
        let state = if open.ipa_only {
            AnswerState::IpaOnly
        } else {
            AnswerState::NoPack
        };
        return Answer::nothing(state, spelling, source, target);
    };
    let mut found = lookup_either_case(pack, spelling);
    // Not a word the spelling is only an old or a dialect's form of, where it is a word of its
    // own: Italian "con" is "with", and as the obsolete apocope of "come" it was "apenas".
    // Only where that word means something itself: "podés" is filed only as a note, "voseo
    // present of poder", and poder is the word it is.
    if found.iter().any(|entry| {
        same_word(&entry.lemma, spelling)
            && !is_minor(entry)
            && entry
                .senses
                .iter()
                .any(|sense| !sense.marks.iter().any(|mark| mark == "form-of"))
    }) {
        found.retain(|entry| same_word(&entry.lemma, spelling) || !only_odd_forms(entry, spelling));
    }
    // Not a pronoun whose table lists the spelling in another person's row, or in a row the
    // dump could not read: German "euch" is listed by "er", "sie", "ich" and "wir" alike, each
    // filing the one table of every person under its own name, and read through "er" it was
    // "él". "euch" has an entry of its own.
    let in_person = |entry: &Entry| {
        same_word(&entry.lemma, spelling)
            || by_kind(&entry.pos) != 1
            || entry
                .forms
                .iter()
                .filter(|form| same_word(&form.spelling, spelling))
                .any(|form| !form.label.contains("error-") && in_own_person(entry, &form.label))
    };
    if found.iter().any(&in_person) {
        found.retain(|entry| in_person(entry));
    }
    if found.is_empty() {
        // The pack is open and does not hold the word. That is a miss for the engines, not a
        // missing pack, and the card says so differently.
        return Answer::nothing(AnswerState::None, spelling, source, target);
    }
    // The entry that is this word before one it is only a form of, and a stub that does
    // nothing but point at another entry last. The pack lists hits in the order the entries
    // were built, which is the dump's alphabetical order, so "caminar" - whose forms include
    // "camino" - came before "camino" itself, and "camino" was read as "to walk".
    // An entry that says only which form of another word it is stands for that word, where
    // the word is here to say what it means: German "meine" is filed as "nominative/accusative
    // plural of mein" and nothing more, and "mein", "my", is the reading. It takes the place
    // of the note, ahead of every other word that lists the spelling among its forms - "sein"
    // lists "meine" too.
    // Not past an entry of the spelling that means something of its own and stands as high
    // as the note does: "camino" is also filed as "first-person singular present indicative
    // of caminar", and the noun, the way, is still the word.
    let meaning_rank: Option<u8> = found
        .iter()
        .filter(|entry| {
            same_word(&entry.lemma, spelling)
                // A sense the dictionary marks as a form of another word points at that word
                // even where it says what it means: "ihre" is "her, its, their" as a form of
                // "ihr".
                && entry.senses.iter().any(|sense| {
                    (form_of_word(&sense.gloss).is_none()
                        && !crate::annotate::about_grammar(&sense.gloss)
                        && !sense.marks.iter().any(|mark| mark == "form-of"))
                        // Or says what it means in quotation marks: "esto" is "neuter singular
                        // of este (“this”)", and read through "ése" it was "jener".
                        || sense.gloss.contains('“')
                })
        })
        .map(|entry| rank_of(entry, spelling, pack.lang()))
        .min();
    // With the kind of word each note is: "popup" is filed as a noun, "alternative form of
    // pop-up", and pop-up is an adjective first. The spelling met is the noun.
    let named: Vec<(String, u8, String)> = found
        .iter()
        .filter(|entry| same_word(&entry.lemma, spelling))
        .filter(|entry| {
            meaning_rank.is_none_or(|meaning| rank_of(entry, spelling, pack.lang()) < meaning)
        })
        .flat_map(|entry| {
            let rank = rank_of(entry, spelling, pack.lang());
            entry.senses.iter().filter_map(move |sense| {
                form_of_word(&sense.gloss).map(|word| (word, rank, entry.pos.clone()))
            })
        })
        .collect();
    // The word a note names, where the lookup did not bring it; and not, beside it, a word of
    // grammar that only lists the spelling in its table: "esto" is "neuter singular of este",
    // and "aquéllas", whose table lists every demonstrative, made it "those ones".
    let grammar: Vec<(String, u8, String)> = named
        .iter()
        .filter(|(_, _, pos)| by_kind(pos) <= 1)
        .cloned()
        .collect();
    for (word, _, pos) in &grammar {
        if !found.iter().any(|entry| same_word(&entry.lemma, word)) {
            found.extend(
                lookup_either_case(pack, word)
                    .into_iter()
                    .filter(|entry| same_word(&entry.lemma, word) && same_part(&entry.pos, pos))
                    // Only one the lookup could not have brought: one whose table lists the
                    // spelling was brought, and left out for a reason ("es" is only a poetic
                    // form of "das").
                    .filter(|entry| {
                        !entry
                            .forms
                            .iter()
                            .any(|form| same_word(&form.spelling, spelling))
                    }),
            );
        }
    }
    if !grammar.is_empty() {
        found.retain(|entry| {
            same_word(&entry.lemma, spelling)
                || grammar
                    .iter()
                    .any(|(word, _, _)| same_word(word, &entry.lemma))
                || by_kind(&entry.pos) >= 2
        });
    }
    let mut said_about: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for entry in &found {
        *said_about.entry(entry.lemma.clone()).or_default() += entry.senses.len();
    }
    found.sort_by_key(|entry| {
        let own = rank_of(entry, spelling, pack.lang());
        let standing_for: Vec<&(String, u8, String)> = named
            .iter()
            .filter(|(word, _, _)| same_word(word, &entry.lemma))
            .collect();
        let rank = standing_for.iter().map(|(_, rank, _)| *rank).min();
        let kind_differs = !standing_for.iter().any(|(_, _, pos)| *pos == entry.pos);
        // Equal otherwise, in the order the spelling's own notes name them: "ve" is "present
        // indicative of ver" before "imperative of ir", and is "sieht" far more than "geh".
        let named_at = named
            .iter()
            .position(|(word, _, pos)| same_word(word, &entry.lemma) && *pos == entry.pos)
            .unwrap_or(usize::MAX);
        // Equal otherwise, the word its dictionary says more about, which is the word met more:
        // "Easy" heading a title is the adjective, with seven senses, not the radio code word
        // for the letter E, with one. Counted by word, so one word's entries keep the order
        // the dictionary gives them.
        let said = std::cmp::Reverse(said_about.get(&entry.lemma).copied().unwrap_or(0));
        match rank {
            Some(rank) => (own.min(rank), false, kind_differs, named_at, said),
            None => (own, true, false, named_at, said),
        }
    });

    // With the line translated, each entry leads with the sense the line is about: "banco" on
    // a line about a bench is the bench, though the dictionary lists the bank first.
    let found: Vec<Entry> = match open.said {
        Some(said) => found
            .into_iter()
            .map(|entry| sense_in_line(entry, said, spelling, source, target, pack, open))
            .collect(),
        None => found,
    };
    // Only the ordinary words, where there is one. A spelling the dictionary also files as a
    // letter, a braille cell, another alphabet's spelling of it, or a word nobody uses any more
    // is not a second word a reader could have meant: English "and" is a conjunction, and the
    // dialectal "breath", the obsolete "envy" and the Shavian spelling beside it made every
    // "and" a question and filled its card.
    // Nor is the word such a spelling points at, where it comes up only through that pointer:
    // English "of" is also filed as an eye-dialect spelling of "have and 've", and "'ve" itself
    // came back under "of" beside the preposition - "of" was drawn as "haben".
    let pointed: Vec<String> = found
        .iter()
        .filter(|entry| same_word(&entry.lemma, spelling) && is_minor(entry))
        .flat_map(|entry| {
            entry
                .senses
                .iter()
                .flat_map(|sense| spelled_as(&sense.gloss))
        })
        .collect();
    let found: Vec<Entry> = found
        .into_iter()
        .filter(|entry| {
            same_word(&entry.lemma, spelling)
                || !pointed.iter().any(|word| same_word(word, &entry.lemma))
        })
        .collect();
    let found: Vec<Entry> = if found.iter().any(|entry| !is_minor(entry)) {
        found.into_iter().filter(|entry| !is_minor(entry)).collect()
    } else {
        found
    };
    let mut answers: Vec<Answer> = found
        .iter()
        .map(|entry| {
            resolve_one(
                spelling,
                entry,
                source,
                target,
                pack,
                open.target,
                open.said,
                before,
                open.in_reader,
            )
        })
        .collect();
    if tracing() {
        eprintln!("TRACE {spelling}: notes stand for {named:?}");
        eprintln!("TRACE {spelling}: entries in order");
        for (entry, answer) in found.iter().zip(&answers) {
            eprintln!(
                "TRACE   {} {} rank={} says={:?} first={:?}",
                entry.lemma,
                entry.pos,
                rank_of(entry, spelling, pack.lang()),
                answer.says,
                entry.senses.first().map(|sense| &sense.gloss),
            );
        }
    }
    // The words the spelling is only the imperative of, which in running text it is seldom:
    // "sé" is "I know" far more often than "be!", and "ve" "he sees" more than "go!".
    let only_commanded: Vec<String> = found
        .iter()
        .filter(|entry| !same_word(&entry.lemma, spelling))
        .filter(|entry| {
            let labels: Vec<&String> = entry
                .forms
                .iter()
                .filter(|form| same_word(&form.spelling, spelling))
                .map(|form| &form.label)
                .collect();
            !labels.is_empty() && labels.iter().all(|label| label.contains("imperative"))
        })
        .map(|entry| entry.lemma.clone())
        .collect();
    // A form reached through its lemma borrows none of the lemma's transcription, but where
    // the dictionary has an entry for the spelling itself - "Tiere", "nominative plural of
    // Tier" - that entry says how it is said, and the voice standing in for it was the
    // machine contradicting the dictionary.
    if let Some(own) = found
        .iter()
        .find(|entry| same_word(&entry.lemma, spelling) && !entry.ipa.is_empty())
    {
        for answer in answers.iter_mut().filter(|answer| answer.ipa.is_empty()) {
            answer.ipa = own.ipa.clone();
            answer.ipa_said_in = said_in_of(own);
            answer.narrow = narrow_of(own);
            answer.symbols = crate::symbols::explain(&own.ipa[0]);
        }
    }
    // How this reader's accent says it, decided here so that the inline layer, the card, the
    // lens and the audio cannot show four different transcriptions of the same word.
    //
    // An accent is two things and this is where they meet. Where its own pack holds the word,
    // that reading wins outright and no rule touches it: the data already is the accent, and
    // shifting it again would move a sound the dictionary put there deliberately. Where the
    // pack says nothing - which is most of a vocabulary, since a pack of a few thousand words
    // is what a dictionary tags for a country - the rule stands in, because a rule reaches
    // every word including the ones no data set lists.
    //
    // A language's own accent is its dictionary's reading, which is already what was answered:
    // read as an accent, its pack would put its first entry's sound on every reading of a word.
    //
    // And the card names the accent of what it shows, never just the one the reader chose: a
    // reading the dictionary labels with another accent is shown as that accent's, and one
    // nobody labelled, with no rule to shift it, is named by its language alone.
    let wanted = open.accent;
    let default = crate::accent_table::default_of(&source.0);
    let said = (!wanted.is_empty() && wanted != source.0)
        .then_some(open.accent_pack)
        .flatten()
        .and_then(|pack| {
            lookup_either_case(pack, spelling)
                .into_iter()
                .next()
                .or_else(|| {
                    lookup_either_case(pack, &answers[0].lemma.clone().unwrap_or_default())
                        .into_iter()
                        .next()
                })
        })
        .map(|entry| entry.ipa)
        .filter(|ipa| !ipa.is_empty());
    for answer in answers.iter_mut() {
        if answer.ipa.is_empty() {
            continue;
        }
        if let Some(ipa) = &said {
            answer.ipa = ipa.clone();
            answer.ipa_said_in = vec![vec![format!("{wanted}:0")]; ipa.len()];
            answer.narrow = None;
            answer.said_in = Some(wanted.to_string());
        } else {
            answer.said_in = in_accent(answer, wanted, &source.0, default, spelling);
        }
        answer.symbols = answer
            .ipa
            .first()
            .map(|ipa| crate::symbols::explain(ipa))
            .unwrap_or_default();
    }
    // Read in its own language, the sense its sentence is about, where one alone shares words
    // with it, leads, and its word with it.
    let mut own_decided = false;
    if let Some(line) = own_line {
        if let Some(at) = own_line_sense(&mut answers, line, spelling) {
            answers.swap(0, at);
            own_decided = true;
        }
    }
    // The commonest word first, which the dump lists first, so a reader who does not choose
    // still gets the likely one.
    let first = answers.remove(0);
    if answers.is_empty() {
        return with_noted_form(first, pack, open);
    }
    // Several words under one spelling. What the word before it makes likely decides, where
    // it decides clearly; otherwise the card shows the readings and the reader picks, because
    // guessing would be the confident wrong answer again.
    let mut all: Vec<Answer> = std::iter::once(first).chain(answers).collect();
    // The first confident signal decides. A classifier trained on how this word is really used
    // outranks a rule about parts of speech; where it says nothing, the rule still has its say.
    // Strongest first. What the translator made of the whole sentence outranks both tables:
    // it read the sentence, and they read a word and its neighbour.
    // Only with a translated line to look for them in: building every reading's words is the
    // costly part of reading a word in context, and without the line nothing reads them.
    let meant: Vec<Vec<Vec<String>>> = match open.said {
        Some(said) if !said.trim().is_empty() => all
            .iter()
            .map(|answer| meant_words(&answer.says, answer.pos.as_deref(), target, pack, open))
            .collect(),
        _ => Vec::new(),
    };
    let verbs: Vec<bool> = all
        .iter()
        .map(|answer| answer.pos.as_deref() == Some("verb"))
        .collect();
    // How well each reading's definitions fit what its word in the line is defined as, for
    // readings the line reached through the same word: every noun of "bank" reaches "orilla",
    // which its own dictionary calls a river's edge, and the bank of a river is the one.
    // Each reading leads with its sense that fits best.
    let fits: Vec<usize> = match (open.said, open.target) {
        (Some(said), Some(other)) if !said.trim().is_empty() && !meant.is_empty() => all
            .iter_mut()
            .map(|answer| lead_with_fitting_sense(answer, other, spelling))
            .collect(),
        _ => Vec::new(),
    };
    // The words the spelling's own entries say it is a form of: "dogs" is "plural of dog".
    let noted: Vec<String> = found
        .iter()
        .filter(|entry| same_word(&entry.lemma, spelling))
        .flat_map(|entry| {
            entry
                .senses
                .iter()
                .filter_map(|sense| form_of_word(&sense.gloss))
        })
        .collect();
    // Where no reading's own words are in the line, the line's words by what they mean: the
    // one reading whose definitions share words with one of them, and that word its answer.
    let by_meaning = match (open.said, open.target) {
        (Some(said), Some(other))
            if !said.trim().is_empty()
                && !meant.is_empty()
                && !meant
                    .iter()
                    .flatten()
                    .any(|words| holds(&normalised(said), words)) =>
        {
            chosen_by_line_meaning(&all, other, said, spelling)
        }
        _ => None,
    };
    if let Some((at, word)) = &by_meaning {
        let says = &mut all[*at].says;
        says.retain(|had| !same_word(had, word));
        says.insert(0, word.clone());
    }
    // A capitalised spelling that is also a word of grammar in small letters is that word: in
    // a language that capitalises nouns, "Es" starting a sentence is "es", "it", and the nouns
    // spelled so - E-flat, the id - are words of music and psychology. "Es" was "cédula" on
    // forty-five of a thousand lines, and "Er" "macho".
    let little_capital = spelling.chars().next().is_some_and(char::is_uppercase)
        && all.first().and_then(|first| first.pos.as_deref()) == Some("noun")
        && capitalises_nouns(&source.0);
    let little_capital = little_capital
        .then(|| {
            all.iter().position(|answer| {
                answer.pos.as_deref().is_some_and(|pos| by_kind(pos) <= 1)
                    && answer
                        .lemma
                        .clone()
                        .unwrap_or_else(|| answer.spelling.clone())
                        .chars()
                        .next()
                        .is_some_and(char::is_lowercase)
            })
        })
        .flatten();
    let decided = own_decided
        .then_some(0)
        .or(little_capital)
        .or_else(|| {
            // Not from one word of grammar to another: every German line has a "das" and a
            // "die" in it, and "Esto es" was read as "aquéllas", "those ones", for its "Das".
            // An English one, though, is told apart by the line: "content to the Internet" is
            // the preposition, "a", and not the infinitive's "que" the line never says.
            let grammar = |answer: &Answer| by_kind(answer.pos.as_deref().unwrap_or("")) <= 1;
            chosen_by_translation(&meant, &verbs, &fits, open.said)
                .filter(|at| !seldom(&all[*at]) || all.iter().all(seldom))
                .filter(|at| source.0 == "en" || !(grammar(&all[0]) && grammar(&all[*at])))
        })
        .or_else(|| by_meaning.as_ref().map(|(at, _)| *at))
        .or_else(|| chosen_by_training(&all, spelling, before, open))
        // One reading's answer met far more often than any other's outweighs the word before
        // it: "from someone" is a preposition before a pronoun, and read as one before a noun
        // it was "a person of importance". Not for an English word, whose readings are told
        // apart by the dictionary's own join rather than a word of the reader's: how often
        // German says "anzünden" says nothing about whether "light" is the verb, and ranked
        // that way "can" was "einmachen" and "rock" was "wiegen".
        // Not past a contraction, which says the words it contracts rather than a word of its
        // own: Italian "alla" is "a la", and "con" from the preposition "al" was met more.
        .or_else(|| {
            let contraction = all.first().is_some_and(names_its_parts);
            (source.0 != "en" && !contraction)
                .then(|| commonest_answer(&all, open))
                .flatten()
                .filter(|at| {
                    !all[*at]
                        .lemma
                        .as_ref()
                        .is_some_and(|lemma| only_commanded.contains(lemma))
                })
        })
        // Between an English spelling's little words, though, it does: those are on every
        // line in both languages, and "but" the conjunction is "pero", met far more than
        // "excepto", the preposition the dictionary lists first; "yet" is "aún" far more
        // than "no obstante".
        .or_else(|| {
            (source.0 == "en")
                .then(|| commonest_little_word(&all, open))
                .flatten()
        })
        // An English spelling that is both a word and a form of another is the form where the
        // other word is met far more in English itself: "landed" is "land" in the past far
        // more often than it is the adjective, while "left" stays open, since the direction is
        // met nearly as often as the rest of "leave".
        // Not a word of grammar, though: "as" is also the plural of the letter "a", which is
        // met far more than "as", and read as that the conjunction was "A".
        .or_else(|| {
            let little = all
                .first()
                .and_then(|first| first.pos.as_deref())
                .is_some_and(|pos| by_kind(pos) == 0);
            (source.0 == "en" && !little)
                .then(|| form_met_more(&all, open))
                .flatten()
        })
        // A noun only ever plural that is first of all slang is what a plural also means
        // rather than the plural itself: "dogs", feet, beside "plural of dog".
        .or_else(|| plural_of_its_own(&all, &noted))
        .or_else(|| chosen_by_neighbour(&all, before, pack))
        // With nothing else to go on, a word that is a word of grammar is that word: "the" is
        // the article, not the adverb of "the more the merrier". Not one the reader's language
        // has no word for, beside a reading it has one for: a word of grammar is on every line
        // and every language says it, while "choose" filed as a conjunction is the
        // mathematician's "n choose k", and led every card on the verb.
        .or_else(|| {
            let first = all.first()?;
            let grammar = first.pos.as_deref().is_some_and(|pos| by_kind(pos) == 0);
            if !grammar {
                return None;
            }
            let translating = open.target.is_some() && target.0 != source.0;
            // A contraction says the words it contracts, which its card draws part by part:
            // Italian "al" is "a" and "il", where "al" the preposition is "con".
            if translating && first.says.is_empty() && !names_its_parts(first) {
                // Of its own kind first: Italian "gli" the article says nothing of its own, and
                // the article "i" it is a form of is "los", where the pronoun "gli" is "le".
                return all
                    .iter()
                    .position(|answer| !answer.says.is_empty() && answer.pos == first.pos)
                    .or_else(|| all.iter().position(|answer| !answer.says.is_empty()));
            }
            Some(0)
        });
    if tracing() {
        eprintln!(
            "TRACE {spelling}: line meaning {:?}, little capital {little_capital:?}, by training {:?}, commonest {:?}, by neighbour {:?}, decided {decided:?}",
            by_meaning,
            chosen_by_training(&all, spelling, before, open),
            commonest_answer(&all, open),
            chosen_by_neighbour(&all, before, pack),
        );
    }
    if let Some(at) = decided {
        all.swap(0, at);
    }
    let mut first = all.remove(0);
    // A spelling that is a word of its own is not also every word whose table lists it: "Sie"
    // is she, they and the polite you, and the German pronoun tables list it under "er", "ich"
    // and "wir" too. Those come up through another word's forms, and where the spelling has
    // a meaning of its own of that kind, they are that table talking, not another word.
    let own: Vec<Option<String>> = std::iter::once(&first)
        .chain(all.iter())
        .filter(|answer| answer.lemma.is_none() && !crate::annotate::only_grammar(&answer.glosses))
        .map(|answer| answer.pos.clone())
        .collect();
    // Except the word the spelling's own entry says it is a form of: beside a plural-only noun
    // of its own, the slang for feet, "dogs" dropped as table talk made every dog "perrería".
    all.retain(|answer| {
        answer.lemma.is_none()
            || !own.contains(&answer.pos)
            || answer
                .lemma
                .as_deref()
                .is_some_and(|lemma| noted.iter().any(|word| same_word(word, lemma)))
    });
    first.readings = std::iter::once(&first)
        .chain(all.iter())
        .map(|answer| Reading {
            pos: answer.pos.clone(),
            ipa: answer.ipa.clone(),
            says: answer.says.clone(),
            glosses: answer.glosses.clone(),
            marks: answer.marks.clone(),
            examples: answer.examples.clone(),
            described: answer.described.clone(),
        })
        .collect();
    // Decided, so the card leads with it and keeps the others under the grammar line rather
    // than asking. Undecided, so it asks - but only between words that are different words:
    // see [distinct].
    // Only the readings that are words of their own, the one in front first: a note about
    // which form this is belongs to the form line, not to a list a reader chooses from.
    first.readings = distinct(&first.readings);
    if decided.is_none() && first.readings.len() >= 2 {
        first.state = AnswerState::Homograph;
    }
    with_noted_form(first, pack, open)
}

/// The reading that is the word a plural-only noun's spelling is the plural of, where that
/// noun leads with a sense nobody means in ordinary text.
fn plural_of_its_own(all: &[Answer], noted: &[String]) -> Option<usize> {
    let first = all.first()?;
    let only_plural = first.lemma.is_none()
        && !first.marks.is_empty()
        && first
            .marks
            .iter()
            .all(|marks| marks.iter().any(|mark| mark == "plural-only"))
        // And what it means first is slang or the like. "glasses", spectacles, is a plural
        // noun of its own met as often as the plural of glass, and stays first.
        && first.marks[0]
            .iter()
            .any(|mark| UNUSUAL.contains(&mark.as_str()));
    if !only_plural {
        return None;
    }
    all.iter().position(|answer| {
        answer.pos == first.pos
            && answer
                .lemma
                .as_deref()
                .is_some_and(|lemma| noted.iter().any(|word| same_word(word, lemma)))
    })
}

/// [answer] with the form its own note names, where it is only a note and its lemma's table
/// does not list it: Italian "corre" is filed as "third-person singular present indicative of
/// correre", which is the form, and "correre", "to run", said in it is "he runs".
fn with_noted_form<D: AsRef<[u8]>>(mut answer: Answer, pack: &Pack<D>, open: &Open<D>) -> Answer {
    if answer.paradigm.is_some() {
        return answer;
    }
    let Some(note) = answer.glosses.first() else {
        return answer;
    };
    let Some(lemma) = form_of_word(note) else {
        return answer;
    };
    let (note, with) = joined(note);
    let Some((named, _)) = note.rsplit_once(" of ") else {
        return answer;
    };
    let Some(place) = crate::paradigm::places(named).into_iter().next() else {
        return answer;
    };
    let pos = answer.pos.clone().unwrap_or_default();
    let Some(entry) = pack
        .lookup(&lemma)
        .into_iter()
        .find(|entry| same_word(&entry.lemma, &lemma) && entry.pos == pos)
    else {
        return answer;
    };
    let mut form = crate::paradigm::form_at(&answer.spelling, place, &entry);
    form.joined = with.map(str::to_string);
    // Only a translation is said in the form: an English word's meaning is a definition, and
    // "To provide a list of references for" said as a participle is no meaning at all.
    if answer.target.0 == "en" && answer.source != answer.target {
        // A verb with its own person's pronoun on its end is the verb used reflexively, and
        // means what the dictionary files under that: "fíjate" is "notice!", not "fix!".
        let meanings = || {
            entry
                .senses
                .iter()
                .filter(|sense| !crate::annotate::about_grammar(&sense.gloss))
        };
        let reflexive = with.is_some_and(|with| reflexive_pronoun(with, &form.place));
        if let Some(meaning) = meanings()
            .find(|sense| {
                reflexive
                    && sense
                        .marks
                        .iter()
                        .any(|mark| mark == "reflexive" || mark == "pronominal")
            })
            .or_else(|| meanings().next())
            .map(|sense| without_scope(&sense.gloss))
        {
            form.said = crate::inflect::english(meaning, &entry.pos, &form.place);
            form.bare = crate::inflect::english_bare(meaning, &entry.pos, &form.place);
            for along in &mut form.along {
                for other in &mut along.forms {
                    other.said = crate::inflect::english(meaning, &entry.pos, &other.place);
                }
            }
        }
    }
    let _ = open;
    answer.lemma = Some(entry.lemma.clone());
    answer.paradigm = Some(form);
    answer
}

/// A sense without the words that say how broad it is: Wiktionary files gustar's first sense
/// as "to like in a general sense", which said in a form came out "he likes in a general
/// sense"; the meaning is "to like".
pub(crate) fn without_scope(gloss: &str) -> &str {
    const SCOPES: [&str; 3] = [" in a general sense", " in general", " generally"];
    SCOPES
        .iter()
        .find_map(|scope| gloss.strip_suffix(scope))
        .unwrap_or(gloss)
}

/// Whether a pronoun written onto a verb is the verb's own person, which makes the verb
/// reflexive: "se" always, and "te", "me", "nos", "os" on a form of their own person -
/// "fíjate" is you noticing, where "dime" is telling me.
fn reflexive_pronoun(with: &str, place: &crate::paradigm::Place) -> bool {
    let has = |tag: &str| place.iter().any(|(value, _)| value == tag);
    match with {
        "se" => true,
        "te" => has("second-person") && has("singular"),
        "me" => has("first-person") && has("singular"),
        "nos" => has("first-person") && has("plural"),
        "os" => has("second-person") && has("plural"),
        _ => false,
    }
}

/// What form of its entry a spelling is, as the dump labels it.
///
/// A spelling is often several forms of one word, and the label a reader is owed is the
/// ordinary one: "anerkannten" is listed as a Swiss spelling of a preterite, and leading with
/// that told a reader on a German page they had met Swiss German. A spelling whose only labels
/// are a region's or another age's has no label a reader should be handed, and one the dump's
/// own parser marked as not understood is no label at all.
fn form_of(entry: &Entry, spelling: &str) -> Option<String> {
    const UNUSUAL: [&str; 7] = [
        "swiss",
        "austrian",
        "dialect",
        "archaic",
        "obsolete",
        "nonstandard",
        "alternative",
    ];
    let labels: Vec<&str> = entry
        .forms
        .iter()
        .filter(|form| same_word(&form.spelling, spelling))
        // Each place a spelling fills is a label of its own: "anda" is the present for he and
        // the command to you.
        .flat_map(|form| form.label.split("; "))
        .filter(|label| !label.is_empty() && !label.contains("error"))
        .collect();
    let ordinary = |label: &str| {
        let lowered = label.to_lowercase();
        !UNUSUAL.iter().any(|word| lowered.contains(word))
    };
    labels
        .iter()
        .find(|label| ordinary(label))
        .map(|label| label.to_string())
}

/// Whether every label an entry gives a spelling is another age's, a dialect's or a manner of
/// speaking's: "con" under Italian "come" is "alternative apocopic obsolete", and "es" under
/// German "das" "alternative informal poetic".
fn only_odd_forms(entry: &Entry, spelling: &str) -> bool {
    let labels: Vec<Vec<String>> = entry
        .forms
        .iter()
        .filter(|form| same_word(&form.spelling, spelling))
        .flat_map(|form| form.label.split("; ").map(words_of).collect::<Vec<_>>())
        .collect();
    // "Informal" beside a person is the person, not a register: Spanish tables file every tú
    // form as "informal second-person", and "puedes" was dropped as an odd form of "poder" and
    // read from its own note, which says nothing it means.
    let person = |label: &[String]| label.iter().any(|it| it.ends_with("-person"));
    !labels.is_empty()
        && labels.iter().all(|label| {
            label.iter().any(|it| {
                ODD_FORMS.contains(&it.as_str())
                    || (matches!(it.as_str(), "informal" | "poetic") && !person(label))
            })
        })
}

/// Whether the dump lists this spelling among an entry's forms only as another way of writing
/// it: "popup" under pop-up is labelled "alternative" and nothing else.
fn only_another_spelling(entry: &Entry, spelling: &str) -> bool {
    let labels: Vec<String> = entry
        .forms
        .iter()
        .filter(|form| same_word(&form.spelling, spelling))
        .flat_map(|form| {
            form.label
                .split("; ")
                .map(str::to_lowercase)
                .collect::<Vec<_>>()
        })
        .filter(|label| !label.is_empty())
        .collect();
    !labels.is_empty() && labels.iter().all(|label| label.contains("alternative"))
}

/// The readings that are different words to a reader, in order.
///
/// Not every entry a spelling reaches is another word. "ist" reaches "sein" and also its own
/// entry, which says only "third-person singular present of sein"; "Tiere" reaches "Tier" and
/// an entry saying "nominative plural of Tier"; a verb filed twice says "to be" twice. A note
/// about grammar is which form of a word this is, and two readings that answer with the same
/// word of the same kind are one word: counted as several, every inflected word on a page was
/// a card asking which of its own forms it was. The first reading stays first whatever it is,
/// since it is the one the card leads with.
fn distinct(readings: &[Reading]) -> Vec<Reading> {
    let mut kept: Vec<Reading> = Vec::new();
    for (at, reading) in readings.iter().enumerate() {
        if at > 0 && crate::annotate::only_grammar(&reading.glosses) {
            continue;
        }
        let word = |reading: &Reading| {
            (
                reading.pos.clone(),
                reading.says.first().or(reading.glosses.first()).cloned(),
            )
        };
        if kept.iter().any(|other| word(other) == word(reading)) {
            continue;
        }
        kept.push(reading.clone());
    }
    // A first reading that is itself only a note about grammar is not a word to set the
    // others against: it is the form of one of them.
    if kept.len() == 2 && crate::annotate::only_grammar(&kept[0].glosses) {
        kept.remove(0);
    }
    kept
}

/// The reading whose answer in the reader's language is met most often in running text, where
/// the pack read into counts its words and one answer is met far more than the rest.
fn commonest_answer<D: AsRef<[u8]>>(all: &[Answer], open: &Open<D>) -> Option<usize> {
    let pack = open.target?;
    // Each reading by the word it answers with: the first term of its answer, which for a
    // reader of English is a gloss - "note, memo" is "note", "to note" is "note" too.
    let words: Vec<Option<String>> = all
        .iter()
        .map(|answer| {
            let said = answer.says.first()?;
            let term = crate::gloss::terms(said).into_iter().next()?;
            (!term.is_empty()).then_some(term)
        })
        .collect();
    // A form by its word's count, which is what a list of words met counts: "ve" is "sieht",
    // counted as "sehen", against "gehen".
    // A word filed only as a note about another's form counts as that one too: German "sieht"
    // has an entry of its own, counted as the spelling, against the lemma "gehen".
    // As the reader's language writes it: the terms are lowercased to compare them, and German
    // files "Häuser" under its capital, so every noun was met never.
    let met = |word: &str| -> u64 {
        let mut found = pack.lookup(word);
        if found.is_empty() {
            let mut letters = word.chars();
            if let Some(first) = letters.next() {
                found = pack.lookup(&(first.to_uppercase().collect::<String>() + letters.as_str()));
            }
        }
        let word = found
            .first()
            .filter(|entry| same_word(&entry.lemma, word))
            .map(|entry| entry.lemma.clone())
            .unwrap_or_else(|| word.to_string());
        let word = word.as_str();
        let own: Vec<&Entry> = found
            .iter()
            .filter(|entry| same_word(&entry.lemma, word))
            .filter(|entry| {
                entry
                    .senses
                    .iter()
                    .any(|sense| !sense.marks.iter().any(|mark| mark == "form-of"))
            })
            .collect();
        if own.is_empty() {
            found.iter().filter_map(how_often).max().unwrap_or(0)
        } else {
            own.into_iter().filter_map(how_often).max().unwrap_or(0)
        }
    };
    // A list of words met counts no phrase, so a reading answering with one is not met less
    // for it: "hay" is "es gibt", and set against "da" it lost to a count it never had.
    if words.iter().flatten().any(|word| word.contains(' ')) {
        return None;
    }
    let counts: Vec<u64> = words
        .iter()
        .map(|word| word.as_deref().map(met).unwrap_or(0))
        .collect();
    if tracing() {
        eprintln!("TRACE commonest answer: {words:?} met {counts:?}");
    }
    let (best, most) = counts.iter().enumerate().max_by_key(|(_, count)| **count)?;
    // Two readings of one word - Spanish "perro" the noun and "perro" the adjective - are not
    // told apart by how often the reader's language says their answers: German says "schlimm"
    // far more often than "Hund", and every Spanish dog was read as "awful". Which of them is
    // meant is the dictionary's order to say, and its first is the noun.
    let word_of = |answer: &Answer| {
        answer
            .lemma
            .clone()
            .unwrap_or_else(|| answer.spelling.clone())
    };
    if best != 0 && same_word(&word_of(&all[best]), &word_of(&all[0])) {
        return None;
    }
    // Against the readings that answer with another word: two readings that both come out as
    // "note" are not competing with each other.
    let second = counts
        .iter()
        .enumerate()
        .filter(|(at, _)| words[*at] != words[best])
        .map(|(_, count)| *count)
        .max()
        .unwrap_or(0);
    // Of the readings that come out as that word, the one that is not a verb where there is
    // one: "notas" under a line about notes is the plural of "nota", and drawn as "to note"
    // it read as the verb.
    let with_it: Vec<usize> = (0..words.len())
        .filter(|at| words[*at] == words[best])
        .collect();
    let first_with_it = with_it
        .iter()
        .copied()
        .find(|at| all[*at].pos.as_deref() != Some("verb"))
        .or_else(|| with_it.first().copied())?;
    // A word the spelling is only a form of does not win over the word it is on how often
    // their answers are met in the reader's language, only on how often the two words are met
    // in their own. That English says "tomcat" more than "house cat" says nothing about which
    // German word was met: "Katze" is met more often than "Kater", so it is the cat. Spanish
    // "notas" is also a rare word of its own, and "nota" is met far more, so it is the notes.
    if let (Some(lemma), Some(own), Some(source)) = (
        all[first_with_it].lemma.as_deref(),
        all.iter().find(|answer| answer.lemma.is_none()),
        open.source,
    ) {
        let met_here = |word: &str| -> u64 {
            source
                .lookup(word)
                .iter()
                .filter(|entry| same_word(&entry.lemma, word))
                .filter_map(how_often)
                .max()
                .unwrap_or(0)
        };
        // A lemma's count is every form of it put together, the spelling on the page among
        // them, so it is weighed without that spelling: "caminar" is met 200 thousand times,
        // 140 thousand of them as "camino", and the rest are fewer than the noun "camino".
        // The spelling's own share is the count of its barest entry, which is the spelling
        // alone.
        let alone = source
            .lookup(&own.spelling)
            .iter()
            .filter(|entry| same_word(&entry.lemma, &own.spelling))
            .filter_map(how_often)
            .min()
            .unwrap_or(0);
        if met_here(&own.spelling) >= met_here(lemma).saturating_sub(alone) {
            return None;
        }
    }
    (*most > 0 && *most >= second.saturating_mul(COMMONER_BY)).then_some(first_with_it)
}

/// The reading that is a form of another word, where that word's other forms are met at least
/// [COMMONER_BY] times as often in the source language as the spelling alone, which is all the
/// spelling's own word can be met as.
fn form_met_more<D: AsRef<[u8]>>(all: &[Answer], open: &Open<D>) -> Option<usize> {
    let source = open.source?;
    let own = all.iter().find(|answer| answer.lemma.is_none())?;
    let met = |word: &str, fewest: bool| -> u64 {
        let counts = source
            .lookup(word)
            .into_iter()
            .filter(|entry| same_word(&entry.lemma, word))
            .filter_map(|entry| how_often(&entry));
        if fewest { counts.min() } else { counts.max() }.unwrap_or(0)
    };
    // The spelling's own share is the count of its barest entry, which is the spelling alone.
    let alone = met(&own.spelling, true);
    if alone == 0 {
        return None;
    }
    all.iter().position(|answer| {
        answer.lemma.as_deref().is_some_and(|lemma| {
            met(lemma, false).saturating_sub(alone) >= alone.saturating_mul(COMMONER_BY)
        })
    })
}

/// Of the readings that are little words - a word of grammar, or an adverb, which a page
/// uses the same way - the one whose answer the reader's language meets [COMMONER_BY] times as
/// often as any other's, where the first reading is one of them.
fn commonest_little_word<D: AsRef<[u8]>>(all: &[Answer], open: &Open<D>) -> Option<usize> {
    let pack = open.target?;
    let little = |answer: &Answer| {
        answer
            .pos
            .as_deref()
            .is_some_and(|pos| by_kind(pos) == 0 || pos == "adv")
    };
    if !all.first().is_some_and(little) {
        return None;
    }
    let met = |answer: &Answer| -> u64 {
        let Some(word) = answer.says.first() else {
            return 0;
        };
        pack.lookup(word)
            .iter()
            .filter(|entry| same_word(&entry.lemma, word))
            .filter_map(how_often)
            .max()
            .unwrap_or(0)
    };
    let counts: Vec<(usize, u64)> = all
        .iter()
        .enumerate()
        .filter(|(_, answer)| little(answer))
        .map(|(at, answer)| (at, met(answer)))
        .collect();
    let (best, most) = *counts.iter().max_by_key(|(_, count)| *count)?;
    let second = counts
        .iter()
        .filter(|(at, _)| *at != best && all[*at].says.first() != all[best].says.first())
        .map(|(_, count)| *count)
        .max()
        .unwrap_or(0);
    (most > 0 && most >= second.saturating_mul(COMMONER_BY)).then_some(best)
}

/// How many times as often one reading's answer has to be met as any other's to be drawn first.
const COMMONER_BY: u64 = 4;

/// Which reading the sentence's own translation says this is.
///
/// When the reader is being given a translation at all, the engine has already read the whole
/// sentence and answered it: "modern" that came back as "rot" is the verb, and one that came
/// back as "modern" is the adjective. That is context no table here has, which is why it
/// outranks both of them.
///
/// What is compared is the words each reading means - see [meant_words] - against the words of
/// the translated sentence, whole words only. It decides only when exactly one reading is in
/// there: two readings both present is the sentence saying nothing about which of them this
/// word was, and none present is the engine having chosen words neither reading lists.
///
/// This is the evidence the translation gives rather than the alignment it was meant to give:
/// the published WebAssembly build of the engine exposes the translated text and nothing else
/// (there is no alignment accessor in its bindings), so which target span this source word
/// became cannot be asked for. Matching the sentence is weaker where a reading's word appears
/// for some other reason, which is why it has to be the only one present to decide anything.
fn chosen_by_translation(
    meant: &[Vec<Vec<String>>],
    verbs: &[bool],
    fits: &[usize],
    said: Option<&str>,
) -> Option<usize> {
    let said = said?;
    if said.trim().is_empty() {
        return None;
    }
    let sentence = normalised(said);
    let mut found: Option<(usize, Vec<&Vec<String>>)> = None;
    for (at, words) in meant.iter().enumerate() {
        let mut matched: Vec<&Vec<String>> =
            words.iter().filter(|word| holds(&sentence, word)).collect();
        if matched.is_empty() {
            continue;
        }
        matched.sort();
        matched.dedup();
        match &found {
            // Two readings found through the same words of the sentence mean the same thing
            // there - "est" as a form of "être" and as an old spelling of it both come back
            // as "is" - so the sentence has not been asked to choose between them, and the
            // one ranked first stands; except that a verb gives way to a word that is not
            // one, since an English form like "notes" or "scale" is a noun as readily as a
            // verb, and read as the verb "notas" under a line about notes was "to note".
            Some((first_at, first)) if *first == matched => {
                let verb = |at: usize| verbs.get(at).copied().unwrap_or(false);
                let fit = |at: usize| fits.get(at).copied().unwrap_or(0);
                if (verb(*first_at) && !verb(at)) || fit(at) > fit(*first_at) {
                    found = Some((at, matched));
                }
            }
            // Two of them are in the sentence through different words, so it says nothing
            // about which this word was.
            Some(_) => return None,
            None => found = Some((at, matched)),
        }
    }
    found.map(|(at, _)| at)
}

/// The reading, and the sense of it, that a sentence in the word's own language is about: the
/// one sense of all the readings' first few that shares the most telling words with the
/// sentence, where no other shares as many. "We sat on the bank of the river" shares "river"
/// with "an edge of river, lake, or other watercourse" and nothing with the money. That sense
/// is put first in its reading, which is returned; nothing where the sentence ties or says
/// nothing.
fn own_line_sense(answers: &mut [Answer], line: &str, spelling: &str) -> Option<usize> {
    let said = telling_words(line, spelling);
    if said.is_empty() {
        return None;
    }
    let mut best: Option<(usize, usize, usize)> = None;
    let mut tied = false;
    for (at, answer) in answers.iter().enumerate() {
        for (sense, gloss) in answer.glosses.iter().enumerate().take(6) {
            let shared = telling_words(gloss, spelling).intersection(&said).count();
            if shared == 0 {
                continue;
            }
            match best {
                Some((_, _, most)) if shared < most => {}
                Some((_, _, most)) if shared == most => tied = true,
                _ => {
                    best = Some((at, sense, shared));
                    tied = false;
                }
            }
        }
    }
    let (at, sense, _) = best.filter(|_| !tied)?;
    let answer = &mut answers[at];
    for list in [&mut answer.glosses, &mut answer.says] {
        if list.len() > sense {
            list.swap(0, sense);
        }
    }
    if answer.marks.len() > sense {
        answer.marks.swap(0, sense);
    }
    if answer.examples.len() > sense {
        answer.examples.swap(0, sense);
    }
    Some(at)
}

/// Whether every sense of a reading is one the dictionary marks as seldom met: another age's,
/// a region's. Such a reading is not chosen over a plain one on the strength of a word of the
/// translated line: "dentro" is "inside", and as a dated form of "dentrar", to enter, its
/// "eingeben" was found in the line's "gibt es eine Karte".
fn seldom(answer: &Answer) -> bool {
    !answer.marks.is_empty()
        && answer
            .marks
            .iter()
            .all(|marks| marks.iter().any(|mark| SELDOM.contains(&mark.as_str())))
}

/// The reading the translated line means by one of its words, where none of the readings'
/// own words is in it: the engine said the thing its own way, with a word no table or join of
/// this spelling reaches, and what that word's dictionary says it is can still be what one
/// reading is and no other. Each word of the line, by its lemma in the reader's pack, against
/// each reading's first definitions, the two of the same kind of word: the reading sharing
/// telling words with one of them, where it alone shares any, and that line word's lemma as its
/// answer. Measured through the extension with its engine's lines against people's
/// translations of 100 Tatoeba sentences: Spanish 61.8% to 64.2%, German 64.0% to 65.9%.
fn chosen_by_line_meaning<D: AsRef<[u8]>>(
    all: &[Answer],
    other: &Pack<D>,
    said: &str,
    spelling: &str,
) -> Option<(usize, String)> {
    let readings: Vec<std::collections::HashSet<String>> = all
        .iter()
        .map(|answer| {
            answer
                .glosses
                .iter()
                .take(3)
                .flat_map(|gloss| telling_words(gloss, spelling))
                .collect()
        })
        .collect();
    // A reading that is only a note about another word's form is that word in the line, in
    // whatever form: what its notes share with a line word's are the names of a form, and
    // Spanish "era", "imperfect indicative of ser", met German "forderte", another verb's
    // preterite. Where another reading answers for that word, the line word is a form of it.
    let theirs: Vec<Vec<String>> = all
        .iter()
        .map(|answer| {
            let pointed = answer
                .glosses
                .iter()
                .all(|gloss| crate::annotate::about_grammar(gloss))
                .then(|| answer.glosses.iter().find_map(|gloss| form_of_word(gloss)))
                .flatten();
            pointed
                .map(|lemma| {
                    all.iter()
                        .filter(|it| it.lemma.as_deref().is_some_and(|it| same_word(it, &lemma)))
                        .filter_map(|it| it.says.first().cloned())
                        .collect()
                })
                .unwrap_or_default()
        })
        .collect();
    // For each reading, its best line word and how many words they share.
    let mut best: Vec<(usize, Option<String>)> = vec![(0, None); all.len()];
    // As each word is written where the language writes its nouns with a capital: the "Buch"
    // of a German line is the book, and looked up in small letters it was also the verb
    // "buchen", and "está" was "buch".
    let cased = capitalises_nouns(other.lang());
    for (word, starts) in cased_words(said) {
        if word.chars().count() < 4 {
            continue;
        }
        let entries = if cased && !starts {
            other.lookup(&word)
        } else {
            lookup_either_case(other, &word.to_lowercase())
        };
        for entry in entries {
            if is_minor(&entry) {
                continue;
            }
            let defined: std::collections::HashSet<String> = entry
                .senses
                .iter()
                .take(3)
                .flat_map(|sense| telling_words(&sense.gloss, &entry.lemma))
                .collect();
            for (at, reading) in readings.iter().enumerate() {
                if all[at]
                    .pos
                    .as_deref()
                    .is_some_and(|pos| !same_part(pos, &entry.pos))
                {
                    continue;
                }
                if !theirs[at].is_empty() {
                    let forms = forms_as(other, &entry.lemma, Some(&entry.pos));
                    let of_it = theirs[at].iter().any(|word| {
                        same_word(word, &entry.lemma)
                            || forms.iter().any(|form| same_word(form, word))
                    });
                    if !of_it {
                        continue;
                    }
                }
                let shared = reading.intersection(&defined).count();
                if shared > best[at].0 {
                    best[at] = (shared, Some(entry.lemma.clone()));
                }
            }
        }
    }
    let reached: Vec<usize> = (0..best.len()).filter(|at| best[*at].0 > 0).collect();
    match reached.as_slice() {
        [only] => best[*only].1.clone().map(|word| (*only, word)),
        _ => None,
    }
}

/// The words of a definition that say something: not the little words every definition has,
/// and not the word being defined.
fn telling_words(text: &str, spelling: &str) -> std::collections::HashSet<String> {
    const LITTLE: [&str; 24] = [
        "the",
        "and",
        "for",
        "with",
        "that",
        "this",
        "from",
        "which",
        "where",
        "when",
        "into",
        "used",
        "such",
        "other",
        "some",
        "something",
        "someone",
        "being",
        "having",
        "made",
        "part",
        "kind",
        "form",
        "thing",
    ];
    let spelling = spelling.to_lowercase();
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| word.len() >= 4 && !LITTLE.contains(word) && *word != spelling)
        .map(|word| word.trim_end_matches('s').to_string())
        .collect()
}

/// How well a reading fits the word the line said for it, by the words its definitions share
/// with that word's own: its best sense is put first and how many words it shares returned.
fn lead_with_fitting_sense<D: AsRef<[u8]>>(
    answer: &mut Answer,
    other: &Pack<D>,
    spelling: &str,
) -> usize {
    let Some(word) = answer.says.first() else {
        return 0;
    };
    let defined: std::collections::HashSet<String> = lookup_either_case(other, word)
        .iter()
        .filter(|entry| same_word(&entry.lemma, word))
        .flat_map(|entry| entry.senses.iter().map(|sense| sense.gloss.clone()))
        .flat_map(|gloss| telling_words(&gloss, spelling))
        .collect();
    if defined.is_empty() {
        return 0;
    }
    let shared: Vec<usize> = answer
        .glosses
        .iter()
        .map(|gloss| {
            telling_words(gloss, spelling)
                .intersection(&defined)
                .count()
        })
        .collect();
    let Some((best, &score)) = shared
        .iter()
        .enumerate()
        .max_by_key(|(at, n)| (**n, std::cmp::Reverse(*at)))
    else {
        return 0;
    };
    if best > 0 && score > shared[0] {
        answer.glosses.swap(0, best);
        if answer.marks.len() > best {
            answer.marks.swap(0, best);
        }
        if answer.examples.len() > best {
            answer.examples.swap(0, best);
        }
    }
    score
}

/// An entry with the sense its translated line is about put first.
///
/// Each of the first senses is looked for in the line the way a reading is (see
/// [meant_words]): for a reader of English by the sense's own terms, for a reader of another
/// language by what that one sense joins to in their pack. It moves only when the line holds
/// exactly one sense's words; a line with the words of two senses, or of none, leaves the
/// dictionary's order as it was.
fn sense_in_line<D: AsRef<[u8]>>(
    entry: Entry,
    said: &str,
    spelling: &str,
    source: &Lang,
    target: &Lang,
    pack: &Pack<D>,
    open: &Open<D>,
) -> Entry {
    if entry.senses.len() < 2 {
        return entry;
    }
    let meant: Vec<Vec<Vec<String>>> = entry
        .senses
        .iter()
        .take(crate::annotate::SENSES_CONSIDERED)
        .map(|sense| {
            // Not a sense nobody meets any more, which leads no line: "than" is also the
            // obsolete "because; for", and a line with "que" in it led with that.
            let seldom = sense
                .marks
                .iter()
                .any(|mark| SELDOM.contains(&mark.as_str()));
            if crate::annotate::about_grammar(&sense.gloss) || seldom {
                return Vec::new();
            }
            let says = if target.0 == "en" {
                vec![sense.gloss.clone()]
            } else {
                let alone = Entry {
                    senses: vec![sense.clone()],
                    ..entry.clone()
                };
                resolve_one(
                    spelling,
                    &alone,
                    source,
                    target,
                    pack,
                    open.target,
                    None,
                    None,
                    open.in_reader,
                )
                .says
            };
            meant_words(&says, Some(entry.pos.as_str()), target, pack, open)
        })
        .collect();
    match chosen_by_translation(&meant, &[], &[], Some(said)) {
        Some(at) if at > 0 => {
            let mut entry = entry;
            let sense = entry.senses.remove(at);
            entry.senses.insert(0, sense);
            entry
        }
        _ => entry,
    }
}

/// A gloss's terms, each beside the part of the gloss it came from, so what the
/// normalising took away - the "to" of an infinitive - can still be read.
fn raw_terms(gloss: &str) -> Vec<(String, String)> {
    let head = gloss.split('(').next().unwrap_or(gloss);
    head.split([',', ';'])
        .filter_map(|part| {
            let term = crate::gloss::terms(part).into_iter().next()?;
            Some((part.to_string(), term))
        })
        .collect()
}

/// The words that follow an English verb to make a phrasal verb of it.
const PARTICLES: &[&str] = &[
    "down", "up", "out", "off", "on", "in", "over", "away", "back", "around", "through",
];

/// The words a reading means, each as it could be written in a translated sentence.
///
/// What a reading answers with is what a dictionary writes for a card: for a reader of
/// English, the gloss itself - "east", "short, brief", "third-person singular present
/// indicative of être". A translated sentence has none of those as they stand. It has the
/// terms of a gloss, one at a time, and a verb inflected: "court" is "runs" there, not "to
/// run". And a reading that only points at another word means what that word means, so the
/// form of "être" is looked for as "is", which is what the engine wrote.
///
/// For a reader of another language the reading already answers with words in it, and those
/// are looked for in every form the reader's own pack lists for them.
fn meant_words<D: AsRef<[u8]>>(
    says: &[String],
    pos: Option<&str>,
    target: &Lang,
    pack: &Pack<D>,
    open: &Open<D>,
) -> Vec<Vec<String>> {
    let mut words = Words::default();
    // A verb by what the dictionary filed it as, or by the "to" a gloss gives an infinitive.
    let add = |term: &str, verb: bool, words: &mut Words| {
        let mut pieces = normalised(term);
        if pieces.is_empty() || pieces.len() > 4 {
            return;
        }
        let forms = if target.0 == "en" {
            crate::gloss::english_forms(pieces.last().map(String::as_str).unwrap_or_default(), verb)
        } else {
            let lemma = pieces.join(" ");
            let mut forms = vec![lemma.clone()];
            if let Some(theirs) = open.target {
                forms.extend(
                    forms_as(theirs, &lemma, pos)
                        .into_iter()
                        .skip(1)
                        .map(|form| form.to_lowercase()),
                );
            }
            pieces.clear();
            forms
        };
        let head = pieces.len().saturating_sub(1);
        for form in forms {
            let mut word: Vec<String> = pieces[..head].to_vec();
            word.extend(normalised(&form));
            words.push(word);
        }
        // A verb with its particle - "to sit down", "to give up" - is inflected on the verb,
        // and a translation often leaves the particle out: "me siento en el banco" is "I sit
        // on the bench". Both are looked for.
        if target.0 == "en" && verb && pieces.len() == 2 && PARTICLES.contains(&pieces[1].as_str())
        {
            for form in crate::gloss::english_forms(&pieces[0], true) {
                for word in [vec![form.clone(), pieces[1].clone()], vec![form]] {
                    words.push(word);
                }
            }
        }
    };
    let verb_of = |pos: Option<&str>, raw: &str| {
        pos == Some("verb") || raw.trim_start().to_lowercase().starts_with("to ")
    };
    for said in says {
        if target.0 != "en" {
            add(said, false, &mut words);
            continue;
        }
        for (raw, term) in raw_terms(said) {
            if !crate::annotate::about_grammar(&term) {
                add(&term, verb_of(pos, &raw), &mut words);
            }
        }
        // A note about grammar means the word it points at, or the meaning it quotes.
        if crate::annotate::about_grammar(said) {
            if let Some(quoted) = crate::annotate::quoted(said) {
                for (raw, term) in raw_terms(&quoted) {
                    add(&term, verb_of(pos, &raw), &mut words);
                }
            } else if let Some(pointed) = crate::annotate::points_at(said) {
                for entry in lookup_either_case(pack, &pointed) {
                    let filed = Some(entry.pos.as_str());
                    for sense in &entry.senses {
                        if crate::annotate::about_grammar(&sense.gloss) {
                            continue;
                        }
                        for (raw, term) in raw_terms(&sense.gloss) {
                            add(&term, verb_of(filed, &raw), &mut words);
                        }
                    }
                }
            }
        }
    }
    words.order
}

/// Words found once each, in the order they were found.
///
/// A set beside the list rather than a search of it: a word like "der" or "hat" has hundreds of
/// senses, each with its forms, and asking the list whether it already held each one made a
/// line of German take seconds.
#[derive(Default)]
struct Words {
    order: Vec<Vec<String>>,
    seen: std::collections::HashSet<Vec<String>>,
}

impl Words {
    fn push(&mut self, word: Vec<String>) {
        if self.seen.insert(word.clone()) {
            self.order.push(word);
        }
    }
}

/// The words of a text, lowercased, with everything that is not a letter or a digit dropped.
///
/// Written as words rather than as one string, because "rot" is in "rotten" and a reading that
/// matched half of another word would be a signal that decides by accident.
fn normalised(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(|word| word.to_lowercase())
        .collect()
}

/// Whether a sentence holds this answer, which may itself be several words, in order.
fn holds(sentence: &[String], answer: &[String]) -> bool {
    if answer.is_empty() || answer.len() > sentence.len() {
        return false;
    }
    sentence
        .windows(answer.len())
        .any(|window| window == answer)
}

/// What a reading answers with in the reader's own language, which is what a translated
/// sentence can be searched for.
pub trait HasAnswers {
    fn answers_with(&self) -> &[String];
}

impl HasAnswers for Answer {
    fn answers_with(&self) -> &[String] {
        &self.says
    }
}

impl HasAnswers for Reading {
    fn answers_with(&self) -> &[String] {
        &self.says
    }
}

/// Which reading the training says this is, where a classifier is open and a rule matched.
///
/// The classifier answers with a pronunciation and, where the training recorded one, a part of
/// speech. Which of the pack's readings that is comes from matching one or the other: the two
/// tables were built from the same dump but they are two tables, and a reading it names that
/// the pack does not have is a disagreement to leave alone rather than to resolve.
fn chosen_by_training<D: AsRef<[u8]>, R: HasReading>(
    readings: &[R],
    spelling: &str,
    before: Option<&str>,
    open: &Open<D>,
) -> Option<usize> {
    let classifier = open.classifier?;
    // The neighbour is all the context this side has. A decision list reads a window of five
    // words either side and will use what it is given; a rule keyed on the word before is the
    // one kind it can still match.
    let around: Vec<&str> = match before {
        Some(before) => vec![before, spelling],
        None => vec![spelling],
    };
    let at = around.len() - 1;
    let said = classifier.read(spelling, &around, at)?;
    // By pronunciation first, which is the thing both tables agree about most closely.
    if let Some(found) = readings.iter().position(|reading| {
        reading
            .ipa_of()
            .is_some_and(|ipa| crate::symbols::same_sound(ipa, &said.pronunciation))
    }) {
        return Some(found);
    }
    if said.label.is_empty() {
        return None;
    }
    let wanted = said.label.to_lowercase();
    let mut matching = readings
        .iter()
        .enumerate()
        .filter(|(_, reading)| reading.pos_of().unwrap_or_default().to_lowercase() == wanted);
    let first = matching.next()?;
    // Two readings with the same part of speech is the classifier naming a distinction this
    // pack does not draw, which decides nothing.
    if matching.next().is_some() {
        return None;
    }
    Some(first.0)
}

/// Which reading the word before this one makes likely, where one clearly wins.
///
/// Nothing where the neighbour is not in the pack, where it is itself several words, or where
/// two readings are equally preferred: each of those is the signal saying it does not know,
/// which is different from it choosing.
fn chosen_by_neighbour<D: AsRef<[u8]>, R: HasPos>(
    readings: &[R],
    before: Option<&str>,
    pack: &Pack<D>,
) -> Option<usize> {
    let before = before?;
    let neighbours = lookup_either_case(pack, before);
    // A neighbour that is itself ambiguous says nothing: reading one guess by another is how
    // a mistake becomes two.
    if neighbours.len() != 1 {
        return None;
    }
    let its_pos = neighbours[0].pos.to_lowercase();
    let wants: Vec<&str> = crate::neighbours::RULES
        .iter()
        .filter(|rule| rule.after == its_pos)
        .map(|rule| rule.prefers)
        .collect();
    if wants.is_empty() {
        return None;
    }
    let mut votes: Vec<(usize, u32)> = readings
        .iter()
        .enumerate()
        .map(|(at, reading)| {
            let pos = reading.pos_of().unwrap_or_default().to_lowercase();
            let score = wants.iter().filter(|want| **want == pos).count() as u32;
            (at, score)
        })
        .collect();
    votes.sort_by_key(|(_, score)| std::cmp::Reverse(*score));
    let (best, most) = votes[0];
    if most == 0 {
        return None;
    }
    let runner_up = votes.get(1).map(|(_, score)| *score).unwrap_or(0);
    if most < runner_up + crate::neighbours::MARGIN {
        return None;
    }
    Some(best)
}

/// What both an Answer and a Reading can say about themselves, so one rule reads either.
pub trait HasPos {
    fn pos_of(&self) -> Option<&str>;
}

impl HasPos for Answer {
    fn pos_of(&self) -> Option<&str> {
        self.pos.as_deref()
    }
}

impl HasPos for Reading {
    fn pos_of(&self) -> Option<&str> {
        self.pos.as_deref()
    }
}

/// The same, for the signal that matches on how a word is said as well as what it is.
pub trait HasReading: HasPos {
    fn ipa_of(&self) -> Option<&str>;
}

impl HasReading for Answer {
    fn ipa_of(&self) -> Option<&str> {
        self.ipa.first().map(|it| it.as_str())
    }
}

impl HasReading for Reading {
    fn ipa_of(&self) -> Option<&str> {
        self.ipa.first().map(|it| it.as_str())
    }
}

/// One of the words a spelling is, resolved on its own.
#[allow(clippy::too_many_arguments)]
fn resolve_one<D: AsRef<[u8]>>(
    spelling: &str,
    entry: &Entry,
    source: &Lang,
    target: &Lang,
    pack: &Pack<D>,
    other: Option<&Pack<D>>,
    said: Option<&str>,
    before: Option<&str>,
    in_reader: Option<&Pack<D>>,
) -> Answer {
    // What people who write the reader's language say the word is, where their Wiktionary
    // describes it: which of the English route's words is the one, where the line does not
    // say ("marzo" reaches "März" and "Marsch" through "March"), and in their words what it is.
    // Never a word of its own: its lists are a dictionary's, with an insult among an animal's
    // senses and a person in a tourist's description, and taken as the answer they read a page
    // worse than the English route did. Not for English, whose tables say it better.
    let (readers, described) = match (in_reader, other) {
        (Some(it), Some(other)) if source.0 != "en" && source != target => {
            in_readers_words(it, other, entry).unwrap_or_default()
        }
        _ => (Vec::new(), None),
    };
    let mut answer = resolve_one_from(
        spelling, entry, source, target, pack, other, said, before, in_reader, &readers,
    );
    if answer.described.is_none() {
        answer.described = described;
    }
    // And where the English route found no word at all, theirs: "chica" reached nothing
    // through "girl" and is a "Mädchen".
    if answer.says.is_empty() && !readers.is_empty() {
        if let Some(other) = other {
            let found = readers[0].clone();
            let inflected = !same_word(&entry.lemma, spelling);
            let found = if inflected {
                place_of(entry, spelling)
                    .and_then(|place| in_form(&found, &entry.pos, &place, other))
                    .unwrap_or(found)
            } else {
                found
            };
            answer.says = vec![found];
            if matches!(answer.state, AnswerState::ViaEn) {
                answer.state = if inflected {
                    AnswerState::Form
                } else {
                    AnswerState::Entry
                };
            }
            said_in_german(&mut answer, &readers[0], entry, target, other);
        }
    }
    answer
}

#[allow(clippy::too_many_arguments)]
fn resolve_one_from<D: AsRef<[u8]>>(
    spelling: &str,
    entry: &Entry,
    source: &Lang,
    target: &Lang,
    pack: &Pack<D>,
    other: Option<&Pack<D>>,
    said: Option<&str>,
    before: Option<&str>,
    in_reader: Option<&Pack<D>>,
    readers: &[String],
) -> Answer {
    // A word of grammar is answered by its dictionary and the word before it, not by a word
    // picked out of the translated line: every German line has a "die", an "es" and a "sich"
    // in it, and "la" was "sie", "que" "es" and "se" "dich" on the lines they stood in. The
    // line still says which of a spelling's readings it is.
    let line = said;
    let said = said.filter(|_| by_kind(&entry.pos) >= 2);
    // What the determiner before the word can be, which says which of its places it is in.
    let agreeing = before
        .map(|word| crate::paradigm::determiner_places(word, &lookup_either_case(pack, word)))
        .unwrap_or_default();
    // A spelling that is not the lemma got here through the forms index, and the reader is
    // owed the connection: they tapped "perros" and the answer is about "perro".
    let inflected = !same_word(&entry.lemma, spelling);
    let glosses: Vec<String> = entry.senses.iter().map(|s| s.gloss.clone()).collect();
    // The first sense's, because that is the sense the card leads with.
    let example = entry.senses.first().and_then(|s| s.example.clone());

    // Read in its own language, or read by a reader of English: either way the source pack
    // answers alone and there is no join to be ambiguous about.
    if source == target || target.0 == "en" {
        let state = if source == target {
            AnswerState::Mono
        } else if inflected {
            AnswerState::Form
        } else {
            AnswerState::Entry
        };
        return finish(
            state,
            spelling,
            entry,
            glosses.clone(),
            glosses,
            example,
            pack,
            source,
            target,
            &agreeing,
        );
    }

    let Some(other) = other else {
        // The reader's language has no pack, so the English gloss is all there is. It is shown
        // as the anchor and the engines are asked for the rest.
        return finish(
            AnswerState::IpaOnly,
            spelling,
            entry,
            Vec::new(),
            glosses,
            example,
            pack,
            source,
            target,
            &agreeing,
        );
    };

    // An entry that only says which form of another word it is, read from a language other
    // than English: that word, in that form, where the reader's language has it. Italian
    // "stato" is filed as "past participle of essere" and essere does not list it, and with no
    // meaning of its own it answered nothing beside the noun, the state; it is "sido".
    if source.0 != "en" && !entry.senses.is_empty() {
        let pointed: Vec<(String, String)> = entry
            .senses
            .iter()
            .filter_map(|sense| {
                let word = form_of_word(&sense.gloss)?;
                let label = sense.gloss.rsplit_once(" of ")?.0.to_string();
                Some((word, label))
            })
            .collect();
        if pointed.len() == entry.senses.len() {
            let (word, label) = &pointed[0];
            let lemma = lookup_either_case(pack, word)
                .into_iter()
                .find(|it| same_word(&it.lemma, word) && it.pos == entry.pos)
                // Where the word lists the spelling, it is reached as its form already, and
                // a word that is itself only a note is not read through again.
                .filter(|it| {
                    !lookup_either_case(pack, spelling)
                        .iter()
                        .any(|reached| same_word(&reached.lemma, word))
                        && it
                            .senses
                            .iter()
                            .any(|sense| form_of_word(&sense.gloss).is_none())
                });
            if let Some(word) = lemma
                .as_ref()
                .and_then(|lemma| form_said_by_lemma(lemma, spelling, line, other))
            {
                return finish(
                    AnswerState::Form,
                    spelling,
                    entry,
                    vec![word],
                    glosses,
                    example,
                    pack,
                    source,
                    target,
                    &agreeing,
                );
            }
            if let Some(lemma) = lemma {
                let read = resolve_one(
                    word,
                    &lemma,
                    source,
                    target,
                    pack,
                    Some(other),
                    said,
                    None,
                    in_reader,
                );
                if let Some(said_as) = read.says.first() {
                    let as_form = Entry {
                        lemma: word.clone(),
                        pos: entry.pos.clone(),
                        tags: Vec::new(),
                        ipa: Vec::new(),
                        senses: Vec::new(),
                        forms: vec![lexpack::Form {
                            spelling: spelling.to_string(),
                            label: label.clone(),
                        }],
                    };
                    let found = place_of(&as_form, spelling)
                        .and_then(|place| in_form(said_as, &entry.pos, &place, other))
                        .unwrap_or_else(|| said_as.clone());
                    return finish(
                        AnswerState::Form,
                        spelling,
                        entry,
                        vec![found],
                        glosses,
                        example,
                        pack,
                        source,
                        target,
                        &agreeing,
                    );
                }
            }
        }
    }
    // A form its word's dictionary says the meaning of: "haber" is "to exist; there be;
    // “there is”, “there are” (hay)", and "hay" is "there is", where joined on "have" it was
    // "hat". In the reader's language, the line's word for it first.
    if source.0 != "en" && !same_word(&entry.lemma, spelling) {
        if let Some(word) = form_said_by_lemma(entry, spelling, line, other) {
            return finish(
                AnswerState::Form,
                spelling,
                entry,
                vec![word],
                glosses,
                example,
                pack,
                source,
                target,
                &agreeing,
            );
        }
    }
    // A pronoun filed as a case of another, read from a language other than English: that
    // pronoun's word in the reader's language, in the same case. Spanish "te" is "dative of tú
    // and vos: to you", tú is "du", and German "dir" is "dative of du"; joined on "you" it was
    // "sie". The case is read from the note of each word the reader's pronoun lists among its
    // forms, since a German pronoun's table rows are where the dump reads least.
    // By the spelling's own note, first case first, whichever pronoun it was reached as: "le"
    // is "to him, for him; dative of él" first, and "les", listed in the table of "ustedes",
    // is "to them; dative of ellos" first.
    if source.0 != "en" && by_kind(&entry.pos) == 1 {
        let noted = lookup_either_case(pack, spelling)
            .into_iter()
            .filter(|it| same_word(&it.lemma, spelling) && same_part(&it.pos, &entry.pos))
            .find_map(|it| it.senses.iter().find_map(|sense| case_of(&sense.gloss)));
        if let Some((cases, words)) = noted {
            let lemma = words.first().and_then(|word| {
                lookup_either_case(pack, word).into_iter().find(|it| {
                    same_word(&it.lemma, word)
                        && same_part(&it.pos, &entry.pos)
                        && it
                            .senses
                            .iter()
                            .any(|sense| case_of(&sense.gloss).is_none())
                })
            });
            let theirs = lemma.and_then(|lemma| {
                let read = resolve_one(
                    &lemma.lemma.clone(),
                    &lemma,
                    source,
                    target,
                    pack,
                    Some(other),
                    said,
                    None,
                    in_reader,
                );
                read.says.first().cloned()
            });
            // Where the reader's pronoun lists no forms, among the reader's words for what this
            // one means: Spanish "tú" lists none, and "te", reached as "you", is "accusative of
            // tú and vos".
            let meant: Vec<(String, Option<String>)> = entry
                .senses
                .iter()
                .filter_map(|sense| meaning_of(&sense.gloss))
                .take(2)
                .map(|meant| (meant, Some(entry.pos.clone())))
                .collect();
            let in_case = theirs.as_ref().and_then(|theirs| {
                in_case_of(other, theirs, &cases, &entry.pos)
                    .or_else(|| {
                        glossed_as(&meant, None, other, LOOKED_FOR_IN_LINE)
                            .into_iter()
                            .filter_map(|word| {
                                Some((case_named(other, &word, theirs, &cases)?, word))
                            })
                            .min_by_key(|(fit, _)| *fit)
                            .map(|(_, word)| word)
                    })
                    // Where the reader's language has no such case, the pronoun itself:
                    // Spanish "ti", "prepositional of tú", is "du" in "para ti". A case every
                    // such language has and that was not found is left to the rest of the
                    // cascade: "mich" is "mí" there.
                    .or_else(|| {
                        let common = ["accusative", "dative", "genitive"];
                        (!cases.iter().any(|it| common.contains(&it.as_str())))
                            .then(|| theirs.clone())
                    })
            });
            if let Some(word) = in_case {
                return finish(
                    AnswerState::Form,
                    spelling,
                    entry,
                    vec![word],
                    glosses,
                    example,
                    pack,
                    source,
                    target,
                    &agreeing,
                );
            }
        }
    }
    // A contraction naming its parts is answered by them, each in the reader's language, and
    // no word of its own: Italian "della", "of the", joined as "del", where it is "de la".
    if source.0 != "en"
        && entry.pos == "contraction"
        && entry
            .senses
            .first()
            .is_some_and(|sense| crate::annotate::contracted(&sense.gloss).is_some())
    {
        // Unless the line says it with a contraction of the reader's language that means the
        // same: Spanish "al" is "zum" or "zur" by the German noun's gender, which only the
        // line knows, and without one "zu der" is at least each part rightly. Only another
        // contraction is taken from the line, which keeps the reason a word of grammar is
        // answered without it: a "der" is on every German line.
        let literal: Vec<(String, Option<String>)> = entry
            .senses
            .iter()
            .filter_map(|sense| meaning_of(&sense.gloss))
            .map(|meant| (meant, Some(entry.pos.clone())))
            .collect();
        let theirs: Vec<String> = glossed_as(&literal, None, other, LOOKED_FOR_IN_LINE)
            .into_iter()
            .filter(|word| {
                other
                    .lookup(word)
                    .iter()
                    .any(|it| same_word(&it.lemma, word) && it.pos == "contraction")
            })
            .collect();
        if let Some(word) = line.and_then(|line| in_line_of(theirs, other, line, None)) {
            return finish(
                AnswerState::Entry,
                spelling,
                entry,
                vec![word],
                glosses,
                example,
                pack,
                source,
                target,
                &agreeing,
            );
        }
        return finish(
            AnswerState::ViaEn,
            spelling,
            entry,
            Vec::new(),
            glosses,
            example,
            pack,
            source,
            target,
            &agreeing,
        );
    }

    // An English word is its own gloss. The English dictionary defines its words rather than
    // translating them - "and" is "used simply to connect two noun phrases" - and no other
    // language glosses a word that way, so the word itself is what is looked for in the
    // reader's pack: "and" is where Spanish "y" is glossed.
    if source.0 == "en" {
        // The word itself first, then what its first senses say it is where that is a word or
        // two: "mistake" is "An error.", and Spanish glosses "error" as "error" alone.
        // Not the word itself where it is a noun only ever plural, slang first, and the
        // dictionary also files the spelling as another word's plural: "dogs" the slang for feet, joined on "dogs",
        // reached "perrería", a pack of dogs, which is what the plural of dog means.
        let only_plural = !entry.senses.is_empty()
            && entry
                .senses
                .iter()
                .all(|sense| sense.marks.iter().any(|mark| mark == "plural-only"))
            // And what it means first is slang or the like: "glasses", spectacles, joined on
            // "glasses" is "anteojos".
            && entry.senses[0]
                .marks
                .iter()
                .any(|mark| UNUSUAL.contains(&mark.as_str()))
            && lookup_either_case(pack, spelling).iter().any(|other| {
                same_word(&other.lemma, spelling)
                    && other.pos == entry.pos
                    && other
                        .senses
                        .iter()
                        .any(|sense| form_of_word(&sense.gloss).is_some())
            });
        let asked: Vec<(String, Option<String>)> = (!only_plural)
            .then(|| entry.lemma.clone())
            .into_iter()
            .chain(
                entry
                    .senses
                    .iter()
                    .take(3)
                    .filter_map(|sense| synonym(&sense.gloss)),
            )
            .map(|gloss| (gloss, Some(entry.pos.clone())))
            .collect();
        // What the English Wiktionary's own table says the word is in the reader's language,
        // where their pack was built with it: written per sense by people who speak both,
        // the word as written first where it has a table of its own ("them" is "los", where
        // its lemma "they" is "ellos"), and then its lemma's,
        // where the join below guesses from glosses alike ("you" came out "vuestro"). The
        // line, where the host translated it, picks among them; otherwise the first sense's
        // likeliest word.
        // A form this can say in the reader's language too - a plural, a participle - is
        // its lemma's word put into that form, so the lemma's table comes first: "dogs" has a
        // table of its own, which lists "perrería", a pack of dogs.
        let carried = inflected && english_place(entry, spelling).is_some();
        let (first, second) = if carried {
            (entry.lemma.as_str(), spelling)
        } else {
            (spelling, entry.lemma.as_str())
        };
        let mut table = translated(first, &entry.pos, other, entry, true);
        for (word, back) in translated(second, &entry.pos, other, entry, true) {
            if !table.iter().any(|(had, _)| *had == word) {
                table.push((word, back));
            }
        }
        // A verb English makes a tense with, read as that tense, is no word in a language that
        // makes it with an ending: "will" is listed as "desear", to wish, and "would" joined to
        // "por favor". Only a word that gives the English back answers it; otherwise nothing,
        // and the card says what it is.
        let marker = entry.pos == "verb"
            && TENSE_MARKERS.contains(&entry.lemma.to_lowercase().as_str())
            && entry.senses.first().is_some_and(|sense| {
                let gloss = sense.gloss.to_lowercase();
                ["tense", "future", "conditional", "mood"]
                    .iter()
                    .any(|it| gloss.contains(it))
            });
        if marker {
            table.retain(|(_, back)| *back);
            if table.is_empty() {
                return finish(
                    AnswerState::ViaEn,
                    spelling,
                    entry,
                    Vec::new(),
                    glosses,
                    example,
                    pack,
                    source,
                    target,
                    &agreeing,
                );
            }
        }
        if !table.is_empty() {
            let words: Vec<String> = table.iter().map(|(word, _)| word.clone()).collect();
            let asked: Vec<(String, Option<String>)> =
                vec![(entry.lemma.clone(), Some(entry.pos.clone()))];
            // The line first, the table's words and then the join's; then a table word whose
            // own dictionary gives the English back, since a table also files a word under
            // the wrong sense ("market" lists "feria", a fair, first); then the table's first
            // word. Not what the join reaches, which the table is there to overrule: "coat"
            // joined is "pelaje", an animal's.
            let found = said
                .and_then(|said| {
                    in_line_of(words.clone(), other, said, Some(&entry.pos))
                        .or_else(|| in_line(&asked, other, said))
                })
                .or_else(|| {
                    table
                        .iter()
                        .find(|(_, back)| *back)
                        .map(|(word, _)| word.clone())
                })
                .unwrap_or_else(|| words[0].clone());
            // In the form the English word is in: "published" is "publicado", not "publicar".
            let found = if carried {
                english_place(entry, spelling)
                    .and_then(|place| in_form(&found, &entry.pos, place, other))
                    .unwrap_or(found)
            } else {
                found
            };
            let state = if inflected {
                AnswerState::Form
            } else {
                AnswerState::Entry
            };
            return finish(
                state,
                spelling,
                entry,
                vec![found],
                glosses,
                example,
                pack,
                source,
                target,
                &agreeing,
            );
        }
        // With the line translated, the word the engine wrote for it, where it is one this
        // word can be: "reviews" of products are "reseñas" there, though "review" alone ranks
        // "repaso" first, and "accurate" is "exacto" rather than the verb "acertar".
        let found = said
            .and_then(|said| in_line(&asked, other, said))
            .map(|word| vec![word])
            .unwrap_or_else(|| glossed_as(&asked, None, other, 1));
        if !found.is_empty() {
            let state = if inflected {
                AnswerState::Form
            } else {
                AnswerState::Entry
            };
            return finish(
                state, spelling, entry, found, glosses, example, pack, source, target, &agreeing,
            );
        }
    }

    // Through English: what the word means, where the dictionary says it in a word or two, is
    // an English word, and the reader's pack holds the English Wiktionary's own table for that
    // one. German has no table into Spanish, and joined on glosses "mit", "with", read as
    // "también", where English "with" is "con"; "haben", "to have", as "poseer". The first of
    // the word's ordinary senses that has a table answers, in the form the translated line
    // uses where it uses one.
    if source.0 != "en" && target.0 != "en" {
        let plain = Entry {
            lemma: String::new(),
            pos: entry.pos.clone(),
            tags: Vec::new(),
            ipa: Vec::new(),
            senses: Vec::new(),
            forms: Vec::new(),
        };
        let ordinary: Vec<&lexpack::Sense> = entry
            .senses
            .iter()
            .filter(|sense| {
                !sense
                    .marks
                    .iter()
                    .any(|mark| UNUSUAL.contains(&mark.as_str()))
            })
            .collect();
        // Each term a sense lists, in its order: "können" is "to be able (to do or be
        // something), to have the possibility of, can", and only "can" has a table. Not a word
        // English makes a tense with: "werden" is "will" first, whose table is "desear", to
        // wish.
        // The first four senses: "werden" is the future, the subjunctive and the passive
        // before it is "to become".
        // Each with the sense it came from.
        let english: Vec<(String, String)> = ordinary
            .iter()
            .take(4)
            .filter_map(|sense| meaning_of(&sense.gloss))
            .flat_map(|meant| {
                // And what follows a sentence about the word: Italian "a" is "Indicates the
                // indirect object. to".
                let after = meant
                    .trim_end_matches('.')
                    .rsplit_once(". ")
                    .map(|(_, then)| lexpack::gloss_head(then))
                    .into_iter();
                // A word of grammar by the word its gloss starts with first, idle or not:
                // Italian "con" is "with, together", and "with" is what it means.
                let head = (by_kind(&entry.pos) <= 1)
                    .then(|| lexpack::gloss_head(&meant))
                    .into_iter();
                let mut terms: Vec<String> = Vec::new();
                for term in rendered_as(&meant)
                    .into_iter()
                    .chain(head)
                    .chain(lexpack::gloss_terms(&meant))
                    .chain(after)
                {
                    if !terms.contains(&term) {
                        terms.push(term);
                    }
                }
                terms
                    .into_iter()
                    .map(move |term| (term, meant.clone()))
                    .collect::<Vec<_>>()
            })
            .map(|(term, meant)| (term.trim_end_matches(['.', ',', ';']).to_string(), meant))
            .filter(|(term, _)| !term.is_empty() && term.split_whitespace().count() <= 3)
            .filter(|(term, _)| !TENSE_MARKERS.contains(&term.as_str()))
            .collect();
        // Where no term has a table, the gloss's terms together pick the word, further on:
        // Spanish "camino" is "way, route", German "Weise" is "way" first and "Weg" holds both.
        let some_table = english
            .iter()
            .any(|(english, _)| !translated(english, &entry.pos, other, &plain, false).is_empty());
        // The term whose table has a word in the translated line first: "werden" is "to become"
        // after its passive, and a line saying "fue" is about the passive, "to be".
        let mut english = english;
        if let Some(said) = said {
            let into_line = english.iter().position(|(english, _)| {
                let words: Vec<String> = translated(english, &entry.pos, other, &plain, false)
                    .into_iter()
                    .map(|(word, _)| word)
                    .collect();
                in_line_of(words, other, said, Some(&entry.pos)).is_some()
            });
            if let Some(at) = into_line {
                let term = english.remove(at);
                english.insert(0, term);
            }
        }
        // Where the line has not chosen, the term whose table has a word the reader's own
        // Wiktionary gives: "hacer" is "to do, to make", and "do" reached "ja".
        let line_chose = said.is_some_and(|said| {
            english.first().is_some_and(|(term, _)| {
                let words: Vec<String> = translated(term, &entry.pos, other, &plain, false)
                    .into_iter()
                    .map(|(word, _)| word)
                    .collect();
                in_line_of(words, other, said, Some(&entry.pos)).is_some()
            })
        });
        if !line_chose && !readers.is_empty() {
            let theirs = english.iter().position(|(term, _)| {
                translated(term, &entry.pos, other, &plain, false)
                    .iter()
                    .any(|(word, _)| readers.iter().any(|it| same_word(it, word)))
            });
            if let Some(at) = theirs {
                let term = english.remove(at);
                english.insert(0, term);
            }
        }
        for (english, meant) in &english {
            // In the table's own order: an English word reached this way is a gloss of the
            // word, not the word, and its table's first row is its commonest sense. Reordered
            // by which words give the gloss back, "können", "can", was "enlatar", to can.
            let mut table = translated(english, &entry.pos, other, &plain, false);
            // With no table, the word the reader's dictionary defines as exactly this, of the
            // same kind, before a later term's table: "declare" has none into Spanish, and
            // "déclaré" went on to "come out" and was "salido", where "declarar" is "to
            // declare".
            if table.is_empty() && some_table {
                table = other
                    .senses_matching(english)
                    .into_iter()
                    .filter_map(|((which, sense), _)| {
                        let found = other.entry(which)?;
                        let gloss = &found.senses.get(sense as usize)?.gloss;
                        (same_part(&found.pos, &entry.pos)
                            && lexpack::gloss_head(gloss) == *english
                            && !is_affix(&found))
                        .then_some((sense, found.lemma))
                    })
                    // Where it is that word's first sense: "decir" is "to declare" too,
                    // eighth.
                    .min_by_key(|(sense, _)| *sense)
                    .map(|(_, word)| (word, true))
                    .into_iter()
                    .collect();
            }
            if table.is_empty() {
                continue;
            }
            let words: Vec<String> = table.iter().map(|(word, _)| word.clone()).collect();
            // A word of grammar whose own dictionary starts with the English word first, in the
            // order its table's editors put them: "you" lists "lo, la, le" before "tú", and
            // only "tú" is "you" before anything else.
            let little = by_kind(&entry.pos) <= 1;
            // By what its first sense means, where that sense is a note about grammar first:
            // "tú" is "second person pronoun in singular tense; you". Where its first sense is
            // a region's, after the words that are everyone's: "vos" is "you" in Argentina.
            let headed = |word: &String, regional: bool| {
                other.lookup(word).iter().any(|it| {
                    same_word(&it.lemma, word)
                        && it.senses.first().is_some_and(|sense| {
                            let means = lexpack::gloss_head(&sense.gloss) == *english
                                || meaning_of(&sense.gloss)
                                    .is_some_and(|meant| lexpack::gloss_head(&meant) == *english);
                            let of_a_region = sense
                                .marks
                                .iter()
                                .any(|mark| mark.chars().next().is_some_and(char::is_uppercase));
                            // Nor a form of another word: "te" is "dative of tú: to you".
                            let a_form = sense.marks.iter().any(|mark| mark == "form-of");
                            means && of_a_region == regional && !a_form
                        })
                })
            };
            let found = said
                .and_then(|said| in_line_of(words.clone(), other, said, Some(&entry.pos)))
                .or_else(|| {
                    words
                        .iter()
                        .find(|word| readers.iter().any(|it| same_word(it, word)))
                        .cloned()
                })
                .or_else(|| {
                    if little {
                        // A word, not a phrase, where the table has one: Italian "di" is "from",
                        // whose table lists "de parte de", "on behalf of", before "desde".
                        let single = |word: &&String| !word.contains(' ');
                        let some_single = words.iter().any(|word| single(&word));
                        // Of those, the one addressing whom the word's note says best:
                        // "vosotras" is a "second person feminine plural personal pronoun",
                        // and "you" lists "Sie" before "ihr", "you, ye (plural, familiar)".
                        let wanted = ordinary
                            .first()
                            .map(|sense| addressed(&sense.gloss, &sense.marks))
                            .filter(|wanted| *wanted != (None, None));
                        let heads: Vec<String> = words
                            .iter()
                            .filter(|word| !some_single || single(word))
                            .filter(|word| headed(word, false))
                            .cloned()
                            .collect();
                        wanted
                            .and_then(|wanted| best_addressed(other, &heads, &entry.pos, wanted))
                            .or_else(|| heads.first().cloned())
                            .as_ref()
                            .or_else(|| {
                                words
                                    .iter()
                                    .filter(|word| !some_single || single(word))
                                    .find(|word| headed(word, true))
                            })
                            .or_else(|| words.iter().find(single))
                            .cloned()
                    } else {
                        // Of the first two words its table gives, the one the reader's language says
                        // most: "be" lists "werden" first, for the passive, then "sein"; "dog"
                        // lists "Rüde", a male dog, beside "Hund".
                        let met = |word: &String| -> u64 {
                            other
                                .lookup(word)
                                .iter()
                                .filter(|it| same_word(&it.lemma, word))
                                .filter_map(how_often)
                                .max()
                                .unwrap_or(0)
                        };
                        words
                            .iter()
                            .take(2)
                            .enumerate()
                            .max_by_key(|(at, word)| (met(word), std::cmp::Reverse(*at)))
                            .map(|(_, word)| word.clone())
                    }
                })
                .unwrap_or_else(|| words[0].clone());
            // Unless the same sense's gloss, joined, reaches a word far commoner than the
            // table's: a table can lack its first sense in a language, and "dog" into German
            // lists only "Rüde", a male dog, where Spanish "perro" joined on "dog" is "Hund".
            // Only that sense's: "werden" joined on its passive, "to be done", was "acabar".
            let found = {
                // A word of grammar by its first senses together, where the table's order says
                // least: "als" is "as", "than" and "when" at once.
                let asked: Vec<(String, Option<String>)> = if little {
                    ordinary
                        .iter()
                        .filter_map(|sense| meaning_of(&sense.gloss))
                        .take(3)
                        .map(|gloss| (gloss, Some(entry.pos.clone())))
                        .collect()
                } else {
                    vec![(meant.clone(), Some(entry.pos.clone()))]
                };
                let met = |word: &str| -> u64 {
                    other
                        .lookup(word)
                        .iter()
                        .filter(|it| same_word(&it.lemma, word))
                        .filter_map(how_often)
                        .max()
                        .unwrap_or(0)
                };
                match glossed_as(&asked, None, other, 1).into_iter().next() {
                    // Not by the word the table's is a reflexive of, which means something else:
                    // "hacerse", to become, is not "hacer", to make.
                    Some(joined)
                        if !said
                            .is_some_and(|said| holds(&normalised(said), &normalised(&found)))
                            && !found.to_lowercase().starts_with(&joined.to_lowercase())
                            && met(&joined) >= met(&found).max(1).saturating_mul(COMMONER_BY) =>
                    {
                        joined
                    }
                    _ => found,
                }
            };
            // In the form the word is in, where the reader's language has it: "ist" is "es",
            // not "ser". A form the line used is kept as the line has it.
            let found = if inflected
                && !said.is_some_and(|said| holds(&normalised(said), &normalised(&found)))
            {
                place_of(entry, spelling)
                    .and_then(|place| in_form(&found, &entry.pos, &place, other))
                    .unwrap_or(found)
            } else {
                found
            };
            // An article in its gender and number: Italian "la" is "la", not "el", and "i"
            // "los". On a line that has that form too, whichever other form of the article the
            // line has first: "la" on a line with "los" and "la" in it was "los".
            // And a pronoun that is a form of another, as Spanish "esto" is the neuter of "este":
            // "dieses", not "dieser".
            let found = if matches!(entry.pos.as_str(), "article" | "det" | "num")
                || (entry.pos == "pron"
                    && (inflected
                        || entry
                            .senses
                            .first()
                            .is_some_and(|sense| crate::annotate::about_grammar(&sense.gloss))))
            {
                let base = words
                    .iter()
                    .find(|word| {
                        forms_as(other, word, Some(&entry.pos))
                            .iter()
                            .any(|form| same_word(form, &found))
                    })
                    .cloned()
                    .unwrap_or_else(|| found.clone());
                let kind = article_in_kind(entry, spelling, inflected, &source.0, &target.0)
                    .and_then(|place| in_form(&base, &entry.pos, &place, other))
                    .unwrap_or(base);
                if said.is_none_or(|said| holds(&normalised(said), &normalised(&kind))) {
                    kind
                } else {
                    found
                }
            } else {
                found
            };
            let state = if inflected {
                AnswerState::Form
            } else {
                AnswerState::Entry
            };
            return finish(
                state,
                spelling,
                entry,
                vec![found],
                glosses,
                example,
                pack,
                source,
                target,
                &agreeing,
            );
        }
    }

    // The join: this sense's English gloss, looked up in the reader's own pack. Every sense is
    // tried, best first within each, because the first sense of a word is not always the one a
    // reader met.
    let mut says: Vec<String> = Vec::new();
    let mut tied = false;
    // Not through a sense nobody means in ordinary text, where the word has another: "glass"
    // the verb is also the colloquial "to strike someone with a drinking glass", and joined
    // through its "strike" it was "atentar".
    let usual: Vec<&String> = entry
        .senses
        .iter()
        .filter(|sense| {
            !sense
                .marks
                .iter()
                .any(|mark| UNUSUAL.contains(&mark.as_str()))
        })
        .map(|sense| &sense.gloss)
        .collect();
    let joined: Vec<&String> = if usual.is_empty() {
        glosses.iter().collect()
    } else {
        usual
    };
    for gloss in joined.iter().copied() {
        // Each word reached, and how many of the gloss's terms reached it. A word reached
        // through two terms of "way, route" is a better answer than one reached through one,
        // and that is the whole of what separates Weg from Weise.
        let mut best: Vec<(String, usize)> = Vec::new();
        for ((which, _), shared) in other.senses_matching(gloss) {
            let Some(reached) = other.entry(which) else {
                continue;
            };
            // A noun is not answered with a verb that shares its gloss: "book" and "to book"
            // are the case this separates, and the part of speech is in both packs already.
            if !entry.pos.is_empty() && !reached.pos.is_empty() && reached.pos != entry.pos {
                continue;
            }
            match best.iter_mut().find(|(lemma, _)| *lemma == reached.lemma) {
                Some((_, had)) => *had = (*had).max(shared),
                None => best.push((reached.lemma, shared)),
            }
        }
        if best.is_empty() {
            continue;
        }
        let most = best.iter().map(|(_, shared)| *shared).max().unwrap_or(0);
        // Only what the gloss reached best. A word the gloss reached through fewer of its
        // terms is not a second answer, it is a worse one, and offering it beside the first
        // would make every multi-term gloss look ambiguous.
        says = best
            .into_iter()
            .filter(|(_, shared)| *shared == most)
            .map(|(l, _)| l)
            .collect();
        tied = says.len() > 1;
        break;
    }

    // A gloss that reaches two words equally well is not two answers. Nothing in the data
    // separates them, so the dictionary has nothing to say: handing both to a reader dressed as
    // an answer is the confident wrong answer this whole join is shaped to avoid, only twice
    // over. The word falls to the host's engine and the English gloss stands as the anchor
    // above whatever that guesses.
    // What the line translated uses, where it is one of the words this could be; otherwise,
    // where the join above tied or reached nothing, the likeliest of the words its first
    // senses are glossed as, ranked the way a word typed into the panel is: "für" is glossed
    // "for", which Spanish glosses "para" and "por" alike, and leaving it unanswered drew the
    // English gloss over a page being read in Spanish.
    let asked: Vec<(String, Option<String>)> = joined
        .iter()
        .filter_map(|gloss| meaning_of(gloss))
        .take(3)
        .map(|gloss| (gloss, Some(entry.pos.clone())))
        .collect();
    if let Some(word) = said.and_then(|said| in_line(&asked, other, said)) {
        says = vec![word];
    } else {
        // A word of grammar whose note says its number, in that number where one of the
        // likeliest says it: "vosotras", "you; second person feminine plural personal
        // pronoun", is "ihr", "you, ye (plural, familiar)", which "you" ranks after "Sie".
        let wanted = entry
            .senses
            .first()
            .filter(|_| by_kind(&entry.pos) <= 1)
            .map(|sense| addressed(&sense.gloss, &sense.marks))
            .filter(|wanted| *wanted != (None, None));
        let ranked = match wanted {
            Some(wanted) => best_addressed(
                other,
                &glossed_as(&asked, None, other, 3),
                &entry.pos,
                wanted,
            )
            .into_iter()
            .collect(),
            None => glossed_as(&asked, None, other, 1),
        };
        if !ranked.is_empty() {
            says = ranked;
        } else if tied || !asked.is_empty() {
            // What the ranking turned down - a word nobody has used for centuries - is not
            // brought back by the plainer join above.
            says.clear();
        }
    }
    let state = match (says.len(), inflected) {
        // The entry is here and the reader's pack is open; what is missing is a join between
        // them. The English gloss anchors it and the engine is asked for the rest.
        (0, _) => AnswerState::ViaEn,
        (_, true) => AnswerState::Form,
        (_, false) => AnswerState::Entry,
    };
    let lemma_said = (says.len() == 1).then(|| says[0].clone());
    let mut answer = finish(
        state, spelling, entry, says, glosses, example, pack, source, target, &agreeing,
    );
    if let Some(lemma) = lemma_said {
        said_in_german(&mut answer, &lemma, entry, target, other);
    }
    answer
}

/// Whom a sense says its word addresses or names, by its note or its marks: in which number,
/// and how formally, each where the sense says only one. "usted" is "second person formal;
/// you (singular)", German "Sie" "you (polite, singular and plural)".
fn addressed(gloss: &str, marks: &[String]) -> (Option<&'static str>, Option<&'static str>) {
    let words: Vec<String> = words_of(gloss)
        .into_iter()
        .chain(marks.iter().cloned())
        .collect();
    let has = |any: &[&str]| words.iter().any(|it| any.contains(&it.as_str()));
    let one = |this: bool, that: bool, a: &'static str, b: &'static str| match (this, that) {
        (true, false) => Some(a),
        (false, true) => Some(b),
        _ => None,
    };
    (
        one(has(&["plural"]), has(&["singular"]), "plural", "singular"),
        one(
            has(&["formal", "polite"]),
            has(&["informal", "familiar"]),
            "formal",
            "informal",
        ),
    )
}

/// How well [word], as the kind of word [pos] is, addresses whom [wanted] says: one for each
/// of number and formality its first sense says alike, less one for each it says otherwise.
fn address_fit<D: AsRef<[u8]>>(
    pack: &Pack<D>,
    word: &str,
    pos: &str,
    wanted: (Option<&str>, Option<&str>),
) -> i32 {
    let fit = |want: Option<&str>, has: Option<&str>| match (want, has) {
        (Some(want), Some(has)) if want == has => 1,
        (Some(_), Some(_)) => -1,
        _ => 0,
    };
    pack.lookup(word)
        .iter()
        .filter(|it| same_word(&it.lemma, word) && same_part(&it.pos, pos))
        .filter_map(|it| it.senses.first())
        .map(|sense| {
            let (number, formality) = addressed(&sense.gloss, &sense.marks);
            fit(wanted.0, number) + fit(wanted.1, formality)
        })
        .max()
        .unwrap_or(0)
}

/// Of [words], likeliest first, the one that addresses whom [wanted] says best, the likelier
/// among equals.
fn best_addressed<D: AsRef<[u8]>>(
    pack: &Pack<D>,
    words: &[String],
    pos: &str,
    wanted: (Option<&str>, Option<&str>),
) -> Option<String> {
    words
        .iter()
        .enumerate()
        .max_by_key(|(at, word)| (address_fit(pack, word, pos, wanted), std::cmp::Reverse(*at)))
        .map(|(_, word)| word.clone())
}

/// Said in the reader's German in the form the word has: "anduvo" is "er ging", from the
/// German dictionary's own table of "gehen", [lemma] being the German word for the word's lemma.
fn said_in_german<D: AsRef<[u8]>>(
    answer: &mut Answer,
    lemma: &str,
    entry: &Entry,
    target: &Lang,
    other: &Pack<D>,
) {
    if target.0 != "de" {
        return;
    }
    if let Some(form) = answer.paradigm.as_mut() {
        form.said = crate::inflect::german(lemma, &entry.pos, &form.place, other);
        form.bare = crate::inflect::german_bare(lemma, &entry.pos, &form.place, other);
        for along in &mut form.along {
            for each in &mut along.forms {
                each.said = crate::inflect::german(lemma, &entry.pos, &each.place, other);
            }
        }
    }
}

/// What the Wiktionary written in the reader's language says [entry]'s word is, as the
/// words of the reader's language it lists for it, in its order and each one [other] holds as
/// the same kind of word, with its first sense whole where that says more than its words.
/// German "das Mädchen" is "Mädchen"; "großes, bauchiges Wasserfahrzeug; Schiff" is "Schiff",
/// its adjectives being no noun. Only a word of meaning: a word of grammar is answered by the
/// grammar of the line it is in, which is the English route's.
fn in_readers_words<D: AsRef<[u8]>>(
    in_reader: &Pack<D>,
    other: &Pack<D>,
    entry: &Entry,
) -> Option<(Vec<String>, Option<String>)> {
    if by_kind(&entry.pos) < 2 {
        return None;
    }
    let found: Vec<Entry> = lookup_either_case(in_reader, &entry.lemma)
        .into_iter()
        .filter(|it| same_word(&it.lemma, &entry.lemma) && same_part(&it.pos, &entry.pos))
        .collect();
    let holds = |word: &str| {
        other
            .lookup(word)
            .iter()
            .any(|it| same_word(&it.lemma, word) && same_part(&it.pos, &entry.pos))
    };
    // Each item of a sense that is a word of its own, in every sense, before the word of an
    // item the dictionary writes with its article or its object, "das Mädchen", "etwas
    // darstellen": "großes, bauchiges Wasserfahrzeug; Schiff" is a Schiff.
    let items: Vec<&str> = found
        .iter()
        .flat_map(|it| it.senses.iter())
        .flat_map(|sense| {
            sense
                .gloss
                .split('(')
                .next()
                .unwrap_or("")
                .split([',', ';'])
                .map(|item| item.trim().trim_end_matches('.'))
        })
        .collect();
    let whole = items.iter().copied().filter(|item| holds(item));
    // Only after a word of grammar: "männliche Person" describes a friend, it is not one.
    let little = |word: &str| {
        other
            .lookup(word)
            .iter()
            .any(|it| same_word(&it.lemma, word) && by_kind(&it.pos) <= 1)
    };
    let within = items.iter().filter_map(|item| {
        item.split_once(' ')
            .filter(|(first, last)| !last.contains(' ') && little(first))
            .map(|(_, last)| last)
            .filter(|last| holds(last))
    });
    let mut words: Vec<String> = Vec::new();
    for word in whole.chain(within) {
        if !words.iter().any(|had| same_word(had, word)) {
            words.push(word.to_string());
        }
    }
    let first = words.first()?.clone();
    let described = found
        .iter()
        .flat_map(|it| it.senses.first())
        .map(|sense| sense.gloss.trim().to_string())
        .find(|gloss| !same_word(gloss, &first));
    Some((words, described))
}

#[allow(clippy::too_many_arguments)]
#[track_caller]
fn finish<D: AsRef<[u8]>>(
    state: AnswerState,
    spelling: &str,
    entry: &Entry,
    says: Vec<String>,
    glosses: Vec<String>,
    example: Option<String>,
    pack: &Pack<D>,
    source: &Lang,
    target: &Lang,
    agreeing: &[crate::paradigm::Place],
) -> Answer {
    if tracing() {
        eprintln!(
            "TRACE {spelling} as {} {}: {says:?} from line {}",
            entry.lemma,
            entry.pos,
            std::panic::Location::caller().line()
        );
    }
    // How the lemma is said is not how its forms are: "dependiendo" reached through
    // "depender" is not said /depenˈdeɾ/. A form with a pronunciation of its own is an entry of
    // its own and never comes through here, so a form that did has none, and is left for the
    // voice to say rather than given its lemma's.
    let (said_as, narrow, ipa_said_in) = if same_word(&entry.lemma, spelling) {
        (entry.ipa.clone(), narrow_of(entry), said_in_of(entry))
    } else {
        (Vec::new(), None, Vec::new())
    };
    // The form, and its meaning said in it where the reader reads English: the dictionary's
    // meaning of "andar" is "to walk", and "anduvo" means "he walked". Only a translation: an
    // English word's meaning is a definition, which said in a form is no meaning at all.
    let paradigm = crate::paradigm::form(spelling, entry, agreeing).map(|mut form| {
        if target.0 == "en" && source != target {
            if let Some(meaning) = glosses
                .iter()
                .find(|gloss| !crate::annotate::about_grammar(gloss))
                .map(|gloss| without_scope(gloss))
            {
                form.said = crate::inflect::english(meaning, &entry.pos, &form.place);
                form.bare = crate::inflect::english_bare(meaning, &entry.pos, &form.place);
                for along in &mut form.along {
                    for other in &mut along.forms {
                        other.said = crate::inflect::english(meaning, &entry.pos, &other.place);
                    }
                }
            }
        }
        form
    });
    Answer {
        state,
        spelling: spelling.to_string(),
        lemma: if same_word(&entry.lemma, spelling) {
            None
        } else {
            Some(entry.lemma.clone())
        },
        // Only for the spelling that was actually met, and only where the dump named it.
        form: form_of(entry, spelling),
        spelling_of: (!same_word(&entry.lemma, spelling) && only_another_spelling(entry, spelling))
            .then(|| entry.lemma.clone()),
        pos: if entry.pos.is_empty() {
            None
        } else {
            Some(entry.pos.clone())
        },
        symbols: said_as
            .first()
            .map(|ipa| crate::symbols::explain(ipa))
            .unwrap_or_default(),
        ipa: said_as,
        narrow,
        says,
        glosses,
        marks: entry.senses.iter().map(|s| s.marks.clone()).collect(),
        readings: Vec::new(),
        example,
        examples: entry.senses.iter().map(|s| s.example.clone()).collect(),
        provenance: Some(Provenance::Dictionary {
            pack: format!("lex-{}", pack.lang()),
        }),
        source: source.clone(),
        target: target.clone(),
        paradigm,
        said_in: None,
        ipa_said_in,
        parts: Vec::new(),
        described: None,
    }
}
