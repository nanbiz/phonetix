//! The browser's way into the core.
//!
//! A thin wrapper and nothing else: no logic lives here, because anything that decides
//! something would then exist only for one platform, which is the drift this arrangement is
//! meant to make impossible. What crosses the boundary is a pack's bytes, once, and a word at
//! a time after that.

use std::collections::HashMap;

use lexcore::annotate::{annotate, complete};
use lexcore::answer::{AnnotateOptions, EngineResult, InlineMode, Lang, TextRun, Token};
use lexcore::resolve::Open;
use lexpack::Pack;
use wasm_bindgen::prelude::*;

/// How many terms two glosses share, which is what decides whether a word in one language
/// answers a word in another.
#[wasm_bindgen]
pub fn overlap(source: &str, target: &str) -> usize {
    lexcore::gloss::overlap(source, target)
}

/// The candidate that shares most, or nothing when the best does not clearly beat the rest.
///
/// Returns -1 for no answer rather than throwing, since an ambiguous join is an ordinary
/// outcome the host handles by falling to its engine, not an error.
#[wasm_bindgen]
pub fn best_of(source: &str, candidates: Vec<String>, margin: usize) -> i32 {
    let refs: Vec<&str> = candidates.iter().map(|s| s.as_str()).collect();
    match lexcore::gloss::best_of(source, &refs, margin) {
        Some(i) => i as i32,
        None => -1,
    }
}

/// A transcription in a language, symbol by symbol, as JSON.
#[wasm_bindgen]
pub fn symbols(ipa: &str, lang: &str) -> String {
    lexcore::json::symbols_of(&lexcore::symbols::explain_in(ipa, lang))
}

/// A transcription a voice produced, with its stress marks where a transcription has them.
#[wasm_bindgen(js_name = stressAtSyllable)]
pub fn stress_at_syllable(ipa: &str) -> String {
    lexcore::symbols::stress_at_syllable(ipa)
}

/// A transcription as it is shown over a word, given what the reader asked for.
#[wasm_bindgen]
pub fn display(ipa: &str, narrow: bool) -> String {
    lexcore::symbols::display(ipa, narrow)
}

/// What a Wiktionary page says about a word in one language, as JSON.
///
/// Reading the page is the same work on both platforms; fetching it is each host's own, so
/// only the reading is here.
#[wasm_bindgen(js_name = readWiktionary)]
pub fn read_wiktionary(wikitext: &str, lang: &str) -> String {
    match lexcore::wiktionary::parse(wikitext, Some(lang)) {
        Some(said) => lexcore::json::said(&said),
        None => "null".to_string(),
    }
}

/// Several words a reader selected, as JSON. What answers a phrase is always the engine.
#[wasm_bindgen]
pub fn phrase(text: &str, said: &str, source: &str, target: &str) -> String {
    lexcore::json::of(&lexcore::resolve::phrase(
        text,
        said,
        &Lang(source.into()),
        &Lang(target.into()),
    ))
}

/// One of the dictionaries the product ships, turned into a pack this can read.
///
/// The maps travel as a fraction of what a pack is, so every language can be carried rather
/// than fetched, and the language a reader actually reads becomes a pack the first time they
/// read it. The bytes in are the file as it ships, gzipped; the bytes out are a pack, or
/// nothing where the file is not one of ours.
#[wasm_bindgen(js_name = buildIpaPack)]
pub fn build_ipa_pack(lang: &str, gzipped: &[u8], built: f64) -> Option<Box<[u8]>> {
    lexcore::packing::ipa_pack(lang, gzipped, built.max(0.0) as u64)
        .map(|bytes| bytes.into_boxed_slice())
}

/// A transcription in an accent, where that accent's difference is a rule.
#[wasm_bindgen(js_name = inAccent)]
pub fn in_accent(ipa: &str, accent: &str, word: &str) -> String {
    lexcore::accent::apply(ipa, accent, word)
}

/// The core, holding whatever packs the host has given it.
///
/// The bytes are taken rather than borrowed: a browser's buffer belongs to the garbage
/// collector and there is nothing to borrow it from for as long as a pack is open.
#[wasm_bindgen]
pub struct Core {
    packs: HashMap<String, Pack<Vec<u8>>>,
    /// The language model, where the host has given it one. Detection is off until it has.
    model: Option<lexcore::detect::Model>,
    /// The homograph classifiers, one per language, where the host has given them.
    classifiers: std::collections::HashMap<String, lexcore::homographs::Classifier>,
    /// The batches the host is still drawing, kept so that what its engines answer joins the
    /// same tokens rather than a second set the host stitched together itself.
    batches: HashMap<u64, (Vec<Token>, AnnotateOptions)>,
    next_batch: u64,
}

#[wasm_bindgen]
impl Core {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Core {
        Core {
            packs: HashMap::new(),
            model: None,
            classifiers: HashMap::new(),
            batches: HashMap::new(),
            next_batch: 1,
        }
    }

    /// Take a pack's bytes. Returns the language it turned out to be for, or throws when the
    /// bytes are not a pack this reader knows.
    #[wasm_bindgen(js_name = openPack)]
    pub fn open_pack(&mut self, bytes: Vec<u8>) -> Result<String, JsError> {
        let pack = Pack::open(bytes).map_err(|e| JsError::new(&format!("{e:?}")))?;
        let lang = pack.lang().to_string();
        self.packs.insert(lang.clone(), pack);
        Ok(lang)
    }

    /// Take the language model's bytes.
    #[wasm_bindgen(js_name = openModel)]
    pub fn open_model(&mut self, bytes: Vec<u8>) -> Result<usize, JsError> {
        let model =
            lexcore::detect::Model::open(&bytes).map_err(|e| JsError::new(&format!("{e:?}")))?;
        let languages = model.languages().len();
        self.model = Some(model);
        Ok(languages)
    }

    /// Take a language's homograph classifier. Returns how many spellings it knows.
    ///
    /// A trained decision list for the words a language writes the same and says differently.
    /// Optional: without one a homograph is still decided by the word before it where that
    /// decides, and asked about where it does not.
    #[wasm_bindgen(js_name = openHomographs)]
    pub fn open_homographs(&mut self, lang: &str, bytes: &[u8]) -> Result<usize, JsError> {
        let it = lexcore::homographs::Classifier::open(bytes)
            .map_err(|e| JsError::new(&format!("{e:?}")))?;
        let known = it.len();
        self.classifiers.insert(lang.to_string(), it);
        Ok(known)
    }

    /// What language a piece of text is in, as JSON, or nothing when no model is open.
    #[wasm_bindgen]
    pub fn detect(&self, text: &str) -> String {
        match &self.model {
            Some(model) => lexcore::json::guess(&model.detect(text)),
            None => lexcore::json::guess(&lexcore::detect::Guess {
                language: None,
                reliable: false,
                scores: Vec::new(),
            }),
        }
    }

    /// What each run of text is in, judged on its own.
    ///
    /// A page is not always in one language: an English video title on a German page is
    /// English, and transcribing it as German is how a reader is told a word is said in a way
    /// nobody says it. Each run that says enough answers for itself; the rest are left to the
    /// caller, which knows what the page as a whole turned out to be.
    #[wasm_bindgen(js_name = readRuns)]
    pub fn read_runs(&self, texts: Vec<String>) -> String {
        // By what the detector calls reliable for the run alone, as the phone judges a line:
        // a screen's rule wants eight words, and the lines a page writes around its text - a
        // title, a notice - have fewer.
        let each: Vec<String> = texts
            .iter()
            .map(|text| {
                let words = text.split_whitespace().count();
                let said = self.model.as_ref().map(|model| model.detect(text));
                let language = said.and_then(|said| said.language.filter(|_| said.reliable));
                lexcore::json::screen(&lexcore::detect::Screen {
                    language,
                    words,
                    enough: true,
                })
            })
            .collect();
        format!("[{}]", each.join(","))
    }

    /// What a screenful of text is in, and whether it said enough to judge.
    #[wasm_bindgen(js_name = readScreen)]
    pub fn read_screen(&self, text: &str) -> String {
        lexcore::json::screen(&lexcore::detect::read_screen(self.model.as_ref(), text))
    }

    #[wasm_bindgen(js_name = closePack)]
    pub fn close_pack(&mut self, lang: &str) {
        self.packs.remove(lang);
    }

    /// Which languages the core can answer for.
    #[wasm_bindgen]
    pub fn languages(&self) -> Vec<String> {
        let mut out: Vec<String> = self.packs.keys().cloned().collect();
        out.sort();
        out
    }

    /// The words for something a reader typed in their own language, in the one they are
    /// learning, out of the dictionaries alone, best first. See [lexcore::resolve::word_for].
    #[wasm_bindgen(js_name = wordFor)]
    pub fn word_for(&self, text: &str, typed_in: &str, wanted_in: &str) -> Vec<String> {
        match self.packs.get(wanted_in) {
            Some(wanted) => lexcore::resolve::word_for(
                text,
                &Lang(typed_in.into()),
                wanted,
                self.packs.get(typed_in),
            ),
            None => Vec::new(),
        }
    }

    /// Everything a typed word can mean in the language it is wanted in, as JSON: an array of
    /// `{"word","pos","hint","ipa"}`, commonest first. What the panel lists for a single word.
    #[wasm_bindgen]
    pub fn meanings(&self, text: &str, typed_in: &str, wanted_in: &str) -> String {
        let found = lexcore::resolve::meanings(
            text,
            &Lang(typed_in.into()),
            &Lang(wanted_in.into()),
            self.packs.get(wanted_in),
            self.packs.get(typed_in),
        );
        lexcore::json::meanings(&found)
    }

    /// Whether what a reader typed into the panel is in their own language rather than the one
    /// they are learning. See [lexcore::resolve::typed_in_mine].
    #[wasm_bindgen(js_name = typedInMine)]
    pub fn typed_in_mine(&self, text: &str, mine: &str, learning: &str) -> bool {
        lexcore::resolve::typed_in_mine(
            text,
            &Lang(learning.into()),
            self.packs.get(mine),
            self.packs.get(learning),
            self.model.as_ref(),
        )
    }

    /// What a recogniser wrote down in a language, put right against that language's pack, or
    /// as it was where no pack is open. See [lexcore::resolve::heard].
    #[wasm_bindgen]
    pub fn heard(&self, text: &str, lang: &str) -> String {
        self.packs.get(lang).map_or_else(
            || text.to_string(),
            |pack| lexcore::resolve::heard(text, pack),
        )
    }

    /// How often a word is met in running text in a language. See [lexcore::resolve::met].
    #[wasm_bindgen]
    pub fn met(&self, word: &str, lang: &str) -> f64 {
        self.packs
            .get(lang)
            .map_or(0.0, |pack| lexcore::resolve::met(pack, word) as f64)
    }

    /// Where the words around the one at [at] are one entry of [source]'s dictionary, as its
    /// start and end in [words]; nothing where they are not.
    #[wasm_bindgen(js_name = phraseAround)]
    pub fn phrase_around(&self, source: &str, words: Vec<String>, at: u32) -> Vec<u32> {
        let Some(pack) = self.packs.get(source) else {
            return Vec::new();
        };
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        lexcore::resolve::phrase_around(pack, &words, at as usize)
            .map(|(start, end)| vec![start as u32, end as u32])
            .unwrap_or_default()
    }

    /// Where the words around the one at [at] are an expression the reader means, given the
    /// line [drawn] translated, as its start and end; empty where the word is meant alone.
    #[wasm_bindgen(js_name = meantAround)]
    pub fn meant_around(
        &self,
        words: Vec<String>,
        at: u32,
        source: &str,
        target: &str,
        drawn: &str,
    ) -> Vec<u32> {
        let open = Open {
            source: self.packs.get(source),
            target: self.packs.get(target),
            ipa_only: false,
            accent: "",
            accent_pack: None,
            said: Some(drawn).filter(|it| !it.is_empty()),
            classifier: self.classifiers.get(source),
            others: None,
            defines: self.packs.get(&format!("def-{source}")),
            in_reader: self.packs.get(&format!("{source}-in-{target}")),
        };
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        lexcore::resolve::meant_around(
            &words,
            at as usize,
            &lexcore::answer::Lang(source.into()),
            &lexcore::answer::Lang(target.into()),
            &open,
        )
        .map(|(start, end)| vec![start as u32, end as u32])
        .unwrap_or_default()
    }

    /// One word, as JSON, because an Answer is a tree and the boundary carries text.
    #[wasm_bindgen(js_name = lookUp)]
    pub fn look_up(
        &self,
        spelling: &str,
        source: &str,
        target: &str,
        accent: &str,
        // The word before it on the page, which decides a spelling that is several words.
        // Empty where the host does not know it, and then the card asks instead.
        before: &str,
        // What the page drew over the word where it had decided which word it was, so the
        // card opens on that reading. Empty where it had not, and then the card asks.
        drawn: &str,
    ) -> String {
        let open = Open {
            source: self.packs.get(source),
            target: self.packs.get(target),
            ipa_only: false,
            accent,
            accent_pack: self.packs.get(accent),
            said: Some(drawn).filter(|it| !it.is_empty()),
            classifier: self.classifiers.get(source),
            others: None,
            // What the language's own Wiktionary says, where its pack is held beside it.
            defines: self.packs.get(&format!("def-{source}")),
            in_reader: self.packs.get(&format!("{source}-in-{target}")),
        };
        let answer = lexcore::resolve::card_in_context(
            spelling,
            if before.is_empty() {
                None
            } else {
                Some(before)
            },
            &Lang(source.into()),
            &Lang(target.into()),
            &open,
        );
        // Led by the word the page draws for it, so a card never contradicts its page.
        lexcore::json::card(&answer, lexcore::annotate::lead(&answer, &open).as_deref())
    }

    /// Annotate a batch of runs: one token per word, and the misses the host's engines should
    /// try to fill.
    ///
    /// The runs arrive as three parallel arrays rather than as JSON, because the host has them
    /// as arrays already and serialising a page's text to parse it straight back is a copy of
    /// every word for nothing. An empty language hint means the batch's own source language.
    // Thirteen arguments because that is what one pass over a page needs and the boundary carries
    // values rather than objects: a struct here would be a JavaScript object marshalled into
    // Rust, which is the copy this signature exists to avoid.
    #[allow(clippy::too_many_arguments)]
    #[wasm_bindgen]
    pub fn annotate(
        &mut self,
        run_ids: Vec<u32>,
        texts: Vec<String>,
        hints: Vec<String>,
        source: &str,
        target: &str,
        mode: &str,
        density: u32,
        narrow: bool,
        accent: String,
        seen: Vec<String>,
        counted: Vec<String>,
        counts: Vec<u32>,
        seed: u32,
        accent_langs: Vec<String>,
        accent_ids: Vec<String>,
    ) -> String {
        let runs: Vec<TextRun> = run_ids
            .iter()
            .zip(texts.iter())
            .enumerate()
            .map(|(at, (id, text))| TextRun {
                id: *id,
                text: text.clone(),
                lang_hint: hints
                    .get(at)
                    .filter(|hint| !hint.is_empty())
                    .map(|hint| Lang(hint.clone())),
            })
            .collect();
        let open = Open {
            source: self.packs.get(source),
            target: self.packs.get(target),
            ipa_only: false,
            accent: &accent,
            accent_pack: self.packs.get(&accent),
            said: None,
            classifier: self.classifiers.get(source),
            others: Some(&self.packs),
            defines: None,
            in_reader: self.packs.get(&format!("{source}-in-{target}")),
        };
        let options = AnnotateOptions {
            mode: match mode {
                "meaning" => InlineMode::Meaning,
                "sound" => InlineMode::Sound,
                "both" => InlineMode::Both,
                _ => InlineMode::Off,
            },
            density,
            narrow,
            accent: if accent.is_empty() {
                None
            } else {
                Some(accent.clone())
            },
            seen,
            counts: counted.into_iter().zip(counts).collect(),
            seed,
            accents: accent_langs.into_iter().zip(accent_ids).collect(),
        };
        let (tokens, misses) = annotate(
            &runs,
            &Lang(source.into()),
            &Lang(target.into()),
            &open,
            &options,
        );
        let id = self.next_batch;
        self.next_batch += 1;
        let written = lexcore::json::batch(id, &tokens, &misses);
        self.batches.insert(id, (tokens, options));
        written
    }

    /// Fill in what the host's engines answered, and hand back the batch it belongs to.
    ///
    /// A batch the core no longer holds comes back empty rather than throwing: the reader has
    /// moved on, and a page that scrolled away is not an error.
    #[wasm_bindgen]
    #[allow(clippy::too_many_arguments)]
    pub fn complete(
        &mut self,
        batch: u64,
        indices: Vec<u32>,
        glosses: Vec<String>,
        ipas: Vec<String>,
        sentences: Vec<String>,
        source: &str,
        target: &str,
        accent: String,
        engine: &str,
    ) -> String {
        let Some((mut tokens, options)) = self.batches.remove(&batch) else {
            return lexcore::json::batch(batch, &[], &[]);
        };
        let results: Vec<EngineResult> = indices
            .iter()
            .enumerate()
            .map(|(at, index)| EngineResult {
                token_index: *index,
                gloss: glosses.get(at).filter(|text| !text.is_empty()).cloned(),
                ipa: ipas.get(at).filter(|text| !text.is_empty()).cloned(),
                sentence: sentences.get(at).filter(|text| !text.is_empty()).cloned(),
                engine: engine.to_string(),
            })
            .collect();
        // The same packs the batch was drawn with: a word read again because its sentence has
        // been translated is read by the cascade, not patched here.
        let open = Open {
            source: self.packs.get(source),
            target: self.packs.get(target),
            ipa_only: false,
            accent: &accent,
            accent_pack: self.packs.get(&accent),
            said: None,
            classifier: self.classifiers.get(source),
            others: Some(&self.packs),
            defines: None,
            in_reader: self.packs.get(&format!("{source}-in-{target}")),
        };
        complete(
            &mut tokens,
            &results,
            &options,
            &Lang(target.to_string()),
            &open,
        );
        let written = lexcore::json::batch(batch, &tokens, &[]);
        self.batches.insert(batch, (tokens, options));
        written
    }

    /// The reader's frequency bar, as the densities it maps to.
    ///
    /// A hundred and one steps, which is the whole bar: the settings view draws a slider and
    /// needs to say what each position means, and asking across the boundary on every drag
    /// step would be a message per pixel.
    #[wasm_bindgen]
    pub fn curve(&self) -> Vec<u32> {
        (0..=100)
            .map(|step| lexcore::sprinkle::density_for_pos(step as f64 / 100.0))
            .collect()
    }

    /// Give up a batch the host has finished drawing.
    #[wasm_bindgen(js_name = dropBatch)]
    pub fn drop_batch(&mut self, batch: u64) {
        self.batches.remove(&batch);
    }
}

impl Default for Core {
    fn default() -> Core {
        Core::new()
    }
}
