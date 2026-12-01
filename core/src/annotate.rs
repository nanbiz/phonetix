//! What a page or a screen gets drawn on it, decided in one pass.
//!
//! A host finds runs of text and hands them over; what comes back is one token per word, each
//! carrying everything needed to draw it and nothing needing a second question. The host never
//! decides which words are annotated, what they mean, or how they are said: those three would
//! otherwise be answered differently by a browser and by a phone reading the same sentence.
//!
//! Words the packs could not answer come back as misses, with what would answer them. The host
//! runs its engines over those and hands the results back through [`complete`], so an engine's
//! answer joins the same tokens rather than being drawn beside them.

use std::collections::HashMap;

use crate::answer::{
    AnnotateOptions, AnswerState, EngineResult, InlineMode, Lang, Miss, Need, Provenance, TextRun,
    Token,
};
use crate::resolve::Open;
use crate::segment::words;
use crate::sprinkle::picks;

/// How long an inline gloss may be before it stops being an annotation and becomes a sentence
/// over the reader's page.
const GLOSS_LIMIT: usize = 18;

/// Annotate a batch of runs.
///
/// The occurrence count that the sprinkle keys on runs across the whole batch rather than per
/// run, because a reader sees a page and not a text node: a word appearing once in each of
/// twenty paragraphs is a word appearing twenty times. It starts from the options' counts, so a
/// page annotated in pieces picks exactly the words it would have picked annotated whole.
pub fn annotate<D: AsRef<[u8]>>(
    runs: &[TextRun],
    source: &Lang,
    target: &Lang,
    open: &Open<D>,
    options: &AnnotateOptions,
) -> (Vec<Token>, Vec<Miss>) {
    let mut tokens = Vec::new();
    let mut misses = Vec::new();
    let mut seen_before: HashMap<String, u32> = options.counts.clone();

    for run in runs {
        let lang = run.lang_hint.clone().unwrap_or_else(|| source.clone());
        // A line in another language is read with that language's pack, where the host has
        // one: an English notice on a German screen read with the German pack drew "auf" as
        // the English misspelling "oaf".
        let accent = options.accents.get(&lang.0).map_or("", String::as_str);
        let reading_open = open.reading(&lang.0, &source.0, accent);
        let open = &reading_open;
        // The word before this one, within the run. A run is a line the page drew, so the
        // first word of one has no neighbour rather than borrowing the last word of another.
        let mut before: Option<String> = None;
        let found = words(&run.text);
        // A heading capitalises every word, which says nothing about any of them.
        let capitalised = found
            .iter()
            .filter(|word| word.text.chars().next().is_some_and(char::is_uppercase))
            .count();
        let heading = capitalised * 2 >= found.len();
        let found_alone = found.len() == 1;
        for word in found {
            let spelling = word.text;
            let key = spelling.to_lowercase();
            let occurrence = {
                let count = seen_before.entry(key.clone()).or_insert(0);
                let now = *count;
                *count += 1;
                now
            };

            // A word the reader has already opened a card for is always annotated: they asked
            // about it once, so it is theirs to keep seeing.
            let asked_about = options.seen.iter().any(|word| word.to_lowercase() == key);
            // A name is not translated: "Hearst", "YouTube" and "Consumer Reports" are what a
            // Spanish page calls them too, and a dictionary reading them as words turns them
            // into "Giay" and "consumidor referir".
            let named = matches!(options.mode, InlineMode::Meaning | InlineMode::Both)
                && target != &lang
                && !heading
                && a_name(&run.text, word.start, &spelling, &lang);
            let inline = match options.mode {
                InlineMode::Off => false,
                _ if named => false,
                _ => asked_about || picks(&key, occurrence, options.density, options.seed),
            };

            // With the word before it, which is what decides a spelling that is several
            // words. The run is the sentence as the page has it, so the neighbour is the one
            // the reader is actually looking at.
            //
            // At the start of a sentence a capital says nothing about the word, and the word
            // in small letters is read instead wherever the dictionary has one: German "Er"
            // opening a line is "er", "he", and not the noun "Er" the capital would otherwise
            // reach. A capitalised word in the middle of a sentence keeps its capital, which in
            // German is what makes it a noun.
            let reading = match open.source {
                Some(pack) if starts_sentence(&run.text, word.start) => {
                    let small = spelling.to_lowercase();
                    // Unless the word is commoner with its capital than without: "I" opening
                    // a sentence is the pronoun, not the rare "i" said /ə/.
                    let lower = pack.lookup(&small);
                    if small != spelling
                        && !lower.is_empty()
                        && !crate::resolve::keeps_its_capital(
                            pack.lang(),
                            &pack.lookup(&spelling),
                            &lower,
                        )
                    {
                        small
                    } else {
                        spelling.clone()
                    }
                }
                _ => spelling.clone(),
            };
            let answer =
                crate::resolve::read_in_context(&reading, before.as_deref(), &lang, target, open);
            before = Some(spelling.clone());
            // Only the words worth learning, short of every word: see [holds_together]. Every
            // word means every word only where the page is said rather than translated: a word
            // that holds a sentence together, translated by itself, agrees with nothing around
            // it ("la idioma", "beside ella"), so no setting replaces it with a translation.
            let every = options.density <= crate::sprinkle::DENSITY_MIN
                && options.mode == InlineMode::Sound;
            let inline = inline
                && (asked_about
                    || every
                    || !crate::resolve::holds_together(&answer, &reading, &lang));
            // A word alone on its line that no dictionary has is a name someone gave
            // themselves or a thing: a username under a post, a repository, a tag. Guessed
            // aloud it is a word of nobody's language ("montenegrohugo" said as English).
            let a_handle =
                found_alone && matches!(answer.state, AnswerState::Guess | AnswerState::None);
            let inline = inline && (asked_about || !a_handle);
            // Only what is drawn is looked up further: a word nothing will draw costs the
            // reader nothing to leave unanswered, and a page is thousands of words.
            // An English definition is not a translation. Read into another language, an
            // English word is drawn as a word in that language - its own, or another reading's -
            // or not at all, and left for the engine: never as "An unfamiliar…" or "The act
            // of…" over a page being read in Spanish.
            let gloss = drawn_as(&answer, &lang, target, open).map(|text| cut(&text, GLOSS_LIMIT));
            // Carrying as much of the detail as the reader asked for; the card always has the
            // full form. The accent is already in what the cascade answered, and applying it
            // again here would shift a word its accent's own pack had already spelled out.
            let ipa = answer
                .shown_ipa(options.narrow)
                .map(|ipa| crate::symbols::display(ipa, options.narrow));
            // And how the translation is said, where that is what the reader asked for: the
            // word they are being handed is the one they will try to say. Out of the pack for
            // the language they read into, which is open because the join between the two is
            // what produced the gloss in the first place.
            let gloss_ipa = if options.mode == InlineMode::Both {
                gloss
                    .as_deref()
                    .and_then(|said| said_in(said, target, open))
                    .map(|ipa| crate::symbols::display(&ipa, options.narrow))
            } else {
                None
            };

            let index = tokens.len() as u32;
            if inline {
                if let Some(need) = missing(options.mode, gloss.is_some(), ipa.is_some()) {
                    misses.push(Miss {
                        token_index: index,
                        need,
                    });
                }
            }
            // A spelling that is several words and nothing decided which: the sentence it is
            // in, translated, would. Only where there is a translation to be had - a language
            // read into itself has no engine running and nothing to read - and only for a word
            // the reader can see, since the cost is one translation of the line it is on.
            if inline && answer.state == AnswerState::Homograph && target != &lang {
                misses.push(Miss {
                    token_index: index,
                    need: Need::Sentence,
                });
            } else if inline
                && target != &lang
                && gloss.is_some()
                && (lang.0 == "en" || several_meanings(&answer))
            {
                misses.push(Miss {
                    token_index: index,
                    need: Need::Sense,
                });
            }
            tokens.push(Token {
                run_id: run.id,
                start: word.start,
                end: word.end,
                reading: (reading != spelling).then_some(reading),
                spelling,
                lang: lang.clone(),
                state: answer.state,
                gloss,
                ipa,
                gloss_ipa,
                inline,
                provenance: answer.provenance,
            });
        }
    }
    (tokens, misses)
}

/// How one word is said in the language being read into.
///
/// The first word of the gloss, because a gloss is a headword and sometimes a phrase around
/// it - "way, route" is answered by looking up "way" - and nothing at all where the reader
/// has no dictionary for that language.
fn said_in<D: AsRef<[u8]>>(gloss: &str, target: &Lang, open: &Open<D>) -> Option<String> {
    let head = gloss.split([',', ';', '(']).next()?.trim();
    if head.is_empty() {
        return None;
    }
    let pack = open.target?;
    if pack.lang() != target.0 {
        return None;
    }
    if let Some(said) = said_as_itself(pack, head) {
        return Some(said);
    }
    // A phrase with no entry of its own, "por lo que", is said a word at a time.
    let words: Vec<&str> = head.split_whitespace().collect();
    if words.len() < 2 {
        return None;
    }
    let each: Option<Vec<String>> = words
        .iter()
        .map(|word| said_as_itself(pack, word))
        .collect();
    if let Some(each) = each {
        return Some(each.join(" "));
    }
    // A gloss carries the article a dictionary writes with it - "to bank", "a road", "der
    // Weg" - and the entry is under the word itself, which is the last word of the head in
    // every language a gloss is written in here.
    said_as_itself(pack, words.last()?)
}

/// How a word is said, from its own entry before any it is only a form of.
///
/// A lookup reaches every entry listing the spelling among its forms, in the order the pack
/// was built, so "como" reaches "comer" and "incentivo" reaches "incentivar" as well as the
/// words themselves: the entry whose lemma is the word is the one it is said by. A form with
/// no entry of its own - "tostados" - has no transcription here, and is left for the voice.
fn said_as_itself<D: AsRef<[u8]>>(pack: &lexpack::Pack<D>, word: &str) -> Option<String> {
    let found = pack.lookup(word);
    let lowered = word.to_lowercase();
    found
        .iter()
        .filter(|entry| !entry.ipa.is_empty())
        .find(|entry| entry.lemma == word)
        .or_else(|| {
            found
                .iter()
                .filter(|entry| !entry.ipa.is_empty())
                .find(|entry| entry.lemma.to_lowercase() == lowered)
        })
        .and_then(|entry| entry.ipa.first())
        .cloned()
}

/// What is still missing for what the reader asked to see, or nothing when the tokens have it.
fn missing(mode: InlineMode, has_gloss: bool, has_ipa: bool) -> Option<Need> {
    let wants_gloss = matches!(mode, InlineMode::Meaning | InlineMode::Both);
    let wants_ipa = matches!(mode, InlineMode::Sound);
    match (wants_gloss && !has_gloss, wants_ipa && !has_ipa) {
        (true, true) => Some(Need::Both),
        (true, false) => Some(Need::Gloss),
        (false, true) => Some(Need::Ipa),
        (false, false) => None,
    }
}

/// Fill in what the host's engines answered, shown the way everything else is.
///
/// An engine's answer is marked as one. A reader deciding whether to trust a word is owed the
/// difference between a dictionary and a machine, and the state and the provenance both carry
/// it so neither the inline layer nor the card can lose it.
pub fn complete<D: AsRef<[u8]>>(
    tokens: &mut [Token],
    results: &[EngineResult],
    options: &AnnotateOptions,
    target: &Lang,
    open: &Open<D>,
) {
    // Where each word sits in its line, as a share of the words there, so its translation is
    // looked for where the translated line has it.
    let placed: Vec<f32> = tokens
        .iter()
        .enumerate()
        .map(|(at, token)| {
            let line: Vec<usize> = (0..tokens.len())
                .filter(|other| tokens[*other].run_id == token.run_id)
                .collect();
            let ordinal = line.iter().position(|other| *other == at).unwrap_or(0);
            (ordinal as f32 + 0.5) / line.len().max(1) as f32
        })
        .collect();
    let read_as = open
        .source
        .map(|pack| pack.lang().to_string())
        .unwrap_or_default();
    for result in results {
        let at = placed.get(result.token_index as usize).copied();
        let Some(token) = tokens.get_mut(result.token_index as usize) else {
            continue;
        };
        let accent = options
            .accents
            .get(&token.lang.0)
            .map_or("", String::as_str);
        let token_open = open.reading(&token.lang.0, &read_as, accent);
        let open = &token_open;
        // The part of the translated line this word became, as near as order tells: a line
        // holds "reseñas" for "reviews" and "revisión" for "review sites" further on, and read
        // whole it says both words are there for both.
        let around = result
            .sentence
            .as_deref()
            .zip(at)
            .map(|(sentence, at)| around(sentence, at));
        // The sentence, where the host had it translated for a spelling that is several
        // words. The word is read again with it in hand, because which word it is can change
        // what it means, how it is said and which entry the card is about - all of which the
        // cascade decides in one place rather than patching one of them here.
        if let Some(sentence) = &result.sentence {
            if token.state != AnswerState::Homograph {
                // Decided already, and asked about which of its senses the line means. Only the
                // drawn word changes: the reading, its state and where it came from stay, and a
                // line that says nothing about it leaves the first sense standing.
                let spelling = token.spelling.clone();
                let lang = token.lang.clone();
                let read = |said: &str| {
                    let with_sentence = Open {
                        said: Some(said),
                        ..*open
                    };
                    let answer = crate::resolve::read_in_context(
                        &spelling,
                        None,
                        &lang,
                        target,
                        &with_sentence,
                    );
                    let gloss = drawn_as(&answer, &lang, target, &with_sentence);
                    (answer, gloss)
                };
                // Near where the word is first; the whole line where that says nothing new, for
                // a language that puts its words somewhere else - a German verb at the end.
                let (mut answer, mut drawn) = read(around.as_deref().unwrap_or(sentence));
                if drawn.as_deref().map(|text| cut(text, GLOSS_LIMIT)) == token.gloss {
                    (answer, drawn) = read(sentence);
                }
                let with_sentence = Open {
                    said: Some(sentence.as_str()),
                    ..*open
                };
                if answer.state == token.state {
                    if let Some(gloss) = drawn.map(|text| cut(&text, GLOSS_LIMIT)) {
                        if token.gloss_ipa.is_some() && token.gloss.as_deref() != Some(&gloss) {
                            token.gloss_ipa = said_in(&gloss, target, &with_sentence)
                                .map(|ipa| crate::symbols::display(&ipa, options.narrow));
                        }
                        token.gloss = Some(gloss);
                    }
                }
            } else {
                let spelling = token.spelling.clone();
                let lang = token.lang.clone();
                let read = |said: &str| {
                    let with_sentence = Open {
                        said: Some(said),
                        ..*open
                    };
                    crate::resolve::read_in_context(&spelling, None, &lang, target, &with_sentence)
                };
                let mut answer = read(around.as_deref().unwrap_or(sentence));
                if answer.state == AnswerState::Homograph {
                    answer = read(sentence);
                }
                let with_sentence = Open {
                    said: Some(sentence.as_str()),
                    ..*open
                };
                if answer.state != AnswerState::Homograph {
                    token.state = answer.state;
                    token.provenance = answer.provenance.clone();
                    // Drawn the way the first pass drew it: a dictionary's sense over the page
                    // is "the (definite article)" or "third-person singular ... of courir",
                    // and what the reader is owed is the word it means.
                    if let Some(gloss) = drawn_as(&answer, &lang, target, &with_sentence)
                        .map(|text| cut(&text, GLOSS_LIMIT))
                    {
                        if token.gloss_ipa.is_some() {
                            token.gloss_ipa = said_in(&gloss, target, &with_sentence)
                                .map(|ipa| crate::symbols::display(&ipa, options.narrow));
                        }
                        token.gloss = Some(gloss);
                    }
                    if let Some(ipa) = answer.shown_ipa(options.narrow) {
                        token.ipa = Some(crate::symbols::display(ipa, options.narrow));
                    }
                }
            }
        }
        if let Some(gloss) = &result.gloss {
            let gloss = cased_like(gloss, &token.spelling, target);
            token.gloss = Some(cut(&gloss, GLOSS_LIMIT));
            token.state = AnswerState::Guess;
            token.provenance = Some(Provenance::Guess {
                engine: result.engine.clone(),
            });
        }
        if let Some(ipa) = &result.ipa {
            // With both, the only transcription drawn is the translation's, so a voice's
            // answer for a word read that way is how its translation is said: the host asked
            // for the translation the dictionary had no transcription of.
            if options.mode == InlineMode::Both && token.gloss.is_some() {
                token.gloss_ipa = Some(crate::symbols::display(ipa, options.narrow));
                continue;
            }
            // Shown the way a pack's own transcription would be: in the reader's accent, at
            // the detail they asked for. An engine's answer that skipped this came out in a
            // different notation from the word beside it.
            let accent = options.accent.as_deref().unwrap_or("");
            let said = crate::accent::apply(ipa, accent, &token.spelling);
            token.ipa = Some(crate::symbols::display(&said, options.narrow));
            // A transcription a machine spoke is still a machine's, but it says nothing about
            // what the word means, so it does not turn a dictionary answer into a guess.
            if token.gloss.is_none() {
                token.provenance = Some(Provenance::Synthesised);
            }
        }
    }
    let sentences: HashMap<usize, &str> = results
        .iter()
        .filter_map(|result| Some((result.token_index as usize, result.sentence.as_deref()?)))
        .collect();
    if !sentences.is_empty() {
        said_as_one(tokens, &sentences, options, target, open);
    }
}

/// Two neighbours drawn as the same word of the translated line are one thing the line says
/// with it: "orange trees" is "naranjos", and drawn word by word it was "naranjos naranjo",
/// the second reached through naranjo's own gloss, "orange tree". The first is drawn over both
/// and the second is left to it. The same word twice ("very very") is two words, not one.
fn said_as_one<D: AsRef<[u8]>>(
    tokens: &mut [Token],
    sentences: &HashMap<usize, &str>,
    options: &AnnotateOptions,
    target: &Lang,
    open: &Open<D>,
) {
    let into = open.target;
    let base = |gloss: &str| {
        let word = gloss.to_lowercase();
        into.and_then(|pack| {
            pack.lookup(&word)
                .first()
                .map(|entry| entry.lemma.to_lowercase())
                .or_else(|| crate::expression::lemma_of(pack, &word))
        })
        .unwrap_or(word)
    };
    for at in 1..tokens.len() {
        let (head, tail) = tokens.split_at_mut(at);
        let (first, second) = (&mut head[at - 1], &mut tail[0]);
        if first.run_id != second.run_id
            || !first.inline
            || !second.inline
            || first.spelling.to_lowercase() == second.spelling.to_lowercase()
            || !(sentences.contains_key(&(at - 1)) || sentences.contains_key(&at))
        {
            continue;
        }
        let (Some(one), Some(two)) = (first.gloss.clone(), second.gloss.clone()) else {
            continue;
        };
        if one.contains(' ') || two.contains(' ') || base(&one) != base(&two) {
            continue;
        }
        // And only where that word means both: naranjo is "orange tree". Two words drawn as
        // one by two mistakes ("fruit trees" both read as Garten, the garden they are in) are
        // left as they are.
        let means_both = into.is_some_and(|pack| {
            pack.lookup(&one.to_lowercase()).iter().any(|entry| {
                entry.senses.iter().any(|sense| {
                    let said: Vec<String> = sense
                        .gloss
                        .split(|c: char| !c.is_alphanumeric())
                        .filter(|word| word.chars().count() >= 3)
                        .map(str::to_lowercase)
                        .collect();
                    let has = |page: &str| {
                        let page = page.to_lowercase();
                        said.iter()
                            .any(|word| page.starts_with(word.as_str()) || word.starts_with(&page))
                    };
                    has(&first.spelling) && has(&second.spelling)
                })
            })
        });
        if !means_both {
            continue;
        }
        // Drawn as the line writes it: the drawn words may be the lemma, naranjo, where the
        // line has naranjos.
        let wanted = base(&one);
        let written = [at - 1, at]
            .iter()
            .filter_map(|index| sentences.get(index))
            .flat_map(|line| line.split(|c: char| !c.is_alphanumeric()))
            .find(|word| !word.is_empty() && base(word) == wanted)
            .map(str::to_string);
        if let Some(written) = written {
            let written = if one.chars().next().is_some_and(char::is_uppercase) {
                written
            } else {
                written.to_lowercase()
            };
            if written != one && first.gloss_ipa.is_some() {
                first.gloss_ipa = said_in(&written, target, open)
                    .map(|ipa| crate::symbols::display(&ipa, options.narrow));
            }
            first.gloss = Some(written);
        }
        first.spelling = format!("{} {}", first.spelling, second.spelling);
        first.end = second.end;
        second.inline = false;
    }
}

/// The words of a translated line around where a word [at] this share of its own line would
/// be, a sixth of the line either side and never fewer than five words.
fn around(sentence: &str, at: f32) -> String {
    let words: Vec<&str> = sentence.split_whitespace().collect();
    let centre = (at * words.len() as f32).floor() as usize;
    let reach = (words.len() / 6).max(5);
    let from = centre.saturating_sub(reach);
    let to = (centre + reach + 1).min(words.len());
    words[from.min(to)..to].join(" ")
}

/// An engine's answer written the way the word it answers is: a lowercase word in the middle
/// of a line comes back from the engine as though it were a sentence, "Desconocido" for
/// "unfamiliar", and drawn over the line it reads as a name. An answer that is capitalised
/// through - an abbreviation - is left as it is, and so is any answer in a language that
/// writes its nouns with a capital: "perro" is "Hund".
fn cased_like(answer: &str, word: &str, into: &Lang) -> String {
    if matches!(into.0.as_str(), "de" | "lb") {
        return answer.to_string();
    }
    let starts_small = word.chars().next().is_some_and(char::is_lowercase);
    let mut letters = answer.chars();
    let (Some(first), second) = (letters.next(), letters.next()) else {
        return answer.to_string();
    };
    let shouting = second.is_some_and(char::is_uppercase);
    if starts_small && first.is_uppercase() && !shouting {
        first.to_lowercase().chain(answer.chars().skip(1)).collect()
    } else {
        answer.to_string()
    }
}

/// A gloss cut to what an inline annotation can carry, on a word boundary where there is one.
///
/// Cut mid-word, an annotation reads as a different word; cut at a space, it reads as the
/// beginning of the right one. The ellipsis says that there is more, which the card has.
/// Whether a word is a name, by its capital: in the middle of a sentence, in a language that
/// capitalises nothing else there.
fn a_name(text: &str, start_utf16: u32, spelling: &str, lang: &Lang) -> bool {
    !crate::resolve::capitalises_nouns(&lang.0)
        && spelling.chars().next().is_some_and(char::is_uppercase)
        && !starts_sentence(text, start_utf16)
}

/// Whether the word at this offset starts a sentence: nothing but space before it in the run,
/// or the end of one - a full stop, a question or exclamation mark, a colon - with an opening
/// quotation mark or bracket allowed between.
fn starts_sentence(text: &str, start_utf16: u32) -> bool {
    let mut offset = 0u32;
    let mut before: Vec<char> = Vec::new();
    for c in text.chars() {
        if offset >= start_utf16 {
            break;
        }
        before.push(c);
        offset += c.len_utf16() as u32;
    }
    let previous = before.iter().rev().find(|c| {
        !c.is_whitespace() && !matches!(c, '"' | '“' | '„' | '«' | '»' | '(' | '[' | '¿' | '¡')
    });
    match previous {
        None => true,
        Some('.') => !abbreviated(&before),
        Some(c) => matches!(c, '!' | '?' | ':' | '…'),
    }
}

/// Whether the full stop that text ends with closes an abbreviation rather than a sentence:
/// "Mr. Bennet", "U.S. District Judge", "Timothy J. Kelly". Read as a sentence's end, the
/// name after it was read as an ordinary word, and "Bennet" was drawn as a herb.
fn abbreviated(before: &[char]) -> bool {
    let end = before
        .iter()
        .rposition(|c| *c == '.')
        .unwrap_or(before.len());
    let start = before[..end]
        .iter()
        .rposition(|c| c.is_whitespace() || matches!(c, '"' | '“' | '(' | '['))
        .map_or(0, |at| at + 1);
    let word: String = before[start..end].iter().collect();
    if word.is_empty() {
        return false;
    }
    // An initial, or a run of them: "J.", "U.S.".
    if word
        .split('.')
        .all(|part| part.chars().count() == 1 && part.chars().all(char::is_uppercase))
    {
        return true;
    }
    TITLES.contains(&word.to_lowercase().as_str())
}

/// Abbreviations a full stop closes in the middle of a sentence, in the languages read here.
const TITLES: &[&str] = &[
    "mr", "mrs", "ms", "dr", "prof", "st", "sr", "jr", "mt", "vs", "etc", "e.g", "i.e", "no",
    "vol", "fig", "sra", "srta", "dra", "hr", "fr", "frau", "mme", "mlle", "sig",
];

/// Whether every sense is a note about grammar: "Obsolete form of its", "Misspelling of its".
/// Such a reading is another word's spelling, and what it says is that word's meaning.
pub(crate) fn only_grammar(glosses: &[String]) -> bool {
    !glosses.is_empty() && glosses.iter().all(|gloss| about_grammar(gloss))
}

/// Whether the senses a word is drawn from would draw different words.
///
/// "banco" is "bank" and "bench", "parque" is "park" and "parking lot": drawn from the first
/// sense alone, a line about a bench says "bank". Only the first few senses count, since they
/// are the ones a dictionary puts the common meanings in, and senses that are notes about
/// grammar are not meanings to choose between.
fn several_meanings(answer: &crate::resolve::Answer) -> bool {
    let mut first: Option<String> = None;
    for sense in answer.glosses.iter().take(SENSES_CONSIDERED) {
        let Some(drawn) = plain(sense) else { continue };
        let Some(term) = crate::gloss::terms(&drawn).into_iter().next() else {
            continue;
        };
        match &first {
            None => first = Some(term),
            Some(had) if *had != term => return true,
            Some(_) => {}
        }
    }
    false
}

/// How many of a word's senses are weighed against its translated line.
pub(crate) const SENSES_CONSIDERED: usize = 6;

/// What a word is drawn as over the page, out of what a dictionary says it means.
///
/// A dictionary writes for a card: "dog (the species Canis familiaris, ...)", "masculine
/// singular definite article; the", "first-person singular present indicative of caminar".
/// Over the page there is room for the word and nothing else, so what is drawn is the word:
/// the first sense that is a meaning rather than a note about grammar, without what its
/// parentheses explain, and of its alternatives the first one that is not itself such a note.
/// The card still shows every sense as the dictionary wrote it.
fn inline_of(senses: &[String]) -> Option<String> {
    senses.iter().find_map(|sense| plain(sense))
}

/// The word a card about this answer leads with: the one the page draws over it, in full.
///
/// One rule for both, so a reader who sees "the" over "die" and points at it is not told
/// "nominative masculine singular definite article, the".
pub fn lead<D: AsRef<[u8]>>(answer: &crate::resolve::Answer, open: &Open<D>) -> Option<String> {
    drawn_as(answer, &answer.source, &answer.target, open)
}

/// Words a language always writes as one where they meet: Spanish "a el" is "al" and "de el"
/// "del", and French "au", "to the", read part by part was "a el".
fn contracted_in(words: &str, lang: &Lang) -> String {
    match lang.0.as_str() {
        "es" => match words {
            "a el" => "al".to_string(),
            "de el" => "del".to_string(),
            _ => words.to_string(),
        },
        _ => words.to_string(),
    }
}

/// What a word is drawn as, looking as far as it takes to find a meaning.
///
/// Its own senses first; then the other words the same spelling is, which the card offers
/// anyway; then, where all it says is that it is a form of another word - "third-person
/// singular present indicative of correre" - that word's meaning. Only when none of that
/// finds a meaning is the first sense drawn as the dictionary wrote it.
fn drawn_as<D: AsRef<[u8]>>(
    answer: &crate::resolve::Answer,
    lang: &Lang,
    target: &Lang,
    open: &Open<D>,
) -> Option<String> {
    // Read into a language other than English, a word is drawn as a word in that language or
    // not at all, and left for the engine. What a dictionary glosses it with is English -
    // "for", "tire", "As above, with the verb implied" - and English over a page being read
    // in Spanish is neither the page nor the reader's language. A contraction with no word of
    // its own is the words it contracts, which the engine says: the other readings its
    // spelling reaches are "its" misspelled.
    // A form is drawn as its meaning in that form: "corre" as "runs", "è" as "is", not as the
    // infinitive the dictionary gives the meaning in.
    if let Some(bare) = answer.paradigm.as_ref().and_then(|form| form.bare.clone()) {
        return Some(bare);
    }
    if target.0 != "en" {
        // A contraction is the words it contracts: German "im" is "in" and "dem", "en el".
        // Asked as a whole, it reached the one Spanish word glossed "in the", which nobody
        // has written for centuries. English contractions are left to the engine, whose parts
        // - "it" and "is" - are not what the reader would write for them.
        // Where the line said it with a contraction of the reader's own, that one.
        if answer.pos.as_deref() == Some("contraction") && lang.0 != "en" && answer.says.is_empty()
        {
            if let Some(parts) = answer.glosses.first().and_then(|gloss| contracted(gloss)) {
                let said: Option<Vec<String>> = parts
                    .iter()
                    .map(|part| {
                        let there = crate::resolve::read_in_context(part, None, lang, target, open);
                        drawn_as(&there, lang, target, open)
                    })
                    .collect();
                if let Some(said) = said {
                    return Some(contracted_in(&said.join(" "), target));
                }
            }
        }
        if let Some(word) = answer.says.first() {
            return Some(word.clone());
        }
        // Only a note about grammar points at another word: "To be able to" is a definition,
        // and the "of" in one led "can" to "a" and drew it as "un".
        // And only a note that is nothing but that: "will" is "used to express the future
        // tense, sometimes with an implication of volition", and its "of" drew it "volición".
        let first = answer.glosses.first().filter(|gloss| about_grammar(gloss));
        if let Some(pointed) = first.and_then(|gloss| crate::resolve::form_of_word(gloss)) {
            let there = crate::resolve::read_in_context(&pointed, None, lang, target, open);
            if let Some(word) = there.says.first() {
                return Some(word.clone());
            }
        }
        let contracted = answer.pos.as_deref() == Some("contraction");
        return answer
            .readings
            .iter()
            .filter(|reading| !contracted && !only_grammar(&reading.glosses))
            .find_map(|reading| reading.says.first())
            .cloned();
    }
    if let Some(found) = inline_of(&answer.says).or_else(|| inline_of(&answer.glosses)) {
        return Some(found);
    }
    // The word this one is a form of, before any other reading: that is still this reading,
    // said through the entry it points at - Portuguese "as" is the plural of "o", "the", and
    // the pronoun "as" beside it is a different word.
    let first = answer.glosses.first().or_else(|| answer.says.first());
    if let Some(pointed) = first.and_then(|gloss| points_at(gloss.as_str())) {
        let there = crate::resolve::read_in_context(&pointed, None, lang, target, open);
        if let Some(found) = inline_of(&there.says).or_else(|| inline_of(&there.glosses)) {
            return Some(found);
        }
    }
    for reading in answer.readings.iter().skip(1) {
        if let Some(found) = inline_of(&reading.says).or_else(|| inline_of(&reading.glosses)) {
            return Some(found);
        }
    }
    first
        .map(|sense| sense.trim().to_string())
        .filter(|text| !text.is_empty())
}

/// The words a contraction is made of, as its note spells them: "contraction of in + dem".
pub(crate) fn contracted(gloss: &str) -> Option<Vec<String>> {
    let lowered = gloss.to_lowercase();
    let at = lowered.find("contraction of ")? + "contraction of ".len();
    let rest = gloss[at..].split([';', ',', ':', '(']).next()?;
    // Joined by "+", or by spaces alone: Italian "della" is "contraction of di la".
    let parts: Vec<String> = rest
        .split(if rest.contains('+') { '+' } else { ' ' })
        .map(|part| part.trim().to_string())
        .filter(|part| !part.is_empty() && !part.contains(' '))
        .collect();
    (parts.len() >= 2).then_some(parts)
}

/// The word a note points at: what follows its last "of".
pub(crate) fn points_at(gloss: &str) -> Option<String> {
    let lowered = gloss.to_lowercase();
    let at = lowered.rfind(" of ")? + " of ".len();
    let word = gloss[at..]
        .split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | ':' | '(' | '.'))
        .next()?
        .trim();
    (!word.is_empty()).then(|| word.to_string())
}

/// A sense as a word, or nothing when all it says is grammar.
fn plain(sense: &str) -> Option<String> {
    // A note pointing at another word often carries that word's meaning in quotation marks -
    // "masculine plural of el (“the”)" - and that is the meaning.
    if about_grammar(sense) {
        if let Some(quoted) = quoted(sense) {
            return Some(quoted);
        }
    }
    let without = drop_parentheses(sense);
    let parts: Vec<&str> = without.split(';').map(str::trim).collect();
    if let Some(part) = parts
        .iter()
        .find(|part| !part.is_empty() && !about_grammar(part))
    {
        // Without the words that say how broad the sense is: "to like in a general sense".
        return Some(tidy(crate::resolve::without_scope(part)));
    }
    // Every part a note about grammar. Such a note usually ends with the meaning, after a
    // colon - "dative singular of der: the" - or a comma - "definite article, the".
    let note = parts.first()?;
    if let Some((_, after)) = note.split_once(':') {
        let after = after.trim();
        if !after.is_empty() && !about_grammar(after) {
            return Some(tidy(after));
        }
    }
    note.split(',')
        .map(str::trim)
        .skip(1)
        .find(|piece| !piece.is_empty() && !about_grammar(piece))
        .map(tidy)
}

/// What a sense quotes as the meaning, between curly quotation marks.
pub(crate) fn quoted(sense: &str) -> Option<String> {
    let start = sense.find('“')? + '“'.len_utf8();
    let end = start + sense[start..].find('”')?;
    let inside = drop_parentheses(sense[start..end].trim());
    (!inside.is_empty()).then(|| tidy(&inside))
}

/// One space between words, and no space or stray punctuation left where a parenthesis was.
fn tidy(text: &str) -> String {
    let joined = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out = joined
        .replace(" ,", ",")
        .replace(" .", ".")
        .replace(" ;", ";")
        .replace(" :", ":");
    while out.ends_with(['.', ',', ';', ':']) {
        out.pop();
    }
    out.trim().to_string()
}

/// Whether this part of a sense describes the word's grammar rather than what it means.
///
/// Two shapes: a note pointing at another word - "plural of perro", "inflection of correr" -
/// and a description of what kind of word it is - "masculine singular definite article". A
/// short meaning that merely contains one of these words, "person", is neither.
pub fn about_grammar(part: &str) -> bool {
    const GRAMMAR: &[&str] = &[
        "article",
        "inflection",
        "nominative",
        "accusative",
        "dative",
        "genitive",
        "ablative",
        "vocative",
        "locative",
        "instrumental",
        "contraction",
        "abbreviation",
        "alternative form",
        "spelling",
        "singular",
        "plural",
        "first-person",
        "second-person",
        "third-person",
        "participle",
        "indicative",
        "subjunctive",
        "imperative",
        "infinitive",
        "gerund",
        "used before",
        "used after",
        "tense",
        "forms the",
        "masculine",
        "feminine",
        "neuter",
        // Which degree of an adjective this is: "superlative degree of groß".
        "comparative",
        "superlative",
        // A note that only says which word this is a shape of: "apocopic form of mío, my",
        // "clipping of bicicleta", "short for Señor".
        "form of",
        "clipping of",
        "short for",
        "apocop",
    ];
    // What a parenthesis says qualifies the meaning and is not a note about grammar: "kid;
    // child (young person)" is a meaning.
    let lowered = drop_parentheses(part).to_lowercase();
    if lowered.contains("letter") && lowered.contains("name of the") {
        return true;
    }
    // Nothing but the names of a form, however short: "accusative masculine", "dative plural",
    // "third-person singular present" are where a dump lost the word they are forms of.
    const FORM_WORDS: &[&str] = &[
        "nominative",
        "accusative",
        "dative",
        "genitive",
        "ablative",
        "vocative",
        "locative",
        "instrumental",
        "singular",
        "plural",
        "dual",
        "masculine",
        "feminine",
        "neuter",
        "first-person",
        "second-person",
        "third-person",
        "present",
        "past",
        "preterite",
        "perfect",
        "imperfect",
        "future",
        "imperative",
        "subjunctive",
        "indicative",
        "conditional",
        "infinitive",
        "participle",
        "gerund",
        "definite",
        "indefinite",
        "strong",
        "weak",
        "mixed",
        "comparative",
        "superlative",
    ];
    // Words that join form names, and are a gloss of their own alone: "and" is "y", "I" is
    // "ich".
    const JOINING: &[&str] = &["and", "or", "i", "ii"];
    let named: Vec<&str> = lowered
        .split(|c: char| c.is_whitespace() || c == '/' || c == ',')
        .filter(|word| !word.is_empty())
        .collect();
    // Two names at least: one alone is as often a word - "present", "past", "perfect".
    if named
        .iter()
        .filter(|word| FORM_WORDS.contains(word))
        .count()
        >= 2
        && named
            .iter()
            .all(|word| FORM_WORDS.contains(word) || JOINING.contains(word))
    {
        return true;
    }
    let grammatical = GRAMMAR.iter().any(|word| lowered.contains(word));
    let points_elsewhere = lowered.contains(" of ");
    let words = lowered.split_whitespace().count();
    grammatical && (points_elsewhere || words > 2)
}

/// Whether a part names nothing but a form, even one name alone: "plural", "dative plural".
///
/// Only for a part already known to be about a form - nested under "inflection of meiner:",
/// or a sense the dictionary marks as a form of another word - since alone "present" and
/// "past" are as often words.
pub fn only_form_names(part: &str) -> bool {
    let lowered = drop_parentheses(part).to_lowercase();
    let named: Vec<&str> = lowered
        .split(|c: char| c.is_whitespace() || c == '/' || c == ',')
        .filter(|word| !word.is_empty())
        .collect();
    !named.is_empty()
        && named.iter().all(|word| {
            crate::paradigm::category_of(word).is_some() || matches!(*word, "and" | "or")
        })
}

/// The sense without what its parentheses and quotation marks add.
fn drop_parentheses(sense: &str) -> String {
    let mut out = String::with_capacity(sense.len());
    let mut depth = 0usize;
    for c in sense.chars() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out.trim().trim_end_matches([',', ':']).trim().to_string()
}

fn cut(text: &str, limit: usize) -> String {
    let units: Vec<char> = text.chars().collect();
    if units.len() <= limit {
        return text.to_string();
    }
    let head: String = units[..limit].iter().collect();
    match head.rfind(' ') {
        Some(space) if space >= limit / 2 => format!("{}…", &head[..space]),
        _ => format!("{head}…"),
    }
}

#[cfg(test)]
mod tests {

    /// A lowercase word's answer is lowercase too; an abbreviation keeps its capitals, and so
    /// does a German noun.
    #[test]
    fn an_answer_is_cased_like_its_word() {
        let es = Lang("es".into());
        assert_eq!(cased_like("Desconocido", "unfamiliar", &es), "desconocido");
        assert_eq!(
            cased_like("De inmediato", "immediately", &es),
            "de inmediato"
        );
        assert_eq!(cased_like("EE. UU.", "us", &es), "EE. UU.");
        assert_eq!(cased_like("Berlín", "Berlin", &es), "Berlín");
        assert_eq!(cased_like("Hund", "perro", &Lang("de".into())), "Hund");
    }

    use super::*;
    use crate::answer::InlineMode;

    fn options(mode: InlineMode, density: u32) -> AnnotateOptions {
        AnnotateOptions {
            mode,
            density,
            narrow: false,
            accent: None,
            seen: Vec::new(),
            counts: HashMap::new(),
            seed: 0,
            accents: Default::default(),
        }
    }

    fn runs(text: &str) -> Vec<TextRun> {
        vec![TextRun {
            id: 7,
            text: text.to_string(),
            lang_hint: None,
        }]
    }

    fn nothing_open<'a>() -> Open<'a, Vec<u8>> {
        Open::default()
    }

    #[test]
    fn every_word_becomes_a_token_where_the_host_will_find_it() {
        let (tokens, _) = annotate(
            &runs("El perro corre"),
            &Lang("es".into()),
            &Lang("de".into()),
            &nothing_open(),
            &options(InlineMode::Meaning, 1),
        );
        assert_eq!(tokens.len(), 3);
        assert_eq!(tokens[1].spelling, "perro");
        assert_eq!((tokens[1].start, tokens[1].end), (3, 8));
        assert_eq!(tokens[1].run_id, 7);
    }

    #[test]
    fn with_no_pack_every_drawn_word_is_a_miss() {
        let (tokens, misses) = annotate(
            &runs("El perro corre"),
            &Lang("es".into()),
            &Lang("de".into()),
            &nothing_open(),
            &options(InlineMode::Meaning, 1),
        );
        assert_eq!(misses.len(), tokens.len());
        assert!(misses.iter().all(|m| m.need == Need::Gloss));
        assert!(tokens.iter().all(|t| t.state == AnswerState::NoPack));
    }

    #[test]
    fn nothing_is_drawn_and_nothing_is_asked_when_the_layer_is_off() {
        let (tokens, misses) = annotate(
            &runs("El perro corre"),
            &Lang("es".into()),
            &Lang("de".into()),
            &nothing_open(),
            &options(InlineMode::Off, 1),
        );
        assert!(tokens.iter().all(|t| !t.inline));
        assert!(misses.is_empty());
    }

    #[test]
    fn a_word_the_reader_asked_about_is_always_drawn() {
        let mut chosen = options(InlineMode::Meaning, 50);
        chosen.seen = vec!["Perro".into()];
        let (tokens, _) = annotate(
            &runs("El perro corre por el camino"),
            &Lang("es".into()),
            &Lang("de".into()),
            &nothing_open(),
            &chosen,
        );
        let perro = tokens.iter().find(|t| t.spelling == "perro").unwrap();
        assert!(perro.inline);
    }

    #[test]
    fn the_names_of_a_form_are_grammar_and_a_word_is_not() {
        for note in [
            "accusative masculine",
            "dative plural",
            "third-person singular present",
            "nominative/accusative singular feminine",
            "second-person plural subjunctive I",
        ] {
            assert!(about_grammar(note), "{note}");
        }
        for word in ["and", "I", "or", "plus, and", "present", "animal"] {
            assert!(!about_grammar(word), "{word}");
        }
    }

    #[test]
    fn a_page_annotated_in_pieces_picks_what_it_would_whole() {
        let first = "el perro y el gato y el perro del camino y el banco";
        let second = "el perro corre y el gato duerme y el perro come en el camino";
        let es = Lang("es".into());
        let sound = options(InlineMode::Sound, 3);
        let whole = annotate(
            &[
                TextRun {
                    id: 1,
                    text: first.into(),
                    lang_hint: None,
                },
                TextRun {
                    id: 2,
                    text: second.into(),
                    lang_hint: None,
                },
            ],
            &es,
            &es,
            &nothing_open(),
            &sound,
        )
        .0;
        let (before, _) = annotate(&runs(first), &es, &es, &nothing_open(), &sound);
        let mut counts = HashMap::new();
        for token in &before {
            *counts.entry(token.spelling.to_lowercase()).or_insert(0) += 1;
        }
        let after = annotate(
            &runs(second),
            &es,
            &es,
            &nothing_open(),
            &AnnotateOptions {
                counts,
                ..sound.clone()
            },
        )
        .0;
        let picked = |tokens: &[Token]| tokens.iter().map(|t| t.inline).collect::<Vec<_>>();
        let pieces: Vec<bool> = picked(&before).into_iter().chain(picked(&after)).collect();
        assert_eq!(picked(&whole), pieces);
        // And counting the second piece from zero would not have: the check means something.
        let fresh = annotate(&runs(second), &es, &es, &nothing_open(), &sound).0;
        assert_ne!(picked(&whole)[before.len()..], picked(&fresh)[..]);
    }

    #[test]
    fn a_sparse_page_draws_less_than_a_dense_one() {
        let text = "El perro corre por el camino y descansa en el banco del parque";
        let dense = annotate(
            &runs(text),
            &Lang("es".into()),
            &Lang("de".into()),
            &nothing_open(),
            &options(InlineMode::Meaning, 1),
        )
        .0;
        let sparse = annotate(
            &runs(text),
            &Lang("es".into()),
            &Lang("de".into()),
            &nothing_open(),
            &options(InlineMode::Meaning, 50),
        )
        .0;
        let drawn = |tokens: &[Token]| tokens.iter().filter(|t| t.inline).count();
        assert!(
            drawn(&sparse) < drawn(&dense),
            "sparse drew as much as dense"
        );
    }

    #[test]
    fn an_engines_answer_is_marked_as_one() {
        let (mut tokens, _) = annotate(
            &runs("perro"),
            &Lang("es".into()),
            &Lang("de".into()),
            &nothing_open(),
            &options(InlineMode::Meaning, 1),
        );
        complete(
            &mut tokens,
            &[EngineResult {
                token_index: 0,
                gloss: Some("Hund".into()),
                ipa: None,
                sentence: None,
                engine: "bergamot".into(),
            }],
            &options(InlineMode::Meaning, 1),
            &Lang("de".into()),
            &nothing_open(),
        );
        assert_eq!(tokens[0].gloss.as_deref(), Some("Hund"));
        assert_eq!(tokens[0].state, AnswerState::Guess);
        assert!(matches!(
            tokens[0].provenance,
            Some(Provenance::Guess { .. })
        ));
    }

    #[test]
    fn a_long_gloss_is_cut_where_a_word_ends() {
        assert_eq!(cut("reading room in a library", 18), "reading room in a…");
        assert_eq!(cut("Hund", 18), "Hund");
    }

    #[test]
    fn a_run_that_needs_a_lexicon_is_left_whole() {
        let (tokens, misses) = annotate(
            &runs("日本語のテキスト"),
            &Lang("ja".into()),
            &Lang("de".into()),
            &nothing_open(),
            &options(InlineMode::Meaning, 1),
        );
        assert!(tokens.is_empty());
        assert!(misses.is_empty());
    }

    #[test]
    fn a_word_is_looked_for_where_its_translation_would_be() {
        let line = "Las listas y las reseñas de productos están separadas del Seal, pero como \
                    la mayoría de los sitios de revisión hoy en día ganan comisiones de \
                    afiliados cuando los lectores compran a través de sus enlaces.";
        let early = around(line, 0.2);
        assert!(early.contains("reseñas") && !early.contains("revisión"));
        let later = around(line, 0.55);
        assert!(later.contains("revisión") && !later.contains("reseñas"));
    }

    #[test]
    fn a_capital_in_the_middle_of_a_sentence_is_a_name() {
        let text = "most review sites, like Consumer Reports, buy anonymously.";
        let english = Lang("en".into());
        assert!(a_name(text, 24, "Consumer", &english));
        assert!(!a_name(text, 5, "review", &english));
        assert!(!a_name("Reviews are separate.", 0, "Reviews", &english));
        assert!(!a_name(
            "ein Hund bellt, der Hund",
            4,
            "Hund",
            &Lang("de".into())
        ));
    }
}
