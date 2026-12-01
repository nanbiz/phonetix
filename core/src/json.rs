//! An answer as text, for the boundary.
//!
//! Both hosts read JSON and neither can be handed a Rust value, so this is where an Answer
//! becomes something they can parse. It is written by hand rather than derived, so the shape a
//! host reads is stated in one place: a field renamed in the core cannot quietly rename itself
//! in the browser and on the phone.
//!
//! It lives in the core rather than in either binding, because two copies of it would be two
//! shapes the moment one was edited.

use crate::resolve::Answer;

/// One answer, as JSON.
pub fn of(answer: &Answer) -> String {
    card(answer, None)
}

/// One answer as a card shows it: with the word it leads with, which is the word the page
/// would draw for it, so the card and the page never put two different words on one word.
pub fn card(answer: &Answer, lead: Option<&str>) -> String {
    format!(
        "{{\"state\":\"{:?}\",\"lead\":{},\"spelling\":{},\"lemma\":{},\"pos\":{},\
\"form\":{},\"ipa\":{},\"symbols\":{},\"narrow\":{},\"narrowSymbols\":{},\"says\":{},\"glosses\":{},\"example\":{},\
\"examples\":{},\"marks\":{},\"readings\":{},\"provenance\":{},\"source\":{},\"target\":{},\
\"paradigm\":{},\"saidIn\":{},\"spellingOf\":{},\"described\":{},\"parts\":{}}}",
        answer.state,
        lead.map(quoted).unwrap_or_else(|| "null".to_string()),
        quoted(&answer.spelling),
        maybe(&answer.lemma),
        maybe(&answer.pos),
        maybe(&answer.form),
        strings(&answer.ipa),
        // Each vowel's length is said in the language the word is in, which is known only
        // here, wherever in the core the transcription was explained.
        symbols_of(&crate::symbols::with_lengths(answer.symbols.clone(), &answer.source.0)),
        // The dictionary's narrow transcription, sound by sound, for a reader who asked for
        // narrow ones.
        maybe(&answer.narrow),
        symbols_of(
            &answer
                .narrow
                .as_deref()
                .map(|narrow| crate::symbols::explain_in(narrow, &answer.source.0))
                .unwrap_or_default()
        ),
        strings(&answer.says),
        strings(&answer.glosses),
        maybe(&answer.example),
        examples(&answer.examples),
        // What each sense is marked as, in the order the glosses are: a reader is owed that a
        // sense is archaic or regional before they use it.
        marks(&answer.marks),
        readings(&answer.readings),
        // Where the answer came from, which a card has to be able to say. Left out of this
        // shape, the surface that most owes a reader the difference between a dictionary and
        // a machine was the one surface that could not tell them.
        provenance(&answer.provenance),
        quoted(&answer.source.0),
        quoted(&answer.target.0),
        // Which form of its lemma the word is, and the word in every other value of each of
        // its categories, for a card to name and to move through.
        paradigm(&answer.paradigm),
        // The accent the transcription shown is said in, which a card names rather than the
        // one the reader chose: nothing where nobody labelled it.
        maybe(&answer.said_in),
        // The word this spelling is another way of writing, which a card names beside it.
        maybe(&answer.spelling_of),
        // What it is in the reader's language, as their own Wiktionary describes it.
        maybe(&answer.described),
        // The words of an expression read as one, each with what it is on its own.
        parts_of(&answer.parts),
    )
}

/// An expression's words, each with what it is on its own.
fn parts_of(parts: &[(String, String)]) -> String {
    let each: Vec<String> = parts
        .iter()
        .map(|(word, means)| format!("{{\"word\":{},\"means\":{}}}", quoted(word), quoted(means)))
        .collect();
    format!("[{}]", each.join(","))
}

/// A form as a card reads it: its place, where its ending starts, its meaning said in it, and
/// each category with the word in every value.
fn paradigm(form: &Option<crate::paradigm::Form>) -> String {
    let Some(form) = form else {
        return "null".to_string();
    };
    let place = |place: &crate::paradigm::Place| -> String {
        let values: Vec<String> = place
            .iter()
            .map(|(value, category)| {
                format!(
                    "{{\"value\":{},\"category\":{}}}",
                    quoted(value),
                    quoted(category)
                )
            })
            .collect();
        format!("[{}]", values.join(","))
    };
    let along: Vec<String> = form
        .along
        .iter()
        .map(|along| {
            let forms: Vec<String> = along
                .forms
                .iter()
                .map(|other| {
                    format!(
                        "{{\"place\":{},\"spelling\":{},\"here\":{},\"said\":{}}}",
                        place(&other.place),
                        quoted(&other.spelling),
                        other.here,
                        maybe(&other.said),
                    )
                })
                .collect();
            format!(
                "{{\"category\":{},\"forms\":[{}]}}",
                quoted(along.category),
                forms.join(",")
            )
        })
        .collect();
    format!(
        "{{\"place\":{},\"endingAt\":{},\"said\":{},\"joined\":{},\"along\":[{}]}}",
        place(&form.place),
        form.ending_at,
        maybe(&form.said),
        maybe(&form.joined),
        along.join(",")
    )
}

/// A batch of tokens and the misses in it, as the host reads them.
///
/// One object rather than two calls, because the host draws the tokens and asks its engines
/// about the misses in the same pass, and two calls could disagree about which batch they
/// were describing.
pub fn batch(id: u64, tokens: &[crate::answer::Token], misses: &[crate::answer::Miss]) -> String {
    let drawn: Vec<String> = tokens.iter().map(token).collect();
    let asked: Vec<String> = misses
        .iter()
        .map(|miss| {
            format!(
                "{{\"token\":{},\"need\":\"{:?}\"}}",
                miss.token_index, miss.need
            )
        })
        .collect();
    format!(
        "{{\"batch\":{},\"tokens\":[{}],\"misses\":[{}]}}",
        id,
        drawn.join(","),
        asked.join(",")
    )
}

/// One word of a run, with everything needed to draw it.
fn token(token: &crate::answer::Token) -> String {
    format!(
        "{{\"run\":{},\"start\":{},\"end\":{},\"spelling\":{},\"reading\":{},\"lang\":{},\
\"state\":\"{:?}\",\"gloss\":{},\"ipa\":{},\"glossIpa\":{},\"inline\":{},\"provenance\":{}}}",
        token.run_id,
        token.start,
        token.end,
        quoted(&token.spelling),
        maybe(&token.reading),
        quoted(&token.lang.0),
        token.state,
        maybe(&token.gloss),
        maybe(&token.ipa),
        maybe(&token.gloss_ipa),
        token.inline,
        provenance(&token.provenance),
    )
}

/// Where an answer came from, which the interface shows and never hides.
fn provenance(from: &Option<crate::answer::Provenance>) -> String {
    use crate::answer::Provenance;
    match from {
        None => "null".to_string(),
        Some(Provenance::Dictionary { pack }) => {
            format!("{{\"kind\":\"dictionary\",\"pack\":{}}}", quoted(pack))
        }
        Some(Provenance::Guess { engine }) => {
            format!("{{\"kind\":\"guess\",\"engine\":{}}}", quoted(engine))
        }
        Some(Provenance::Synthesised) => "{\"kind\":\"synthesised\"}".to_string(),
    }
}

/// What language a text was found to be in, and what every language scored.
pub fn guess(guess: &crate::detect::Guess) -> String {
    let scores: Vec<String> = guess
        .scores
        .iter()
        .map(|(code, score)| format!("{}:{score}", quoted(code)))
        .collect();
    format!(
        "{{\"language\":{},\"reliable\":{},\"scores\":{{{}}}}}",
        maybe(&guess.language),
        guess.reliable,
        scores.join(",")
    )
}

/// What a screenful of text was found to be in.
pub fn screen(screen: &crate::detect::Screen) -> String {
    format!(
        "{{\"language\":{},\"words\":{},\"enough\":{}}}",
        maybe(&screen.language),
        screen.words,
        screen.enough
    )
}

/// What a Wiktionary page says about a word in one language.
pub fn said(said: &crate::wiktionary::Said) -> String {
    format!(
        "{{\"lang\":{},\"ipa\":{},\"audio\":{},\"heard\":{}}}",
        quoted(&said.lang),
        strings(&said.ipa),
        strings(&said.audio),
        strings(&said.heard)
    )
}

/// A transcription symbol by symbol, each with what is known about that sound.
pub fn symbols_of(items: &[crate::symbols::Symbol]) -> String {
    let inner: Vec<String> = items
        .iter()
        .map(|symbol| {
            format!(
                "{{\"token\":{},\"name\":{},\"kind\":{},\"example\":{},\"audio\":{},\
\"wiki\":{},\"diagram\":{},\"seeing\":{},\"length\":{}}}",
                quoted(&symbol.token),
                quoted(&symbol.name),
                quoted(&symbol.kind),
                quoted(&symbol.example),
                quoted(&symbol.audio),
                quoted(&symbol.wiki),
                quoted(&symbol.diagram),
                quoted(&symbol.seeing),
                quoted(&symbol.length),
            )
        })
        .collect();
    format!("[{}]", inner.join(","))
}

/// The words a spelling is, where it is more than one.
fn readings(items: &[crate::resolve::Reading]) -> String {
    let inner: Vec<String> = items
        .iter()
        .map(|reading| {
            format!(
                "{{\"pos\":{},\"ipa\":{},\"says\":{},\"glosses\":{},\"marks\":{},\"examples\":{},\"described\":{}}}",
                maybe(&reading.pos),
                strings(&reading.ipa),
                strings(&reading.says),
                strings(&reading.glosses),
                marks(&reading.marks),
                examples(&reading.examples),
                maybe(&reading.described),
            )
        })
        .collect();
    format!("[{}]", inner.join(","))
}

/// Every sense's example or null, in the order the glosses came.
fn examples(items: &[Option<String>]) -> String {
    let inner: Vec<String> = items.iter().map(maybe).collect();
    format!("[{}]", inner.join(","))
}

/// The marks of every sense, as a list of lists in the order the glosses came.
fn marks(items: &[Vec<String>]) -> String {
    let inner: Vec<String> = items.iter().map(|sense| strings(sense)).collect();
    format!("[{}]", inner.join(","))
}

/// What a typed word can mean, as the panel reads it.
pub fn meanings(found: &[crate::resolve::Meaning]) -> String {
    let rows: Vec<String> = found
        .iter()
        .map(|m| {
            format!(
                "{{\"word\":{},\"pos\":{},\"hint\":{},\"ipa\":{}}}",
                quoted(&m.word),
                quoted(&m.pos),
                quoted(&m.hint),
                maybe(&m.ipa)
            )
        })
        .collect();
    format!("[{}]", rows.join(","))
}

fn strings(items: &[String]) -> String {
    let inner: Vec<String> = items.iter().map(|s| quoted(s)).collect();
    format!("[{}]", inner.join(","))
}

fn maybe(text: &Option<String>) -> String {
    match text {
        Some(text) => quoted(text),
        None => "null".to_string(),
    }
}

/// A string as JSON writes one.
///
/// The transcriptions are the reason this cannot be a format string: they are full of
/// characters that are ordinary in IPA and have to survive a parser exactly as they are.
fn quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::answer::{AnswerState, Lang};

    fn an_answer() -> Answer {
        Answer {
            state: AnswerState::Entry,
            spelling: "perro".into(),
            lemma: None,
            form: None,
            pos: Some("noun".into()),
            ipa: vec!["ˈpe.ro".into()],
            narrow: None,
            symbols: crate::symbols::explain("ˈpe.ro"),
            says: vec!["Hund".into()],
            glosses: vec!["dog".into()],
            marks: vec![vec!["masculine".into()]],
            readings: Vec::new(),
            example: Some("El perro ladra.".into()),
            examples: Vec::new(),
            provenance: None,
            source: Lang("es".into()),
            target: Lang("de".into()),
            paradigm: None,
            said_in: None,
            spelling_of: None,
            ipa_said_in: Vec::new(),
            parts: Vec::new(),
            described: None,
        }
    }

    #[test]
    fn the_words_a_spelling_is_are_all_there() {
        let mut answer = an_answer();
        answer.readings = vec![
            crate::resolve::Reading {
                pos: Some("noun".into()),
                ipa: vec!["bʊk".into()],
                says: vec!["Buch".into()],
                glosses: vec!["a bound volume".into()],
                marks: Vec::new(),
                examples: Vec::new(),
                described: None,
            },
            crate::resolve::Reading {
                pos: Some("verb".into()),
                ipa: vec!["bʊk".into()],
                says: vec!["buchen".into()],
                glosses: vec!["to reserve".into()],
                marks: Vec::new(),
                examples: Vec::new(),
                described: None,
            },
        ];
        let text = of(&answer);
        assert!(text.contains("\"readings\":[{"), "{text}");
        assert!(text.contains("\"says\":[\"Buch\"]"));
        assert!(text.contains("\"says\":[\"buchen\"]"));
    }

    #[test]
    fn an_answer_reads_back_as_the_host_expects() {
        let text = of(&an_answer());
        assert!(text.contains("\"state\":\"Entry\""));
        assert!(text.contains("\"spelling\":\"perro\""));
        assert!(text.contains("\"lemma\":null"));
        assert!(text.contains("\"says\":[\"Hund\"]"));
        assert!(text.contains("\"ipa\":[\"ˈpe.ro\"]"));
        assert!(text.contains("\"example\":\"El perro ladra.\""));
    }

    #[test]
    fn a_transcription_survives_being_written_out() {
        // A transcription is full of characters that are ordinary in IPA and would end a
        // string if they were let through unescaped.
        let mut answer = an_answer();
        answer.ipa = vec!["ˈzɪt͡sbaŋk".into(), "a\"b\\c".into()];
        answer.glosses = vec!["a gloss with a \"quote\" and a\nbreak".into()];
        let text = of(&answer);
        assert!(text.contains("ˈzɪt͡sbaŋk"));
        assert!(text.contains("a\\\"b\\\\c"), "{text}");
        assert!(text.contains("\\n"), "{text}");
        assert!(
            !text.contains('\n'),
            "a real break would end the line the host reads"
        );
    }

    #[test]
    fn every_string_is_closed() {
        // The cheapest guard against the thing that breaks a host silently: an odd number of
        // unescaped quotes.
        let mut answer = an_answer();
        answer.spelling = "a \"hard\" case".into();
        let text = of(&answer);
        let mut quotes = 0;
        let mut escaped = false;
        for c in text.chars() {
            match c {
                '\\' if !escaped => escaped = true,
                '"' if !escaped => quotes += 1,
                _ => escaped = false,
            }
        }
        assert_eq!(quotes % 2, 0, "{text}");
    }
}
