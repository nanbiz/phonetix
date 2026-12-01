// The reading core, as the extension holds it.
//
// One instance, in the background, because a pack is tens of megabytes and a copy per tab
// would be a copy per tab. Everything else asks it through a message.
//
// The module is the same crate the phone links: a word answered here and the same word
// answered on the phone go through one cascade, so the two cannot drift into disagreeing
// about what a word means.
import init, {
  buildIpaPack as packFrom,
  Core,
  display as shown,
  phrase as asPhrase,
  readWiktionary as readPage,
  stressAtSyllable,
  symbols as sounds,
} from './wasm/lexcore.js';
import type { Answer, IpaSymbol } from './answer';
import type { AnnotateOptions, Batch, TextRun } from './tokens';

/** Where the compiled core sits in the extension's own package. */
const BINARY = 'core/lexcore_bg.wasm';

let core: Core | null = null;
let starting: Promise<Core> | null = null;

/**
 * The core, started if it is not already.
 *
 * Started once and shared: instantiating the module is the expensive part, and a second
 * instance would hold a second copy of every open pack.
 */
export function coreReady(): Promise<Core> {
  if (core) return Promise.resolve(core);
  if (!starting) {
    starting = init({ module_or_path: chrome.runtime.getURL(BINARY as never) })
      .then(() => {
        core = new Core();
        return core;
      })
      .catch((e) => {
        // A failed start is not a permanent one: a later call tries again rather than
        // returning the same rejection for the life of the worker.
        starting = null;
        throw e;
      });
  }
  return starting;
}

/** Whether the core has been started, for a health check that must not start it. */
export function coreRunning(): boolean {
  return core !== null;
}

/**
 * Take a pack's bytes into the core.
 *
 * Returns the language the pack turned out to be for, which is read from the pack itself
 * rather than taken from whoever fetched it: a file named de.pack that holds Spanish would
 * otherwise answer Spanish words to a reader who asked for German.
 */
export async function openPack(bytes: Uint8Array): Promise<string> {
  const it = await coreReady();
  return it.openPack(bytes);
}

/**
 * One of the dictionaries this build carries, as a pack.
 *
 * The dictionaries ship as gzipped `{word: how it is said}` maps, which is a fraction of the
 * size of the packs they become, so every language travels with the product rather than being
 * fetched from anywhere. The one a reader actually reads becomes a pack the first time they
 * read it.
 */
export async function buildIpaPack(lang: string, gzipped: Uint8Array): Promise<Uint8Array | null> {
  await coreReady();
  const built = packFrom(lang, gzipped, Math.floor(Date.now() / 1000));
  return built && built.length > 0 ? built : null;
}

/** Give up a pack's memory. */
export async function closePack(lang: string): Promise<void> {
  const it = await coreReady();
  it.closePack(lang);
}

/** Which languages the core can answer for right now. */
export async function openLanguages(): Promise<string[]> {
  const it = await coreReady();
  return it.languages();
}

/**
 * Where the words around the one at [at] are an expression the reader means - "a través de"
 * where the line translated, [drawn], says "through" - as its start and end in [words]; null
 * where the word is meant alone. The core decides, for both platforms.
 */
export async function meantAround(
  words: string[],
  at: number,
  source: string,
  target: string,
  drawn: string
): Promise<[number, number] | null> {
  const it = await coreReady();
  const span = it.meantAround(words, at, source, target, drawn);
  return span.length === 2 ? [span[0], span[1]] : null;
}

/**
 * What the core says about one word.
 *
 * The answer arrives as JSON because an Answer is a tree and the boundary carries text. Its
 * shape is written once, in the core, and mirrored in [Answer].
 */
export async function lookUp(
  spelling: string,
  source: string,
  target: string,
  accent = '',
  /** The word before it on the page, which decides a spelling that is several words. */
  before = '',
  /** What the page drew over the word, where it had decided which word it is. */
  drawn = ''
): Promise<Answer> {
  const it = await coreReady();
  return JSON.parse(it.lookUp(spelling, source, target, accent, before, drawn)) as Answer;
}

/**
 * The words for something a reader typed in their own language, in the one they are
 * learning, out of the dictionaries alone and best first: what the panel answers with where no
 * translation model can.
 */
export async function wordFor(text: string, typedIn: string, wantedIn: string): Promise<string[]> {
  const it = await coreReady();
  return it.wordFor(text, typedIn, wantedIn);
}

/**
 * What a batch of runs gets drawn on it.
 *
 * The runs cross as parallel arrays because that is how the host holds them already, and
 * serialising a page's text only to parse it straight back would copy every word for nothing.
 */
export async function annotate(
  runs: TextRun[],
  source: string,
  target: string,
  options: AnnotateOptions
): Promise<Batch> {
  const it = await coreReady();
  return JSON.parse(
    it.annotate(
      new Uint32Array(runs.map((run) => run.id)),
      runs.map((run) => run.text),
      runs.map((run) => run.lang ?? ''),
      source,
      target,
      options.mode,
      options.density,
      options.narrow ?? false,
      options.accent ?? '',
      options.seen ?? [],
      Object.keys(options.counts ?? {}),
      new Uint32Array(Object.values(options.counts ?? {})),
      options.seed ?? 0,
      Object.keys(options.accents ?? {}),
      Object.values(options.accents ?? {})
    )
  ) as Batch;
}

/**
 * Several words a reader selected, answered as one.
 *
 * Built by the core so a phrase card and a word card are the same shape. What answers it is
 * always the engine, so what comes back is always a guess.
 */
export async function phrase(
  text: string,
  said: string,
  source: string,
  target: string
): Promise<Answer> {
  await coreReady();
  return JSON.parse(asPhrase(text, said, source, target)) as Answer;
}

/**
 * Fill in what an engine answered about the words the packs missed.
 *
 * The results go back to the core rather than being drawn beside its tokens, so one answer
 * still drives the page, the card and the audio.
 */
export async function complete(
  batch: number,
  results: { token: number; gloss?: string; ipa?: string; sentence?: string }[],
  engine: string,
  // Which languages the batch was drawn for, so a word read again in the light of its
  // translated sentence is read by the same cascade with the same packs open.
  said: { source: string; target: string; accent?: string } = { source: '', target: '' }
): Promise<Batch> {
  const it = await coreReady();
  return JSON.parse(
    it.complete(
      BigInt(batch),
      new Uint32Array(results.map((r) => r.token)),
      results.map((r) => r.gloss ?? ''),
      results.map((r) => r.ipa ?? ''),
      results.map((r) => r.sentence ?? ''),
      said.source,
      said.target,
      said.accent ?? '',
      engine
    )
  ) as Batch;
}

/**
 * The reader's frequency bar, as the densities its positions mean.
 *
 * The whole bar at once, because a settings view says what each position means while the
 * reader drags it, and asking across the boundary per step would be a message per pixel.
 */
export async function curve(): Promise<number[]> {
  const it = await coreReady();
  return Array.from(it.curve());
}

/** Where the homograph classifiers sit in the extension's own package. */
const CLASSIFIERS = 'homographs';

/** Which languages have one, so nothing is fetched for a language that has none. */
const TRAINED = ['de', 'en', 'es', 'fr', 'it', 'ja', 'nl', 'pt', 'ru', 'zh'];

const opened = new Set<string>();

/**
 * Give the core a language's homograph classifier, once.
 *
 * A trained decision list for the words a language writes the same and says differently.
 * Optional: without one a homograph is still decided by the word before it where that decides,
 * and asked about where it does not - so a language with no classifier loses nothing it had.
 */
export async function openHomographs(lang: string): Promise<number> {
  if (!TRAINED.includes(lang) || opened.has(lang)) return 0;
  opened.add(lang);
  const it = await coreReady();
  const res = await fetch(chrome.runtime.getURL(`${CLASSIFIERS}/${lang}.hg` as never));
  if (!res.ok) return 0;
  return it.openHomographs(lang, new Uint8Array(await res.arrayBuffer()));
}

/** Where the language model sits in the extension's own package. */
const MODEL = 'core/eld.bin';

let told: Promise<number> | null = null;

/**
 * Give the core the language model, once.
 *
 * Fetched from the extension rather than the network: what a reader is reading is not
 * something to ask anyone else about.
 */
export function modelReady(): Promise<number> {
  if (!told) {
    told = (async () => {
      const it = await coreReady();
      const res = await fetch(chrome.runtime.getURL(MODEL));
      if (!res.ok) throw new Error(`${res.status} reading the language model`);
      return it.openModel(new Uint8Array(await res.arrayBuffer()));
    })().catch((e) => {
      told = null;
      throw e;
    });
  }
  return told;
}

/** What language a piece of text is in. */
export async function detect(text: string): Promise<Guess> {
  const it = await coreReady();
  await modelReady();
  return JSON.parse(it.detect(text)) as Guess;
}

/** What a screenful of text is in, and whether it said enough to judge. */
export interface Screen {
  language: string | null;
  words: number;
  /** False when there was too little text to judge at all. */
  enough: boolean;
}

/**
 * What a page is in, by the core's own rule.
 *
 * How much text is enough and how sure the detector has to be are decided there, so a page
 * and a screen holding the same words are read the same way.
 */
export async function readScreen(text: string): Promise<Screen> {
  const it = await coreReady();
  await modelReady();
  return JSON.parse(it.readScreen(text)) as Screen;
}

/**
 * What each run of text is in, judged on its own.
 *
 * A page is not always in one language, and a run that says too little says so rather than
 * guessing: the caller then falls back to what the page as a whole turned out to be.
 */
export async function readRuns(texts: string[]): Promise<Screen[]> {
  const it = await coreReady();
  await modelReady();
  return JSON.parse(it.readRuns(texts)) as Screen[];
}

/** What the detector found, and whether it is worth acting on. */
export interface Guess {
  language: string | null;
  /** False for text that says too little: a tab, a button, a name. */
  reliable: boolean;
  scores: Record<string, number>;
}

/** What a Wiktionary page says about a word: a transcription a person wrote, and recordings
 *  of people saying it. */
export interface Said {
  lang: string;
  ipa: string[];
  /** Commons file names. */
  audio: string[];
  /** Where each recording's speaker is from, as the page labels it, or empty. */
  heard: string[];
}

/** Read a page the host fetched. */
export async function readWiktionary(wikitext: string, lang: string): Promise<Said | null> {
  await coreReady();
  return JSON.parse(readPage(wikitext, lang)) as Said | null;
}

/** A transcription, symbol by symbol, for a surface that has no answer to read them off. */
export async function symbolsOf(ipa: string, lang = ''): Promise<IpaSymbol[]> {
  await coreReady();
  return JSON.parse(sounds(ipa, lang)) as IpaSymbol[];
}

/** What a voice said of each word, with the stress marks where a transcription has them. */
export async function fromVoice(said: Record<string, string>): Promise<Record<string, string>> {
  await coreReady();
  return Object.fromEntries(
    Object.entries(said).map(([word, ipa]) => [word, stressAtSyllable(ipa)])
  );
}

/** A transcription as it is shown over a word. */
export async function displayOf(
  ipa: string,
  narrow: boolean
): Promise<string> {
  await coreReady();
  return shown(ipa, narrow);
}

/** Give up a batch the host has finished drawing. */
export async function dropBatch(batch: number): Promise<void> {
  const it = await coreReady();
  it.dropBatch(BigInt(batch));
}

/** One thing a typed word can mean in the other language, as the panel lists it. */
export interface Meant {
  word: string;
  pos: string;
  hint: string;
  ipa: string | null;
}

/** Everything a typed word can mean in [wantedIn], commonest first: the panel's answer to one
 *  word, the same list the phone's panel draws. */
export async function meanings(text: string, typedIn: string, wantedIn: string): Promise<Meant[]> {
  const it = await coreReady();
  return JSON.parse(it.meanings(text, typedIn, wantedIn)) as Meant[];
}

/** Whether what was typed into the panel is in the reader's own language rather than the one
 *  they are learning, which is the way it is answered. */
/** What a recogniser wrote down in [lang], each word the language's dictionary does not hold put
 *  right where it holds one a letter away. As it was where no dictionary of [lang] is open. */
export async function heard(text: string, lang: string): Promise<string> {
  const it = await coreReady();
  return it.heard(text, lang);
}

export async function typedInMine(text: string, mine: string, learning: string): Promise<boolean> {
  const it = await coreReady();
  // The detector decides what no dictionary does, and it has to be there to.
  await modelReady();
  return it.typedInMine(text, mine, learning);
}
