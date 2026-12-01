// A reading session: one document, one source language, one target.
//
// It scans the page into runs, asks the host what to draw, draws it, and opens a card when the
// reader stops at a word. Every decision about what a word means or whether it is annotated
// belongs to the core; what is here is a document, its events, and the settings the reader
// chose.
import { partsOf } from '@/ui/card/parts';
import { sendMessage } from '@/host/messages';
import { wordsOf, type Token } from '@/core/tokens';
import type { Answer } from '@/core/answer';
import {
  accentFor, allowed, current, DEFAULTS, learned, offered as offeredLanguages, reads, replacedInto, set, setAccent,
  translates, watch, type Kept, type Settings,
} from '@/settings';
import { LANGUAGES } from '@/data/languages';
import {
  handAt, hide, inside, moveTo, onTheWayIn, paintedIn as cardPaintedIn, passedOver, show,
  showing, type CardActions,
} from './card';
import { open as openAsk } from './ask';
import {
  asWritten,
  drewIt,
  keepOnly,
  originOf,
  paint,
  paintedIn,
  reveal,
  unpaint,
  unreveal,
  WORD,
  wordAt,
  type Layer,
} from './inline';
import inlineCss from '@/ui/inline.css?inline';
import inlineTokens from '@/ui/inline-tokens.css?inline';
import { emberAt, emberAway, emberPaintedIn, emberSpan } from './ember';
import { recordingIn } from '@/data/accents';
import { markHidden, markPaintedIn, markShown, type MarkWord } from './mark';
import { OURS_ANY, PARAGRAPH, readable, scan, type ScannedRun } from './scan';
import { commons, wiktionary } from '@/data/links';
import { named } from '@/data/languages';
import { interfaceFor, speakIn } from '@/data/interface';

/**
 * What takes the place of the words of a page: how each is said, or what it means.
 *
 * One of the two and never both, so the page still reads as running text. A mode stored as
 * both, from before the choice was one of two, is read as meaning.
 */
function inline(): Layer {
  return settings.layer === 'sound' ? 'sound' : 'meaning';
}

// Until the stored ones are read, which is one await away.
let settings: Settings = DEFAULTS;
/** Words the reader has opened a card for, which stay annotated afterwards. */
const asked: string[] = [];
let opening: ReturnType<typeof setTimeout> | null = null;
/** Whether a pass is under way. One at a time: each one starts from what the last one drew. */
let painting = false;
/** Whether the whole page is to be read again, because something it was drawn by changed. */
let wholeWanted = false;
/** What the page added since it was last read, to be read on its own. */
const arrived = new Set<Node>();
/**
 * How often each word has occurred in everything drawn so far, lowercased.
 *
 * Text a page adds later is read on its own and continues this count, so it gets the words
 * it would have got had it been there from the start, and nothing already on the page changes
 * because something was added under it.
 */
let counts: Record<string, number> = {};
/** How many words are drawn and how many were read, for the state the page carries. */
let drewWords = 0;
let readWords = 0;

/**
 * What watches the page for text arriving after it loaded.
 *
 * Held here so that painting can throw away the mutations it caused itself: annotating a page
 * changes the page, and a paint that came back as page text arriving would be read again,
 * and cause more of it, for as long as the page was open.
 */
let watcher: MutationObserver | null = null;

/**
 * What the session is doing, written where anything can read it.
 *
 * An extension's own console is not reachable from the page it is annotating, so without this
 * a page that came back blank looks the same whether nothing was scanned, the host never
 * answered, or the reader has it switched off. The three are different problems.
 */
function state(said: string): void {
  document.documentElement.dataset.phonetix = said;
}

/** What the reader said this page is, what the page says it is, or nothing yet. */
function declaredLanguage(): string {
  if (settings.source) return settings.source;
  const declared = document.documentElement.lang || document.body.lang;
  return declared.trim().split('-')[0].toLowerCase();
}

/** What the page turned out to be in, once the core has read some of it. */
let detected = '';

/**
 * Which language this page is in.
 *
 * A page that declares one is taken at its word, because a page's author knows. A page that
 * declares nothing is read: the alternative is assuming English, which is how a German page
 * ends up covered in English pronunciations.
 */
function pageLanguage(): string {
  return declaredLanguage() || detected || 'en';
}

/**
 * Ask the core what the page is in, from as much of it as says anything.
 *
 * The whole visible text rather than one line: a line on its own says too little, and the
 * detector says so rather than guessing, so a screen of labels would come back as nothing.
 */
async function readLanguage(runs: ScannedRun[]): Promise<void> {
  if (declaredLanguage() || detected) return;
  const sample = runs
    .map((run) => run.text.trim())
    .filter((text) => text.length > 0)
    .join(' ')
    .slice(0, 1000);
  // How much is enough is the core's rule, not a number chosen here: the phone reads a screen
  // by the same one.
  const read = await sendMessage('readScreen', { text: sample }).catch(() => null);
  if (read?.language) detected = read.language;
}

/** How much of a paragraph is read to tell its language, which is as much as a page gets. */
const PARAGRAPH_READ = 1000;

/**
 * A paragraph's text as the page wrote it, up to as much as is read: a word drawn over is read
 * as the word it replaced rather than with the transcription drawn on it.
 */
function paragraphText(block: Element): string {
  let text = '';
  const walker = document.createTreeWalker(block, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node && text.length < PARAGRAPH_READ; node = walker.nextNode()) {
    const drawn = node.parentElement?.closest(`.${WORD}`);
    if (drawn && !node.parentElement?.closest('.px-was')) continue;
    text += node.nodeValue ?? '';
  }
  return text.replace(/\s+/g, ' ').trim().slice(0, PARAGRAPH_READ);
}

/**
 * What each run is in, where it says enough to tell.
 *
 * A page is not always in one language: an English video title on a German page is English,
 * and transcribing it as German tells a reader a word is said in a way nobody says it. A run
 * that says too little on its own is read with the paragraph it is in: a page about Spanish
 * that sets the verb of its Spanish example in bold has that verb in a run of its own, and
 * read as the page it came out English. One whose paragraph says too little as well keeps
 * whatever the page turned out to be, since three words are not a language.
 */
async function readEachRun(runs: ScannedRun[]): Promise<void> {
  const texts: string[] = [];
  const readers: ScannedRun[][] = [];
  const paragraphs = new Map<Element, number>();
  for (const run of runs) {
    if (run.lang) continue;
    if (run.text.trim().length >= 24) {
      texts.push(run.text);
      readers.push([run]);
      continue;
    }
    const block = run.paragraph;
    if (!block) continue;
    let at = paragraphs.get(block);
    if (at === undefined) {
      const text = paragraphText(block);
      if (text.length < 24) continue;
      at = texts.length;
      paragraphs.set(block, at);
      texts.push(text);
      readers.push([]);
    }
    readers[at].push(run);
  }
  if (texts.length > 0) {
    const read = await sendMessage('readRuns', { texts }).catch(() => null);
    read?.forEach((said, at) => {
      if (!said.language) return;
      if (learned(settings).includes(said.language)) learnedHere = said.language;
      for (const run of readers[at]) {
        run.lang = said.language;
        readAs.set(run.node, said.language);
      }
    });
  }
  await headwords(runs);
}

/** Which of the languages the reader is learning a line of this page has turned out to be in,
 *  or nothing. */
let learnedHere = '';

/**
 * A few words standing on their own, in the language the reader is learning or in the page's.
 *
 * A page that teaches a language heads each of its entries with the word alone, and a video
 * shows its subtitles a short line at a time, and a few words say nothing a detector can
 * read: "venir" and "costar" over a Spanish example on an English page were read as English,
 * "costar" as a film's co-star, and the subtitle "El libro rojo." on an English page was
 * English, its "el" an elevated railway. Where some of the page is in the language the reader
 * learns, a run of a few words is in whichever of the two languages says its words more.
 */
async function headwords(runs: ScannedRun[]): Promise<void> {
  const other = learnedHere;
  const page = pageLanguage();
  if (!other || other === page) return;
  const short = runs.filter((run) => {
    const count = wordsOf(run.text).length;
    return count >= 1 && count <= SHORT_RUN && (!run.lang || run.lang === page || run.lang === other);
  });
  if (short.length === 0) return;
  const read = await sendMessage('inOther', {
    words: short.map((run) => run.text.trim()),
    mine: page,
    other,
  }).catch(() => null);
  read?.forEach((theirs, at) => {
    const lang = theirs ? other : page;
    if ((short[at].lang ?? page) === lang) return;
    short[at].lang = lang;
    readAs.set(short[at].node, lang);
  });
}

/** The most words a run is read word by word in, as the core reads one. */
const SHORT_RUN = 6;

/**
 * What the page's pass decided about every word of each text node, drawn or not.
 *
 * The pass reads each word in its line, with the trained classifier and the words around it,
 * and a card about a word that was not drawn is the same question: asked again of the word
 * alone it was a different answer, and "Die" opening a sentence was "that" on the card where
 * the line had read it as "the".
 */
const read = new WeakMap<Text, Token[]>();

/** What each of the page's text nodes turned out to be in, where it said enough to tell, so a
 *  word pointed at in an English line on a German page is asked about as English. */
const readAs = new WeakMap<Text, string>();

/** The stylesheet the annotations are drawn by, put in the page once. */
function styles(): void {
  if (document.getElementById('phonetix-inline-style')) return;
  const style = document.createElement('style');
  style.id = 'phonetix-inline-style';
  // The tokens first, scoped to the extension's own elements: a page with its own --space-4
  // must not have it redefined under it by the thing annotating it.
  style.textContent = `${inlineTokens}\n${inlineCss}`;
  document.head.appendChild(style);
}

/**
 * Read the whole page again and draw what changed.
 *
 * One pass over the whole document rather than one per paragraph: the sprinkle counts a word's
 * occurrences across everything a reader sees, and a page annotated a paragraph at a time
 * would count each one from zero and annotate the same word every time it appeared.
 *
 * What is drawn stays drawn while the pass is under way, and only the words whose reading
 * changed are drawn again: a reader changing a setting or a dictionary arriving sees those
 * words change and nothing else move.
 */
async function drawWhole(): Promise<void> {
  // A site the reader switched off is a site this does nothing on, which is not the same
  // as the extension being off everywhere.
  if (!allowed(settings, location.hostname)) {
    unpaint();
    state('off');
    return;
  }
  const runs = asWritten(() => scan());
  watcher?.takeRecords();
  if (runs.length === 0) {
    unpaint();
    state('nothing to read');
    return;
  }
  // What the page and each line of it is in, which the card needs whether or not anything is
  // drawn over it: it decides which words are translated at all.
  await readLanguage(runs);
  await readEachRun(runs);
  if (settings.layer === 'off') {
    unpaint();
    watcher?.takeRecords();
    state('nothing drawn');
    return;
  }
  styles();
  state(`asking about ${runs.length} runs`);
  counts = {};
  drewWords = 0;
  readWords = 0;
  await drawRuns(runs, () => keepOnly(new Set(runs.map((run) => run.node))));
}

/**
 * Read what the page added and draw it, leaving everything already drawn as it is.
 *
 * A page that adds a preview under the pointer, a comment, the next screen of a feed, gets
 * that read; a page redrawn whole for each of those was a page whose every line went back to
 * its own spelling and came back seconds later, over and over, for as long as it was open.
 */
async function drawAdded(roots: Node[]): Promise<void> {
  if (!allowed(settings, location.hostname)) return;
  const fresh = roots.filter(
    (root) =>
      root.isConnected &&
      !ours(root) &&
      !roots.some((other) => other !== root && other.contains(root))
  );
  let id = 0;
  const runs = fresh.flatMap((root) => {
    // Without the text between painted words, which a page that moved a painted paragraph
    // brings back as added: it is a line already read.
    const found = scan(root, id).filter((run) => !drewIt(run.node));
    id += found.length;
    return found;
  });
  if (runs.length === 0) return;
  await readEachRun(runs);
  if (settings.layer === 'off') return;
  styles();
  await drawRuns(runs);
}

/**
 * How much text one request carries.
 *
 * The host reads a request in one go, and a card asked for while it reads waits behind it: a
 * long article sent whole held every card for three seconds. In pieces of this size a card
 * waits for one piece at most, and the page is drawn top first as the pieces come back. On
 * Firefox the host shares one thread with every page of the extension, the toolbar popup
 * among them, which waited a second or more behind each piece of eight times this size.
 */
const PIECE = 1500;

/** Runs cut into pieces of about PIECE characters, in the order they are read. */
function pieces(runs: ScannedRun[]): ScannedRun[][] {
  const out: ScannedRun[][] = [];
  let piece: ScannedRun[] = [];
  let size = 0;
  for (const run of runs) {
    piece.push(run);
    size += run.text.length;
    if (size >= PIECE) {
      out.push(piece);
      piece = [];
      size = 0;
    }
  }
  if (piece.length > 0) out.push(piece);
  return out;
}

/**
 * Ask what to draw on these runs and draw it, a piece at a time.
 *
 * Each piece continues the count of the one before, so the page gets the words it would have
 * got asked about whole. `settle` runs in the same step as the last piece is drawn, for
 * whatever else that step has to put right.
 */
/**
 * This page as a number, so that it picks its own words to annotate: the address without the
 * part that only scrolls it. Never 0, which the core keeps for no page in particular.
 */
function pageSeed(): number {
  const page = location.href.split('#')[0];
  let hash = 2166136261;
  for (let at = 0; at < page.length; at++) {
    hash ^= page.charCodeAt(at);
    hash = Math.imul(hash, 16777619) >>> 0;
  }
  return hash || 1;
}

async function drawRuns(runs: ScannedRun[], settle?: () => void): Promise<void> {
  const source = pageLanguage();
  // What a word on this page is replaced by: the language the reader is learning on a page in
  // one they read, their own on any other.
  const into = replacedInto(settings, source);
  for (const piece of pieces(runs)) {
    const batch = await sendMessage('annotate', {
      runs: piece.map((run) => ({ id: run.id, text: run.text, lang: run.lang })),
      source,
      target: into || settings.target || source,
      options: {
        mode: inline(),
        density: settings.density,
        narrow: settings.narrow,
        accent: accentFor(settings, source),
        // And what they kept to learn, single words of it, which a page puts in first.
        seen: [...asked, ...(settings.kept ?? [])
          .filter((one) => !/\s/.test(one.text.trim()))
          .map((one) => one.text.toLowerCase())],
        counts,
        seed: pageSeed(),
        // A line in another language is read in the accent the reader reads that one in.
        accents: Object.fromEntries(
          [...new Set(piece.map((run) => run.lang).filter((lang): lang is string => Boolean(lang)))]
            .map((lang) => [lang, accentFor(settings, lang)])
        ),
      },
    });
    const byRun = new Map<number, Token[]>();
    for (const token of batch.tokens) {
      const key = token.spelling.toLowerCase();
      counts[key] = (counts[key] ?? 0) + 1;
      const held = byRun.get(token.run);
      if (held) held.push(token);
      else byRun.set(token.run, [token]);
    }
    for (const run of piece) {
      const tokens = byRun.get(run.id) ?? [];
      read.set(run.node, tokens);
      // Where words are replaced by what they mean, only a word whose language goes into the
      // language this page was read into: a word in a language the reader reads is replaced
      // only by the one they learn, and an English quotation on a German page read for
      // practice is left as it is rather than handed the page's translation.
      const shown = inline() === 'meaning'
        ? tokens.map((token) =>
          into && replacedInto(settings, token.lang || run.lang || source) === into
            ? token
            : { ...token, inline: false })
        : tokens;
      paint(run, shown, inline());
      drewWords += shown.filter((token) => token.inline).length;
    }
    readWords += batch.tokens.length;
    // Our own changes, dropped before the observer can take them for the page's.
    watcher?.takeRecords();
  }
  settle?.();
  watcher?.takeRecords();
  state(`drew ${drewWords} of ${readWords}`);
}

/** Run whatever passes are wanted, one after another, until none is. */
async function pump(): Promise<void> {
  if (painting) return;
  painting = true;
  try {
    while (wholeWanted || arrived.size > 0) {
      if (wholeWanted) {
        wholeWanted = false;
        arrived.clear();
        await drawWhole();
      } else {
        const roots = [...arrived];
        arrived.clear();
        await drawAdded(roots);
      }
    }
  } catch (e) {
    state(`failed: ${String(e)}`);
  } finally {
    painting = false;
  }
}

/** How wide a picture of a mouth is asked for, which is what the sheet gives it. */
const DIAGRAM_WIDTH = 192;

/** Play a sound somebody recorded, fetched by the host for the same reason as everything
 *  else that comes from the network. */
async function recorded(url: string, context: AudioContext): Promise<void> {
  const bytes = await sendMessage('fetch', { url }).catch(() => [] as number[]);
  await play(bytes, context);
}

/**
 * Say a word out loud.
 *
 * The bytes are made in the host, where the engine is, and played here, where there is a
 * page: a page's own media policy can refuse an element loading a sound and cannot refuse
 * Web Audio playing bytes it was handed.
 */
async function speak(word: string, lang: string, context: AudioContext): Promise<void> {
  await play(await sendMessage('speak', { word, lang, accent: accentFor(settings, lang) }), context);
}

/** The page's one context for sounds, started inside the press that asked for one. */
let audio: AudioContext | null = null;

/**
 * Start the sound context, inside the reader's press and before anything is awaited.
 *
 * Gecko resumes a context only while a gesture is live, and keeps one made or resumed after
 * the host has answered silent: the sound played on some presses and not on others, by whether
 * a context from an earlier press happened to be running still. The resume is fired here and
 * never awaited, since off a gesture it never settles.
 */
function warmAudio(): AudioContext {
  if (!audio || audio.state === 'closed') audio = new AudioContext();
  void audio.resume().catch(() => undefined);
  return audio;
}

/** Play bytes through Web Audio, which is what a page's media policy cannot refuse, in the
 *  context the press started, and resolve once they have been heard, which is how long the
 *  play button shows it playing. */
async function play(bytes: number[], context: AudioContext): Promise<void> {
  if (bytes.length === 0) return;
  const sound = await context.decodeAudioData(new Uint8Array(bytes).buffer);
  const source = context.createBufferSource();
  source.buffer = sound;
  source.connect(context.destination);
  // Its length and a moment more at most: a context the browser keeps suspended never ends.
  const ended = new Promise<void>((resolve) => {
    source.onended = () => resolve();
    setTimeout(resolve, sound.duration * 1000 + 1000);
  });
  // Started whether or not the resume has landed: a source started on a suspended context
  // plays once it runs.
  void context.resume().catch(() => undefined);
  source.start();
  await ended;
}

/**
 * What a card is pinned to: a word the page drew, or a stretch of the page's own text.
 *
 * The card follows it on a scroll, goes when it leaves the page, and stays while the pointer is
 * on it, whichever of the two it is.
 */
interface Anchor {
  box(): DOMRect;
  alive(): boolean;
  holds(x: number, y: number): boolean;
  /** Whether the word can be seen where it is: not scrolled out of a box of the page's that
   *  clips it, which leaves it on the screen by its coordinates and hidden all the same. */
  seen(): boolean;
  /** Where the word is in the page, so the sentence it is in can be read. */
  node(): Node | null;
  /** Where in [node] the word starts, for a word in the page's own text. */
  offset(): number;
  /** The same place taken [back] words further back and [ahead] further on, where the words
   *  are the page's own text in one piece: the phrase the word is part of. */
  widen?(back: number, ahead: number): Anchor | null;
}

/**
 * The sentence a word is in, as the page wrote it, and which of its words the word is: what
 * the card hands the translator, whose translation of the whole sentence says which of a
 * spelling's words and senses this is, and the words around it that may be one phrase with
 * it. Words the page has replaced are read as what they replaced. The word itself is found by
 * where it is, not by its spelling: a sentence says "lejos" four times.
 */
function sentenceOf(anchor: Anchor): { line: string; at: number } {
  const node = anchor.node();
  const block = (node instanceof Element ? node : node?.parentElement)?.closest(PARAGRAPH);
  if (!node || !block) return { line: '', at: 0 };
  const path: number[] = [];
  for (let at: Node = node; at !== block; at = at.parentNode as Node) {
    if (!at.parentNode) return { line: '', at: 0 };
    path.unshift([...at.parentNode.childNodes].indexOf(at as ChildNode));
  }
  const copy = block.cloneNode(true) as Element;
  const twin = path.reduce<Node>((at, index) => at.childNodes[index], copy);
  if (twin instanceof Text) twin.insertData(anchor.offset(), HERE);
  else twin.parentNode?.insertBefore(document.createTextNode(HERE), twin);
  for (const word of copy.querySelectorAll(`.${WORD}`)) {
    const marked = word.textContent?.includes(HERE) ? HERE : '';
    word.replaceWith(marked + (word.querySelector('.px-was')?.textContent ?? ''));
  }
  const text = (copy.textContent ?? '').replace(/\s+/g, ' ').trim();
  const sentence = text.split(/(?<=[.!?…])\s+/).find((part) => part.includes(HERE)) ?? '';
  const at = wordsOf(sentence.slice(0, sentence.indexOf(HERE))).length;
  return { line: sentence.replace(HERE, '').slice(0, 400), at };
}

/** Where the word is, marked in a copy of its sentence: a character no page writes. */
const HERE = '\u{E000}';

/** Whether a word has a place on the page at all: one the page hid has its text and no size,
 *  at the window's corner. */
function sized(box: DOMRect): boolean {
  return box.width > 0 || box.height > 0;
}

/** Whether what is at the middle of a box is the word, or something of ours over it. */
function showsAt(box: DOMRect, holder: Element | null): boolean {
  if (!holder || box.width === 0 || box.height === 0) return false;
  const at = document.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2);
  // Off the window's edge the point has nothing; the window's own edges are decided apart.
  if (!at) return true;
  return holder.contains(at) || at.contains(holder) || ours(at);
}

/**
 * A word the page drew, followed across a redraw.
 *
 * A redraw - an accent chosen, a dictionary arrived - puts a new box where the word was, and a
 * card tied to the old one was tied to nothing: it could not be asked again, and it stayed over
 * the page saying what the word used to be. The box now in the old one's place, drawn over the
 * same spelling, is the same word.
 */
function onElement(element: HTMLElement): Anchor {
  const spelling = element.querySelector('.px-was')?.textContent ?? '';
  let held = element;
  let last = element.getBoundingClientRect();
  const now = (): HTMLElement => {
    if (held.isConnected) {
      last = held.getBoundingClientRect();
      return held;
    }
    const at = document.elementFromPoint(last.left + last.width / 2, last.top + last.height / 2);
    const box = at?.closest<HTMLElement>(`.${WORD}`);
    if (box && (box.querySelector('.px-was')?.textContent ?? '') === spelling) {
      held = box;
      last = box.getBoundingClientRect();
    }
    return held;
  };
  return {
    box: () => now().getBoundingClientRect(),
    alive: () => now().isConnected,
    holds: (x, y) => near([...now().getClientRects()], x, y),
    seen: () => showsAt(now().getBoundingClientRect(), now()),
    node: () => now(),
    offset: () => 0,
  };
}

function onRange(range: Range): Anchor {
  return {
    box: () => range.getBoundingClientRect(),
    alive: () => range.startContainer.isConnected,
    holds: (x, y) => near([...range.getClientRects()], x, y),
    seen: () => showsAt(range.getBoundingClientRect(), range.startContainer.parentElement),
    node: () => range.startContainer,
    offset: () => range.startOffset,
    widen: (back, ahead) => {
      const node = range.startContainer;
      if (!(node instanceof Text) || range.endContainer !== node) return null;
      const words = [...node.data.matchAll(/[\p{L}\p{N}'’-]+/gu)].map((it) => ({
        start: it.index,
        end: it.index + it[0].length,
      }));
      const at = words.findIndex((it) => it.start === range.startOffset);
      if (at < back || at + ahead >= words.length) return null;
      const wide = document.createRange();
      wide.setStart(node, words[at - back].start);
      wide.setEnd(node, words[at + ahead].end);
      return onRange(wide);
    },
  };
}

/** Whether a point is on the text a range covers, line by line. */
function within(range: Range, x: number, y: number): boolean {
  return [...range.getClientRects()].some(
    (box) => x >= box.left && x <= box.right && y >= box.top && y <= box.bottom
  );
}

/** One word to open a card for: how the page spells it, how it is read, what it is in, and
 *  the word before it. */
interface Asked {
  /** As the word is read, which is what is looked up. */
  spelling: string;
  /** As the page writes it, which is what the card shows. */
  written: string;
  lang: string;
  before: string;
  /** Set where the language was chosen from the dictionaries, which is not asked again. */
  settled?: boolean;
  /** Set where that language is on none of the reader's lists: it is read from the
   *  dictionaries already here, and offered to them. */
  unlisted?: boolean;
}

/**
 * The question the page's own pass asked about a word, asked again for its card.
 *
 * The same spelling, read the same way, after the same word: the card then reads the word the
 * page read. Handing the core the word the page drew instead, as though it were the line
 * translated, sent "the" looking for itself among the readings of "die" and found it in "the
 * one, him".
 */
function askedOf(token: Token, before: string): Asked {
  return {
    spelling: token.reading || token.spelling,
    written: token.spelling,
    lang: token.lang,
    before,
  };
}

/**
 * Whether a segment is a word a card can say, by the rule the core finds words by
 * (core/src/segment.rs): a letter in it, and neither it nor the run of text between spaces it
 * is part of a name written for a computer. A version, a user name, a file, an address or a
 * name out of code ("v31.55", "justinking3062", "MXXX.sqlite", "me@example.org", "useState")
 * said letter by letter is not how anyone says it, and the run is what decides, since this
 * segmenter splits "MXXX.sqlite" at the dot where the core's does not.
 */
function isWord(part: Intl.SegmentData, text: string): boolean {
  if (!part.isWordLike || !/\p{L}/u.test(part.segment) || forAMachine(part.segment)) return false;
  return !forAMachine(chunk(text, part.index, part.index + part.segment.length));
}

/** The run of text between spaces from start to end is part of, without the punctuation
 *  around it. */
function chunk(text: string, start: number, end: number): string {
  let from = start;
  while (from > 0 && !/\s/u.test(text[from - 1])) from--;
  let to = end;
  while (to < text.length && !/\s/u.test(text[to])) to++;
  return text.slice(from, to).replace(/^["'()[\]{}<>«»“”‘’„,;!?¿¡*]+|["'()[\]{}<>«»“”‘’„,;!?¿¡*]+$/gu, '');
}

/** Whether a run of text is a name written for a computer, as the core decides it. */
function forAMachine(text: string): boolean {
  if (/[\p{N}_@]/u.test(text)) return true;
  const slashes = (text.match(/[/\\]/gu) ?? []).length;
  const inside = text.replace(/[.:]+$/u, '');
  if (slashes > 1 || (slashes === 1 && inside.includes('.'))) return true;
  if (/[.:]/u.test(inside) && !inside.split(/[.:]/u).every((piece) => [...piece].length === 1)) {
    return true;
  }
  return /^\p{Ll}.*\p{Lu}/u.test(text);
}

/**
 * The word of the page's own text under a point, where there is one.
 *
 * Every word a reader can point at is a word they can ask about, not only the ones the page
 * drew a transcription over: the sprinkle chooses one word in so many, and a card that opened
 * on those alone answered one word in twelve.
 */
function wordUnder(x: number, y: number): { range: Range; asked: Asked } | null {
  const caret = caretAt(x, y);
  if (!caret || !(caret.node instanceof Text)) return null;
  const node = caret.node;
  const parent = node.parentElement;
  // The text between painted words is the page's own and is asked about like any other; a
  // painted word answers through its own box.
  if (!parent || parent.closest(`.${WORD}, ${OURS_ANY}`) || !readable(parent)) return null;
  const text = node.nodeValue ?? '';
  const lang = languageOf(node);
  const origin = originOf(node);
  const decided = read.get(origin.node) ?? [];
  let before = '';
  for (const part of new Intl.Segmenter(lang, { granularity: 'word' }).segment(text)) {
    if (part.index > caret.offset) break;
    const end = part.index + part.segment.length;
    if (isWord(part, text) && caret.offset <= end) {
      const range = document.createRange();
      range.setStart(node, part.index);
      range.setEnd(node, end);
      // The caret is the nearest place to the point, which is a word even where the pointer is
      // in the margin beside a line: only a word actually under the pointer is asked about.
      if (within(range, x, y)) {
        // The page's own reading of this word where its pass reached it.
        const at = origin.at + part.index;
        const token = decided.find((it) => it.start <= at && at < it.end);
        return {
          range,
          asked: token
            ? { ...askedOf(token, before), lang: token.lang || lang }
            : { spelling: part.segment, written: part.segment, lang, before },
        };
      }
    }
    if (isWord(part, text)) before = part.segment;
  }
  return null;
}

/** How far above the pointer's tip a word is looked for first, in pixels: a reader puts the
 *  tip of the arrow just under the word they mean, so the arrow does not cover it. */
const LIFT = 4;
/** How far around that point a word still counts as pointed at, in pixels: the gaps between
 *  words and between lines are where a pointer aimed at a word lands as often as on it. */
const REACH = 6;
/** The points looked at, nearest first, around the one just above the tip. */
const PROBES: [number, number][] = [
  [0, 0], [0, -REACH], [0, REACH], [-REACH, 0], [REACH, 0],
  [-REACH, -REACH], [REACH, -REACH], [-REACH, REACH], [REACH, REACH],
];

/** Whether the pointer at ([x], [y]) is on one of these boxes, as [wordNear] reaches. */
function near(boxes: DOMRect[], x: number, y: number): boolean {
  const py = y - LIFT;
  return boxes.some((box) => x >= box.left - REACH && x <= box.right + REACH &&
    py >= box.top - REACH && py <= box.bottom + REACH);
}

/** A word near the pointer: one Phonetix drew, or one of the page's own. */
type Near =
  | { drawn: NonNullable<ReturnType<typeof wordAt>>; rect: DOMRect }
  | { page: { range: Range; asked: Asked }; rect: DOMRect };

/**
 * The word the reader is pointing at from ([x], [y]): the nearest to a point just above the
 * tip, within a few pixels of it, so the ember and the card answer the word the reader is
 * aiming at rather than only one the tip is exactly on. Nothing over anything of ours.
 */
function wordNear(x: number, y: number): Near | null {
  // Right on text that is no word - a transcription, a version, an address - the reader is
  // reading that: looked for around it, the heading over a transcription opened its card.
  if (onOtherText(x, y)) return null;
  for (const [dx, dy] of PROBES) {
    const px = x + dx;
    const py = y - LIFT + dy;
    const at = document.elementFromPoint(px, py);
    if (!at || inside(at)) return null;
    const drawn = wordAt(at);
    if (drawn) return { drawn, rect: drawn.element.getBoundingClientRect() };
    const page = wordUnder(px, py);
    if (page) return { page, rect: page.range.getBoundingClientRect() };
  }
  return null;
}

/** Whether a point is on a letter of the page's own text that is part of no word. */
function onOtherText(x: number, y: number): boolean {
  const caret = caretAt(x, y);
  if (!caret || !(caret.node instanceof Text)) return false;
  const text = caret.node.nodeValue ?? '';
  // The letter the point is on, which is the one before the caret or the one after it.
  for (const at of [caret.offset - 1, caret.offset]) {
    if (at < 0 || at >= text.length || /\s/u.test(text[at])) continue;
    const range = document.createRange();
    range.setStart(caret.node, at);
    range.setEnd(caret.node, at + 1);
    if (!within(range, x, y)) continue;
    const lang = languageOf(caret.node);
    for (const part of new Intl.Segmenter(lang, { granularity: 'word' }).segment(text)) {
      if (at >= part.index && at < part.index + part.segment.length) {
        return /\p{L}/u.test(part.segment) && !isWord(part, text);
      }
    }
  }
  return false;
}

/** Where in the text a point falls, by whichever of the two names the engine gives it. */
function caretAt(x: number, y: number): { node: Node; offset: number } | null {
  const engine = document as Document & {
    caretPositionFromPoint?: (x: number, y: number) => { offsetNode: Node; offset: number } | null;
  };
  if (engine.caretPositionFromPoint) {
    const at = engine.caretPositionFromPoint(x, y);
    return at ? { node: at.offsetNode, offset: at.offset } : null;
  }
  const range = document.caretRangeFromPoint?.(x, y);
  return range ? { node: range.startContainer, offset: range.startOffset } : null;
}

/** The language a stretch of text is in: what its own element declares, what it was read as,
 *  or the page's. */
function languageOf(node: Text): string {
  const said = readAs.get(originOf(node).node);
  if (said) return said;
  const declared = node.parentElement?.closest('[lang]');
  if (declared && declared !== document.documentElement && declared !== document.body) {
    const lang = declared.getAttribute('lang')?.trim().split('-')[0].toLowerCase();
    if (lang) return lang;
  }
  return pageLanguage();
}

/** What the card last opened does, for the actions the side button offers round the finger:
 *  say the word, and where its page is. */
let offered: { say: (context: AudioContext) => Promise<void>; page: () => string; keep: () => CardActions['keep'] } | null = null;

/** How far each dictionary on its way has got, as the host last said. */
let coming: Record<string, number> = {};
/** What the card on screen does when that changes. */
let following: (() => void) | null = null;

/** The language every pack's definitions are written in: the dictionaries are the English
 *  Wiktionary's. */
const DEFINED_IN = 'en';

/** What is known about a word with what it means left off: how it is said, and which form of
 *  which word it is. */
function said(answer: Answer): Answer {
  return {
    ...answer,
    state: answer.state === 'Homograph' ? 'Entry' : answer.state,
    lead: null,
    says: [],
    glosses: [],
    marks: [],
    example: null,
    readings: [],
    provenance: answer.provenance?.kind === 'guess' ? null : answer.provenance,
  };
}

/** The cards opened last, newest last. */
const TRAIL_KEPT = 40;

/**
 * Keep what a card was asked and what it was told in the extension's own storage, which is a
 * file in the browser's profile: how a word came to be read in a language is then read off the
 * reader's own browser, on the page it happened on, rather than guessed at from a copy.
 */
function trace(entry: Record<string, unknown>): void {
  void (async () => {
    const { trail = [] } = (await browser.storage.local.get('trail')) as { trail?: unknown[] };
    const kept = [...trail, { at: new Date().toISOString(), host: location.hostname, ...entry }];
    await browser.storage.local.set({ trail: kept.slice(-TRAIL_KEPT) });
  })().catch(() => undefined);
}

/** What an answer says when the language asked has no entry for the word. */
const MISSED = new Set(['Guess', 'IpaOnly', 'None', 'UnknownLang']);
/** What it says when it has one. ViaEn is a word the pack holds whose gloss into the reader's
 *  language is missing: "cuya" in Spanish for a German reader is still a Spanish word. */
const FOUND = new Set(['Entry', 'Form', 'Homograph', 'Mono', 'Phrase', 'ViaEn']);

/** The first of the reader's languages, other than [source], whose dictionary has [spelling]:
 *  the ones they learn first, then the ones they read, then their own. */
async function languageWithEntry(spelling: string, source: string, line: string, at: number): Promise<string> {
  const theirs = [...learned(settings), ...(settings.known ?? []), settings.target];
  const told: Record<string, string> = {};
  try {
    for (const lang of theirs.filter((l, i) => l && l !== source && theirs.indexOf(l) === i)) {
      const found = await sendMessage('lookUp', {
        word: spelling, source: lang, target: settings.target, accent: accentFor(settings, lang),
        before: '', drawn: '', line, at, describe: false, quick: true, held: true,
      });
      told[lang] = found.state;
      if (FOUND.has(found.state)) return lang;
    }
    return '';
  } finally {
    trace({ word: spelling, asked: told });
  }
}

/** The stretch of a line a word is in, between the marks that end or open a clause: the
 *  quoted question "¿Cómo salió todo?" rather than the English sentence around it. */
function clauseOf(line: string, spelling: string): string {
  const at = line.indexOf(spelling);
  if (at < 0) return spelling;
  const stop = /[.!?¿¡;:"“”«»()[\]]/u;
  let from = at;
  while (from > 0 && !stop.test(line[from - 1])) from--;
  let to = at + spelling.length;
  while (to < line.length && !stop.test(line[to])) to++;
  return line.slice(from, to).trim();
}

/** The language a word no dictionary of the reader's has is most likely in, judged on its
 *  clause, where that is a language Phonetix knows and on none of their lists; or ''. */
async function unlistedLanguage(line: string, spelling: string, source: string): Promise<string> {
  const guess = await sendMessage('detect', { text: clauseOf(line || spelling, spelling) })
    .catch(() => null);
  const lang = guess?.language ?? '';
  if (!lang || lang === source || !(lang in LANGUAGES)) return '';
  return reads(settings, lang) || learned(settings).includes(lang) ? '' : lang;
}

/** Where a page is counted as met: the site and the path, without what follows them. */
function pageMet(): string {
  return location.host + location.pathname;
}

/** Count this page as one the language was met on. */
async function met(lang: string): Promise<void> {
  const pages = settings.met?.[lang] ?? [];
  const here = pageMet();
  if (pages.includes(here)) return;
  const next = { ...(settings.met ?? {}), [lang]: [...pages, here].slice(-40) };
  settings = { ...settings, met: next };
  await set('met', next);
}

/** The offer of a language, where it has been met on enough pages and not passed over. */
function offerOf(lang: string): CardActions['offer'] {
  const it = offeredLanguages(settings).find((one) => one.lang === lang);
  if (!it) return null;
  const done = () => {
    hide();
    anchored = null;
  };
  return {
    lang,
    pages: it.pages,
    onLearn: () => {
      void set('alsoLearn', [...new Set([...(settings.alsoLearn ?? []), lang])]).then(done);
    },
    onRead: () => {
      void set('known', [...new Set([...(settings.known ?? []), lang])]).then(done);
    },
    onPass: () => {
      void set('passed', [...new Set([...(settings.passed ?? []), lang])]).then(done);
    },
  };
}

/** Whether a word or expression is kept, by its text and language. */
function keptAt(text: string, lang: string): number {
  return (settings.kept ?? []).findIndex(
    (one) => one.lang === lang && one.text.toLowerCase() === text.toLowerCase()
  );
}

/** The card's star: keeping what it is about, or letting it go. */
function keeping(answer: Answer, lang: string, line: string, then: () => void): CardActions['keep'] {
  if (!answer.spelling || answer.state === 'NoPack' || answer.state === 'Loading') return null;
  const at = keptAt(answer.spelling, lang);
  return {
    kept: at >= 0,
    onKeep: () => {
      const now = settings.kept ?? [];
      const next: Kept[] = at >= 0
        ? now.filter((_, i) => i !== at)
        : [{
            text: answer.spelling,
            lang,
            says: answer.paradigm?.said ?? answer.says[0] ?? answer.glosses[0] ?? '',
            ipa: answer.ipa[0] ?? '',
            line,
            where: location.host,
            at: Date.now(),
          }, ...now].slice(0, 500);
      settings = { ...settings, kept: next };
      void set('kept', next);
      then();
    },
  };
}

/** Open the card for a word the reader stopped at, or tapped, which is asking for it outright. */
async function open(anchor: Anchor, word: Asked, tapped = false, held = false): Promise<void> {
  const source = word.lang || pageLanguage();
  // Into the reader's own language, unless this is one they read as it is. Then into the one
  // they are learning, where they learn one, which is practice: what the word is in it, and
  // for an English word its definition under that. Learning none, the card says how the word
  // is said and nothing else, since what it means is the one thing they did not ask for. A
  // dictionary's English definition of a German word is a translation all the same; of an
  // English word it is a definition in the word's own language, which the card keeps.
  const practising = !translates(settings, source) && replacedInto(settings, source) !== '';
  const translating = translates(settings, source) || practising;
  const target = practising ? settings.learn : translating ? settings.target : source;
  const defining = !translating && source === DEFINED_IN;
  const place = sentenceOf(anchor);
  const asking = {
    word: word.spelling,
    source,
    target,
    accent: accentFor(settings, source),
    // What the inline layer already knew: a spelling that is several words is decided by the
    // one before it, and the card must not ask a question the page has answered.
    before: word.before,
    drawn: '',
    // And the sentence it is in, which says which word and which sense it is: translated by
    // the host where the card translates ("bank" by a river is "orilla"), and as written
    // where it does not, where the word's senses are looked for in it.
    line: place.line,
    at: place.at,
    // Whether the reader wants every word described, not only one their language has no
    // word for: the host asks the translator only for what the card will say.
    describe: settings.showMeaning && settings.describeAll,
    held: word.unlisted ?? false,
  };
  // Up with what is at hand: the sentence and the definitions the translator has not put into
  // the reader's language yet are asked for after, rather than holding the card a second or
  // more on every line the reader comes to.
  const looked = await sendMessage('lookUp', { ...asking, quick: translating });
  trace({
    word: word.spelling, written: word.written, run: word.lang, page: pageLanguage(),
    declared: declaredLanguage(), source, target, state: looked.state, settled: word.settled ?? false,
    line: place.line.slice(0, 160),
  });
  // A word the page's language has no entry for is often one of the reader's other languages
  // quoted in it ("¿Cómo salió todo?" on an English page): read in the page's language it
  // comes out as a made-up reading. The first of their languages that has it is the word's.
  if (!word.settled && MISSED.has(looked.state)) {
    const elsewhere = await languageWithEntry(word.spelling, source, asking.line, asking.at);
    trace({ word: word.spelling, elsewhere, alive: anchored === anchor });
    if (elsewhere && anchored === anchor) {
      return open(anchor, { ...word, lang: elsewhere, settled: true }, tapped, held);
    }
    // None of them has it: the language its sentence most likely is, where that is on none of
    // the reader's lists, which they are met in and offered.
    const unlisted = elsewhere ? '' : await unlistedLanguage(asking.line, word.spelling, source);
    if (!elsewhere) trace({ word: word.spelling, unlisted, alive: anchored === anchor });
    if (unlisted && anchored === anchor) {
      await met(unlisted);
      return open(anchor, { ...word, lang: unlisted, settled: true, unlisted: true }, tapped, held);
    }
  }
  // A phrase the word is part of is answered whole, and lit whole.
  if (looked.span && anchored === anchor) {
    const wider = anchor.widen?.(place.at - looked.span[0], looked.span[1] - place.at - 1);
    if (wider) {
      anchored = wider;
      anchor = wider;
    }
  }
  // Shown as the page writes it, whichever way it was read.
  const asShown = (found: Answer) => {
    const written = { ...found, spelling: found.span ? found.spelling : word.written };
    return translating || defining ? written : said(written);
  };
  const answer = asShown(looked);
  // The reader may have moved on while the host was answering; the card belongs to the word
  // they are on now, not the one they were on.
  const current = () => anchor.alive() && anchored === anchor && sized(anchor.box());
  if (!current()) return;
  const key = word.spelling.toLowerCase();
  if (!asked.includes(key)) asked.push(key);
  let recording = '';
  const actions: CardActions = {
    recorded: false,
    arriving: coming[source] ?? null,
    accent: accentFor(settings, source),
    eased: settings.animations,
    narrow: settings.narrow,
    defined: practising && source === DEFINED_IN,
    parts: partsOf(settings),
    entered: tapped,
    offer: word.unlisted ? offerOf(source) : null,
    onPlay: () => {
      const context = warmAudio();
      return recording
        ? recorded(commons(recording), context)
        // The accent's own voice where the reader chose one, since a synthesised word is
        // said by whichever voice is asked for.
        : speak(word.spelling, source, context);
    },
    // The lemma's entry and the word's other forms, asked the way the word itself was, with
    // nothing before them: they are not words of the page's sentence.
    lookUp: async (other) => {
      const found = await sendMessage('lookUp', {
        word: other, source, target, accent: accentFor(settings, source), before: '', drawn: '',
      }).catch(() => null);
      return found && (translating ? found : said(found));
    },
    // A recording of one sound is a file somebody made, not a voice: it is fetched by the
    // host, because the page's own policy would refuse the load.
    onPlayUrl: (url) => void recorded(url, warmAudio()),
    // Chosen on the card, for every word of the language from now on: the page redraws itself
    // when the setting changes, and the card is asked again in the accent chosen. Not on a card
    // a finger holds, which nothing can press: there the accent is named, never offered.
    onAccent: held || (tapped && touched) ? undefined : (accent) => {
      // Redrawn here rather than left to the watch, which compares what is stored with what
      // this page last saw and so would find nothing changed.
      const accents = setAccent(settings, source, accent);
      // The card first, at whatever it is anchored to now: a redraw puts a new element where
      // the word was, the pointer resting on it opens the same card on that, and a card asked
      // again on the old one would be asked about a word no longer in the page.
      void set('accents', accents).then(async () => {
        settings = { ...settings, accents };
        const at = anchored ?? anchor;
        if (at.alive()) {
          anchored = at;
          await open(at, word, true);
        }
        redraw();
      });
    },
    diagram: (file) => sendMessage('diagram', { file, width: DIAGRAM_WIDTH }),
  };
  // What the side button's actions do with this word: the card's own play and its page.
  offered = {
    say: (context) => recording
      ? recorded(commons(recording), context)
      : speak(word.spelling, source, context),
    page: () => wiktionary(shown.lemma ?? shown.spelling, named(shown.source)),
    keep: () => keeping(shown, source, place.line, () => undefined),
  };
  // Up with what the dictionary said, at once. What the network and the engine add arrives
  // after and fills the same card: a card that waited on Wiktionary waited a second or more
  // on every word.
  let shown = answer;
  // The star, drawn again filled or empty as soon as it is pressed. Not on a card read while a
  // finger holds the side button: that card is gone when the finger lifts, and nothing on it
  // can be pressed.
  const starred = (): void => {
    if (held) return;
    actions.keep = keeping(shown, source, place.line, () => {
      starred();
      if (current()) show(shown, anchor.box(), actions);
    });
  };
  starred();
  if (!sized(anchor.box())) return;
  show(shown, anchor.box(), actions);
  keepWithWord();
  // Told again as the dictionary for its language comes in, and asked again once it is here.
  following = () => {
    if (!current()) return;
    const share = coming[source] ?? null;
    if (share === null && actions.arriving !== null) {
      void open(anchor, word, tapped);
      return;
    }
    actions.arriving = share;
    show(shown, anchor.box(), actions);
  };
  const enriched = sendMessage('enrich', { word: word.spelling, lang: source })
    .then(async (found) => {
      if (!found || !current()) return;
      // A speaker of the accent the reader chose: one of another says it the other way.
      recording = recordingIn(source, accentFor(settings, source), found.audio, found.heard ?? []);
      actions.recorded = Boolean(recording);
      // A transcription a person wrote, where the pack had none.
      if (shown.ipa.length === 0 && found.ipa.length > 0) {
        const symbols = await sendMessage('symbols', { ipa: found.ipa[0], lang: source })
          .catch(() => shown.symbols);
        shown = { ...shown, ipa: [found.ipa[0]], symbols };
      }
      if (current()) show(shown, anchor.box(), actions);
    })
    .catch(() => undefined);
  // What the translated sentence decides, which word and which sense, and the definitions put
  // into the reader's language, where they change the card. A transcription a person wrote
  // stays where the dictionary still has none.
  if (translating) {
    void sendMessage('lookUp', asking)
      .then((found) => {
        const full = asShown(found);
        if (!current() || JSON.stringify(full) === JSON.stringify(answer)) return;
        shown = full.ipa.length > 0 ? full : { ...full, ipa: shown.ipa, symbols: shown.symbols };
        show(shown, anchor.box(), actions);
      })
      .catch(() => undefined);
  }
  // A word no dictionary means anything by, in another language than the reader's: what the
  // engine makes of it follows, marked as its guess.
  if (answer.says.length > 0 || answer.glosses.length > 0 || !translating || word.unlisted) return;
  const guess = await sendMessage('guess', { word: word.spelling, source, target })
    .catch(() => '');
  await enriched;
  if (!guess || !current()) return;
  shown = {
    ...shown, state: 'Guess', lead: null, says: [guess],
    provenance: { kind: 'guess', engine: 'bergamot' },
  };
  show(shown, anchor.box(), actions);
}

/**
 * Several words a reader selected, answered as one.
 *
 * A distinct gesture, and deliberately so: resting on a word asks about that word, and
 * dragging across a clause asks about the clause. No dictionary holds a phrase, so what
 * answers it is the engine and the card says so.
 *
 * Only a real selection of more than one word, inside text the page is showing rather than
 * inside our own card: a stray click leaves an empty selection, and every click would
 * otherwise close the card a reader had just opened.
 */
async function selected(): Promise<void> {
  // Switched off, here or everywhere, is off for every gesture, this one too.
  if (!allowed(settings, location.hostname)) return;
  const selection = document.getSelection();
  if (!selection || selection.isCollapsed || selection.rangeCount === 0) return;
  const text = asWrittenIn(selection.getRangeAt(0));
  if (text.split(/\s+/).length < 2) return;
  const at = selection.anchorNode;
  if (at && inside(at instanceof Element ? at : (at.parentElement))) return;
  const range = selection.getRangeAt(0);
  await askPhrase(text, at, whereLetGo(range), true, range);
}

/**
 * Where on a selection the card points: across where the reader let go, which is where the hand
 * is, and as tall as the whole selection, so the card stands clear of every line of it. Pointed
 * at the middle of the selection, a line-wide one had its card in the middle of the page, away
 * from the hand; pointed at the one line let go on, the card covered the lines above it.
 */
function whereLetGo(range: Range): DOMRect {
  const lines = [...range.getClientRects()].filter((box) => box.width > 0 && box.height > 0);
  if (lines.length === 0 || pointer.x < 0) return range.getBoundingClientRect();
  const middle = (box: DOMRect) => Math.abs(box.top + box.height / 2 - pointer.y);
  const line = lines.reduce((best, box) => (middle(box) < middle(best) ? box : best));
  const x = Math.min(Math.max(pointer.x, line.left), line.right);
  const top = Math.min(...lines.map((box) => box.top));
  const bottom = Math.max(...lines.map((box) => box.bottom));
  return new DOMRect(x - 1, top, 2, bottom - top);
}

/**
 * The text of a stretch of the page as the page wrote it: a word drawn over is the word it
 * replaced, where the selection's own text is what was drawn, a transcription read back as if
 * it were the words.
 */
function asWrittenIn(range: Range): string {
  let text = '';
  const root = range.commonAncestorContainer;
  const walker = document.createTreeWalker(
    root instanceof Element ? root : (root.parentElement ?? document.body),
    NodeFilter.SHOW_TEXT
  );
  let drawn: Element | null = null;
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    if (!range.intersectsNode(node)) continue;
    const value = node.nodeValue ?? '';
    const from = node === range.startContainer ? range.startOffset : 0;
    const to = node === range.endContainer ? range.endOffset : value.length;
    // Only touched at its end or its start: Firefox begins a selection at the end of the word
    // before the one the hand started on.
    if (from >= to) continue;
    const word = node.parentElement?.closest(`.${WORD}`) ?? null;
    if (word) {
      // A drawn word is its own once, however many pieces of text it is drawn as.
      if (word !== drawn) text += word.querySelector('.px-was')?.textContent ?? '';
      drawn = word;
      continue;
    }
    drawn = null;
    text += value.slice(from, to);
  }
  return text.replace(/\s+/g, ' ').trim();
}

/** Several words of the page, answered as one card at [box]: by the engine, marked as its. */
async function askPhrase(
  text: string,
  at: Node | null,
  box: DOMRect,
  entered = true,
  range: Range | null = null
): Promise<void> {
  if (text.length > PHRASE_LIMIT) return;
  // Where the words are, measured now: a pass that draws the page while the answer is asked for
  // puts the page's text back and takes it out again, which collapses a range over it, and the
  // light then lit nothing and the card went with a range that pointed nowhere. The element
  // that holds them is never replaced, so it is what the card and the light follow.
  const lines = range ? linesOf(range) : [];
  // Where the selection starts rather than what holds all of it, which for two paragraphs is
  // the box that scrolls them and never moves itself; and the page's element, not a word drawn.
  const start = range?.startContainer ?? null;
  const startElement = start instanceof Element ? start : (start?.parentElement ?? null);
  const holder = startElement?.closest(`.${WORD}`)?.parentElement ?? startElement;
  const held = holder?.getBoundingClientRect() ?? null;
  // What the text itself is in, where it says enough to tell: a page tagged German around an
  // English answer is English where the reader selected it, and asking the engine to translate
  // it as German handed the same English back as a guess.
  const guess = await sendMessage('detect', { text }).catch(() => null);
  const source = guess?.reliable && guess.language
    ? guess.language
    : at instanceof Text ? languageOf(at) : pageLanguage();
  // In a language the reader reads, how it is said: the card a word of it opens says that too.
  const translating = translates(settings, source);
  const target = translating ? settings.target : source;
  const answer = await sendMessage('phrase', {
    text,
    source,
    target,
    accent: accentFor(settings, source),
  }).catch(() => null);
  if (!answer) return;
  // The text handed back unchanged is the engine saying it has nothing.
  const translated = answer.says[0]?.trim().toLowerCase() ?? '';
  if (translating && (!translated || translated === text.toLowerCase())) answer.says = [];
  if (answer.says.length === 0 && answer.ipa.length === 0) return;
  // Asked for by selecting, so there is no word to come in from and nothing to pass through;
  // swept with the side button, it is read while the finger is down and touched by nothing.
  // Lit the way a word the pointer is on is lit, line by line.
  anchored = null;
  show(answer, box, {
    recorded: false,
    entered,
    accent: accentFor(settings, source),
    narrow: settings.narrow,
    parts: partsOf(settings),
    onPlay: () => speak(text, source, warmAudio()),
    gone: () => {
      emberSpan([]);
      unselected(false);
      phraseUp = false;
    },
  });
  phraseUp = range !== null;
  emberSpan(lines);
  if (phraseUp) unselected(true);
  if (holder && held) keepWithPhrase(holder, held, lines, box);
}

/**
 * Keep a phrase's card and its light with the words, as a word's card is kept with its word:
 * a page that scrolls a box of its own moves them with no event this page hears, and the card
 * stayed where the words had been while the light lit the lines that came there instead. Off
 * the screen, or gone from the page, the words have no card.
 */
function keepWithPhrase(holder: Element, from: DOMRect, lines: DOMRect[], box: DOMRect): void {
  let was = from;
  const shifted = (r: DOMRect, now: DOMRect) =>
    new DOMRect(r.left + now.left - from.left, r.top + now.top - from.top, r.width, r.height);
  const step = () => {
    if (!phraseUp || !showing()) return;
    const now = holder.getBoundingClientRect();
    if (now.top !== was.top || now.left !== was.left) {
      const words = shifted(box, now);
      if (!holder.isConnected || words.bottom < 0 || words.top > window.innerHeight) {
        hide();
        return;
      }
      moveTo(words);
      emberSpan(lines.map((line) => shifted(line, now)));
      was = now;
    }
    requestAnimationFrame(step);
  };
  requestAnimationFrame(step);
}

/**
 * The lines a stretch of the page runs over, one box each: a range reports a box for every
 * piece of text and element in it, and lit piece by piece the light overlapped itself.
 */
function linesOf(range: Range): DOMRect[] {
  const lines: DOMRect[] = [];
  const boxes = [...range.getClientRects()]
    .filter((box) => box.width > 0 && box.height > 0)
    .sort((a, b) => a.top - b.top || a.left - b.left);
  for (const box of boxes) {
    const line = lines.find(
      (it) => Math.min(it.bottom, box.bottom) - Math.max(it.top, box.top) > Math.min(it.height, box.height) / 2
    );
    if (!line) {
      lines.push(DOMRect.fromRect(box));
      continue;
    }
    const left = Math.min(line.left, box.left);
    const top = Math.min(line.top, box.top);
    line.width = Math.max(line.right, box.right) - left;
    line.height = Math.max(line.bottom, box.bottom) - top;
    line.x = left;
    line.y = top;
  }
  return lines;
}

/**
 * The page's own colour for a selection put away while a card is up for it, or brought back:
 * the light round what was asked about is the light round a word, and the selection's colour
 * drawn over it hid it. The text stays selected, to be copied.
 */
function unselected(on: boolean): void {
  const id = 'phonetix-selected-style';
  document.getElementById(id)?.remove();
  if (!on) return;
  const style = document.createElement('style');
  style.id = id;
  style.textContent = '::selection { background-color: transparent !important; color: inherit !important; }';
  document.head.appendChild(style);
}

/** Whether the card up is for a phrase the reader selected, which the pointer moving over the
 *  words of it does not take down or swap for one of theirs: it goes the way a selection does,
 *  with a press elsewhere or Escape. */
let phraseUp = false;

/** How much text a phrase card will answer: a paragraph, which is what a reader selects to have
 *  one read out or translated. Past this a reader is selecting a page. */
const PHRASE_LIMIT = 800;

/** The word the card on screen is about, so it can be put back where that word is now. */
let anchored: Anchor | null = null;
/** The wait for the pointer to come to rest over the page's own text. */
let resting: ReturnType<typeof setTimeout> | null = null;
/**
 * Whether the reader has taken hold of the card.
 *
 * A card is a thing to read and select out of, and while a reader presses inside one - dragging
 * a selection across it - it is not something the pointer leaving a word may take away.
 */
let grabbed = false;
/** Whether the last press was a finger. On a touch screen a tap fires a hover, and treating
 *  that as a rest opened a card on every tap, including taps meant to follow a link. */
let touched = false;

/**
 * Where the pointer is, as the reader last moved it.
 *
 * A scroll moves the words while the cursor stands still, and the browser reports that as the
 * cursor leaving the word - before it reports the scroll, so no amount of noticing a scroll
 * afterwards is in time. What settles it is asking where the pointer is when the card is about
 * to be taken down: still on the word is still on the word, however the word got there.
 */
let pointer = { x: -1, y: -1 };

/** What is under the pointer now: a word of ours, the card, or the page. */
function under(): Element | null {
  if (pointer.x < 0) return null;
  return document.elementFromPoint(pointer.x, pointer.y);
}

/**
 * Take the card down the moment the pointer is neither on its word nor on the card.
 *
 * A card that lingers after the pointer has moved on covers the line the reader went on to.
 * What is left open is the strip between the word and the card's arrow, which the pointer
 * crosses on its way in; and where the pointer is now decides, rather than how it got there,
 * since a page that scrolls under a still cursor reports the word leaving it.
 */
function letGo(): void {
  if (grabbed || phraseUp) return;
  const at = under();
  if (at && inside(at)) return;
  if (anchored?.holds(pointer.x, pointer.y) || onTheWayIn(pointer)) return;
  hide();
  anchored = null;
}

/** What holds another document, whose words and pointer this page knows nothing of. */
const EMBEDDED = new Set(['IFRAME', 'FRAME', 'EMBED', 'OBJECT']);

/** The frame the ember is next put where the pointer is, while one is asked for. */
let emberFrame = 0;

/**
 * Put the ember where the pointer is: under the word it is on, the page's own or one drawn
 * over it, or at the pointer's tip where it is on no word. Away where no card would open -
 * Phonetix off here, cards off, a finger rather than a pointer, a button held down for a
 * selection - and over anything of ours.
 */
function followWithEmber(): void {
  emberFrame = 0;
  if (pointer.x < 0 || touched || !allowed(settings, location.hostname) || !settings.cards) {
    emberAway();
    return;
  }
  const at = document.elementFromPoint(pointer.x, pointer.y);
  if (!at || inside(at) || EMBEDDED.has(at.tagName)) {
    emberAway();
    return;
  }
  // Over a phrase asked about, the light is the phrase's, not the word's the pointer is on.
  emberAt(pointer.x, pointer.y, phraseUp ? null : (wordNear(pointer.x, pointer.y)?.rect ?? null));
}

/** Whether this screen is touched: one with no pointer that hovers, or one a finger has just
 *  pressed, which is how an iPad with a trackpad says the reader put the trackpad down. */
let fingers = matchMedia('(hover: none)').matches;

/** A word the side button's circle is over, with what the page has there. */
interface Touched extends MarkWord {
  found: Near;
}

/** Numbers for the nodes the side button has been over, so a word has a name to compare. */
const nodeNames = new WeakMap<Node, number>();
let nodesNamed = 0;

function nameOf(node: Node): number {
  let name = nodeNames.get(node);
  if (name === undefined) {
    name = ++nodesNamed;
    nodeNames.set(node, name);
  }
  return name;
}

/** The stretch of the page a word is, whichever kind of word it is. */
function rangeOf(found: Near): Range {
  if ('page' in found) return found.page.range;
  const range = document.createRange();
  range.selectNode(found.drawn.element);
  return range;
}

/** The key of the word the card is open for, when the side button opened it. */
let touchedKey = '';

/**
 * The run of the page a sweep went over, from its first word to its last in the page's order,
 * with the words between that carry nothing of ours, and as the page wrote it rather than as
 * Phonetix drew it.
 */
function sweptText(words: Touched[]): { text: string; at: Node | null; box: DOMRect } | null {
  const ranges = words.map((w) => rangeOf(w.found));
  let first = ranges[0];
  let last = ranges[0];
  for (const range of ranges) {
    if (range.compareBoundaryPoints(Range.START_TO_START, first) < 0) first = range;
    if (range.compareBoundaryPoints(Range.END_TO_END, last) > 0) last = range;
  }
  const run = document.createRange();
  run.setStart(first.startContainer, first.startOffset);
  run.setEnd(last.endContainer, last.endOffset);
  const copy = run.cloneContents();
  // What a drawn word shows is ours; what it covers is the page's.
  for (const drawn of copy.querySelectorAll('.px-rep')) drawn.remove();
  const text = (copy.textContent ?? '').replace(/\s+/g, ' ').trim();
  if (text.split(' ').length < 2) return null;
  return { text, at: first.startContainer, box: run.getBoundingClientRect() };
}

/**
 * Show the side button where a finger asks, and Phonetix answers here, with cards; put it away
 * anywhere else. On a touch screen it is the way to ask about any word.
 */
function markWhereTouched(): void {
  if (!fingers || !allowed(settings, location.hostname) || !settings.cards) {
    markHidden();
    return;
  }
  markShown({
    wordAt: (x, y, current) => {
      const found = wordNear(x, y + LIFT);
      if (!found) {
        // Kept until the circle is plainly elsewhere: a word is left by moving off it, not by
        // a hand trembling at its edge.
        return current && near([current.rect], x, y + LIFT) ? current : null;
      }
      const key = 'drawn' in found
        ? `e${nameOf(found.drawn.element)}`
        : `t${nameOf(found.page.range.startContainer)}:${found.page.range.startOffset}`;
      return { rect: found.rect, key, found } satisfies Touched;
    },
    onWord: (word) => {
      if (!word) {
        touchedKey = '';
        hide();
        anchored = null;
        return;
      }
      const { found, key } = word as Touched;
      if (key === touchedKey && showing()) return;
      touchedKey = key;
      // Read while the finger is down and touched by nothing, like the phone's.
      if ('drawn' in found) {
        anchored = onElement(found.drawn.element);
        void open(anchored, askedOf(found.drawn.token, found.drawn.before), false, true);
      } else {
        anchored = onRange(found.page.range);
        void open(anchored, found.page.asked, false, true);
      }
    },
    onHand: (at) => handAt(at),
    onRun: (words) => {
      const run = sweptText(words as Touched[]);
      if (!run) return;
      touchedKey = '';
      anchored = null;
      void askPhrase(run.text, run.at, run.box, false);
    },
    tapped: () => askedForAWord(false),
    held: () => void sendMessage('openSettings', {}).catch(() => undefined),
    putAway: () => void set('on', false),
    kept: () => offered?.keep()?.kept ?? false,
    chose: (action) => {
      const actions = offered;
      if (!actions) return;
      if (action === 'keep') {
        actions.keep()?.onKeep();
      } else if (action === 'play') {
        // Started here, inside the finger lifting, which is the gesture a touch browser lets
        // a sound start in.
        void actions.say(warmAudio());
      } else {
        window.open(actions.page(), '_blank', 'noopener');
      }
    },
  }, { side: settings.side, pin: settings.pin, restY: settings.restY, holdMs: settings.holdMs });
}

function gestures(): void {
  document.addEventListener(
    'pointerdown',
    (event) => {
      touched = event.pointerType === 'touch';
      if (touched && !fingers) {
        fingers = true;
        markWhereTouched();
      }
      // Pressing inside the card is taking hold of it: selecting a translation out of a card
      // that closes when the pointer wanders is a card that cannot be copied from.
      grabbed = inside(event.target);
    },
    { capture: true }
  );

  // A drag across several words asks about all of them at once.
  document.addEventListener('mouseup', () => {
    // Let go of: a card is held only while a press inside it lasts, for a selection being
    // dragged out of it. Held past that, a card whose play button was pressed stayed over the
    // page wherever the pointer went.
    grabbed = false;
    // After the browser has settled the selection, which it has not when mouseup fires.
    setTimeout(() => void selected(), 0);
  });

  // A real mouse moving is a mouse again, after a finger: a pointer event says which it is,
  // where the mouse events a browser makes up after a touch do not.
  document.addEventListener(
    'pointermove',
    (event) => {
      if (event.pointerType === 'mouse') touched = false;
    },
    { capture: true, passive: true }
  );

  // A rest rather than a hover: the cursor crosses a dozen words on its way anywhere, and a
  // card for each of them is a page nobody can read. How long a rest is is the reader's.
  // Where the reader has the pointer, which is what decides whether a card is still wanted.
  document.addEventListener(
    'mousemove',
    (event) => {
      // The move a browser makes up where a finger let go - Firefox does, at the end of a drag
      // of the mark - is no pointer: taken for one, it landed on the card the drag had just
      // opened, from no arrow, and took it down again.
      if (touched) return;
      const was = pointer;
      pointer = { x: event.clientX, y: event.clientY };
      if (resting) clearTimeout(resting);
      resting = null;
      // A page that scrolls under a still cursor is reported as a move to where the cursor
      // already was. That is the page moving rather than the reader, and the card goes with its
      // word rather than closing, even where the scroll has brought the card under the cursor.
      const moved = was.x !== pointer.x || was.y !== pointer.y;
      // On the card without having come in by its arrow: the reader is moving on to what the
      // card covers, which the card lets the pointer through to and must not hide.
      if (moved && passedOver(was, pointer) && !anchored?.holds(pointer.x, pointer.y)) {
        grabbed = false;
        hide();
        anchored = null;
      }
      // A word the page drew is answered by its own mouseover, and the card by itself; a
      // button held down is a selection being made rather than a word being pointed at.
      if (touched || event.buttons !== 0 || inside(event.target) || wordAt(event.target)) return;
      if (moved && showing() && anchored && !anchored.holds(pointer.x, pointer.y)) letGo();
      if (!allowed(settings, location.hostname) || !settings.cards) return;
      resting = setTimeout(() => {
        resting = null;
        if (phraseUp) return;
        if (anchored?.holds(pointer.x, pointer.y)) return;
        // Any word, in any language: a word in one the reader reads has a card that says it.
        const found = wordNear(pointer.x, pointer.y);
        if (!found) return;
        if ('drawn' in found) {
          anchored = onElement(found.drawn.element);
          void open(anchored, askedOf(found.drawn.token, found.drawn.before));
        } else {
          anchored = onRange(found.page.range);
          void open(anchored, found.page.asked);
        }
      }, Math.max(0, settings.delay));
    },
    { passive: true }
  );

  // The ember goes with the pointer, once a frame however often the pointer moves, and with
  // the page where it scrolls under a still pointer.
  const followSoon = () => {
    if (!emberFrame) emberFrame = requestAnimationFrame(followWithEmber);
  };
  document.addEventListener('mousemove', followSoon, { passive: true });
  window.addEventListener('scroll', followSoon, { capture: true, passive: true });
  window.addEventListener('scroll', () => (scrolledAt = performance.now()), {
    capture: true,
    passive: true,
  });
  // Off the window, or into a frame of the page, whose moves this page never hears, the
  // pointer is nowhere on the page: where it last was is forgotten, or a scroll afterwards put
  // the fire back there and it burnt on where nothing was.
  document.addEventListener('mouseout', (event) => {
    const to = event.relatedTarget;
    if (to && !(to instanceof Element && EMBEDDED.has(to.tagName))) return;
    pointer = { x: -1, y: -1 };
    emberAway();
  });

  document.addEventListener('mouseover', (event) => {
    if (inside(event.target)) return;
    const found = wordAt(event.target);
    if (!found) return;
    if (touched) return;
    // From one part of the same word to another - the answer drawn in its place to the word
    // laid over it - is no way in: it set the card's wait going again on every move, and the
    // card never came.
    if (wordAt(event.relatedTarget)?.element === found.element) return;
    // What the page wrote, over what was drawn in its place, while the pointer is on it: the
    // card does not print the word, since it is on the page, and a word Phonetix replaced is
    // shown there. Laid over the drawn box rather than put back into the line, which would
    // set the line jumping under a reader moving across it.
    reveal(found.element);
    if (!settings.cards) return;
    if (opening) clearTimeout(opening);
    opening = setTimeout(() => {
      if (phraseUp) return;
      anchored = onElement(found.element);
      void open(anchored, askedOf(found.token, found.before));
    }, Math.max(0, settings.delay));
  });
  const leftWord = (event: MouseEvent) => {
    if (inside(event.target)) return;
    const left = wordAt(event.target);
    if (!left) return;
    // Within the word, from the answer to the word shown over it: the word is not left. Taken
    // for leaving, it took the word away again, the answer came back under the pointer, the
    // word was shown again, and the card's wait started over each time.
    if (wordAt(event.relatedTarget)?.element === left.element) return;
    if (opening) clearTimeout(opening);
    unreveal();
    // Not where the word left a still cursor, which is a scroll: the browser reports the way
    // out before the move that causes it, so a reader leaving is reported from somewhere other
    // than where the pointer last was. Where it is now is where the reader left it for.
    if (showing() && (event.clientX !== pointer.x || event.clientY !== pointer.y)) {
      pointer = { x: event.clientX, y: event.clientY };
      letGo();
    }
  };
  document.addEventListener('mouseout', leftWord);

  // The page is not told the pointer left it for something of ours. What we draw is laid over
  // the page from outside it, so to the page a pointer going into the card is a pointer leaving
  // whatever it was on: YouTube's player took it for the reader leaving the video, put its
  // controls away, and the subtitles dropped from under the card the reader was going into.
  // Only a way out of the page's own: a move between two parts of the card is the card's.
  for (const kind of ['mouseout', 'mouseleave', 'pointerout', 'pointerleave'] as const) {
    window.addEventListener(
      kind,
      (event) => {
        const to = event.relatedTarget;
        const over = (node: EventTarget | null) => node instanceof Element && node.closest(OURS_ANY);
        if (!over(to) || over(event.target)) return;
        if (kind === 'mouseout') leftWord(event);
        event.stopImmediatePropagation();
      },
      { capture: true }
    );
  }

  // A touch opens it outright: there is no resting on a phone, and the annotation is small
  // enough that a tap on it is deliberate.
  document.addEventListener('click', (event) => {
    if (inside(event.target)) return;
    const found = wordAt(event.target);
    if (found) {
      event.preventDefault();
      grabbed = false;
      if (touched) reveal(found.element);
      anchored = onElement(found.element);
      void open(anchored, askedOf(found.token, found.before), touched);
      return;
    }
    grabbed = false;
    unreveal();
    if (showing()) {
      hide();
      anchored = null;
    }
  });

  document.addEventListener('keydown', (event) => {
    if (event.key === 'Escape' && showing()) {
      grabbed = false;
      hide();
      anchored = null;
      unreveal();
    }
  });
}

/** The frame the card is next checked against its word in, while one is open. */
let tracking = 0;

/**
 * Keep the open card with its word, for as long as it is open.
 *
 * A card anchored to a word that has moved is a card pointing at nothing, so it goes with the
 * word rather than closing: a reader who scrolls a line to read it has not asked for the answer
 * to disappear. The word moves with no event this page hears whenever the page scrolls a box of
 * its own rather than the window, or adds lines above it - a chat that keeps writing - and a card
 * that moved only on the window's scroll stayed where the word had been, its arrow pointing at
 * whatever came there next. So the word is looked at once a frame, which is one measurement, and
 * the card closes once the word is gone, off the screen, or scrolled out of its box.
 */
/** When the page last scrolled, which moves a word the reader asked to move. */
let scrolledAt = -Infinity;

function keepWithWord(): void {
  if (tracking) return;
  let was: DOMRect | null = null;
  const step = () => {
    tracking = 0;
    if (!showing()) return;
    const word = anchored;
    if (!word) return;
    if (!word.alive() && !inside(under())) {
      hide();
      anchored = null;
      return;
    }
    const box = word.box();
    // Hidden by the page, the word is gone though its text is still there: a flashcard turned
    // over leaves the last card's words in the page with no size, at the window's corner, and
    // the card went to the corner after them.
    if (!sized(box)) {
      hide();
      anchored = null;
      return;
    }
    const moved =
      !was || box.top !== was.top || box.left !== was.left || box.width !== was.width;
    // Not while the pointer is in the card, unless the reader is scrolling: a card that went
    // with its word, or closed with it, when the page moved it on its own - YouTube's subtitles
    // drop when its controls go away - left the reader's pointer on the page halfway through
    // reading it. Where the pointer goes next decides, as it does for any card.
    if (moved && was && performance.now() - scrolledAt > 300 && inside(under())) {
      tracking = requestAnimationFrame(step);
      return;
    }
    if (moved) {
      if (box.bottom < 0 || box.top > window.innerHeight || (was && !word.seen())) {
        hide();
        anchored = null;
        return;
      }
      if (was) moveTo(box);
      was = box;
    }
    tracking = requestAnimationFrame(step);
  };
  tracking = requestAnimationFrame(step);
}

/** Whether a node is something this extension drew rather than something the page brought. */
function ours(node: Node): boolean {
  if (drewIt(node)) return true;
  const element = node instanceof Element ? node : node.parentElement;
  return element !== null && element.closest(OURS_ANY) !== null;
}

/**
 * Watch the page for text that arrives after it loaded.
 *
 * Redrawn rather than patched, because the sprinkle is decided across everything on screen:
 * annotating only what arrived would count its words from zero and annotate every one of them.
 */
function follow(): void {
  let soon: ReturnType<typeof setTimeout> | null = null;
  /** When the changes waiting to be drawn began arriving. */
  let since = 0;
  watcher = new MutationObserver((changes) => {
    // Text the page brought, not text we drew. An annotation is an element of ours holding
    // the word it annotates, so a change inside one is our own work coming back to us.
    for (const change of changes) {
      if (ours(change.target)) continue;
      for (const node of change.addedNodes) {
        if (ours(node)) continue;
        if (node.nodeType === Node.TEXT_NODE || node instanceof HTMLElement) arrived.add(node);
      }
    }
    if (arrived.size === 0) return;
    // Drawn once the page has been still for a moment, and at least every second while it is
    // not: a page that writes more often than the moment - a chat streaming an answer - is
    // never still, and waiting for it drew none of its lines until the answer ended.
    const now = performance.now();
    if (!soon) since = now;
    else if (now - since >= 1000) return;
    else clearTimeout(soon);
    soon = setTimeout(() => {
      soon = null;
      void pump();
    }, 300);
  });
  watcher.observe(document.body, { childList: true, subtree: true });
}

/**
 * What the page turned out to be in, for a settings view asking.
 *
 * The page is the one that read itself, and a view that guessed again could offer accents
 * for a language nothing on screen is in.
 */
function answerAsked(): void {
  chrome.runtime.onMessage.addListener((message: unknown, _sender, respond) => {
    const asked = message as { phonetix?: string; data?: { listen?: boolean } };
    if (asked?.phonetix === 'askForAWord') {
      askedForAWord(asked.data?.listen ?? false);
      respond({ ok: true });
      return true;
    }
    if (asked?.phonetix !== 'pageLanguage') return false;
    respond({ ok: pageLanguage() });
    return true;
  });
}

/** The panel the keyboard shortcut opens, which is the other direction: everything else on
 *  this page is about a word somebody else wrote. */
function askedForAWord(listen: boolean): void {
  void openAsk(pageLanguage(), listen);
}

/**
 * Alt+Shift+T opens the translator, and takes it down again. Heard by the page rather than
 * bound as the browser's own shortcut: Chromium will not hand an extension Alt+Shift+T, which
 * it keeps for its toolbar, and Firefox on Linux binds it and then gives the key to its Tools
 * menu; a page is handed the key in both. Taken in the capture phase, ahead of the page and of
 * the panel's own field, and by the key's place rather than its letter, which Alt turns into
 * another character on some layouts.
 */
function translatorKey(): void {
  window.addEventListener('keydown', (event) => {
    if (!event.altKey || !event.shiftKey || event.ctrlKey || event.metaKey) return;
    if (event.code !== 'KeyT' || event.repeat) return;
    event.preventDefault();
    event.stopPropagation();
    askedForAWord(false);
  }, true);
}

/** Say what the card and the panel say in the reader's own language, from the host, which can
 *  read the extension's files where a page's script cannot. */
async function speakFor(mine: string): Promise<void> {
  const lang = interfaceFor(mine);
  const words = lang === 'en' ? null : await sendMessage('interface', { lang }).catch(() => null);
  speakIn(lang, words);
}

/** Whether this content script has left the page to a newer one. */
let given = false;

/** What a content script tells the one already in the page when it takes over from it. */
const TAKING_OVER = 'phonetix-taking-over';

/**
 * Leave the page to a content script put in after the extension was reloaded: this one is cut
 * off from the extension, and what it drew and what it listens for would stand beside the new
 * one's. Off, it takes its drawing away and its listeners answer nothing.
 */
function giveWay(): void {
  given = true;
  settings = { ...settings, on: false };
  watcher?.disconnect();
  unpaint();
  hide();
  emberAway();
  markHidden();
  for (const element of document.querySelectorAll(OURS_ANY)) element.remove();
}

/** Start reading this document. */
export async function session(): Promise<void> {
  // The page's own events reach every content script in it, whichever build it came from.
  document.dispatchEvent(new CustomEvent(TAKING_OVER));
  document.addEventListener(TAKING_OVER, giveWay, { once: true });
  settings = await current();
  // Two put in at once, one by the page loading and one by the worker after a reload: the
  // second took over while the first was reading its settings.
  if (given) {
    giveWay();
    return;
  }
  void speakFor(settings.target);
  paintedIn(settings.theme, settings.dark);
  cardPaintedIn(settings.theme, settings.dark);
  emberPaintedIn(settings.theme, settings.animations);
  markPaintedIn(settings.theme, settings.animations);
  answerAsked();
  translatorKey();
  gestures();
  markWhereTouched();
  follow();
  watch((fresh) => {
    const was = settings;
    settings = fresh;
    if (was.target !== fresh.target) void speakFor(fresh.target);
    emberPaintedIn(fresh.theme, fresh.animations);
    markPaintedIn(fresh.theme, fresh.animations);
    if (!allowed(fresh, location.hostname) || !fresh.cards) emberAway();
    markWhereTouched();
    // Only what changes the page redraws it: a reader dragging the frequency bar changes it
    // on every step, and a redraw per step is a page rebuilt fifty times.
    if (
      was.on !== fresh.on ||
      was.layer !== fresh.layer ||
      was.density !== fresh.density ||
      was.target !== fresh.target ||
      was.learn !== fresh.learn ||
      (was.alsoLearn ?? []).join() !== (fresh.alsoLearn ?? []).join() ||
      was.known.join() !== fresh.known.join() ||
      was.source !== fresh.source ||
      was.narrow !== fresh.narrow ||
      JSON.stringify(was.accents) !== JSON.stringify(fresh.accents) ||
      was.theme !== fresh.theme ||
      was.dark !== fresh.dark ||
      was.off.join() !== fresh.off.join()
    ) {
      paintedIn(fresh.theme, fresh.dark);
      cardPaintedIn(fresh.theme, fresh.dark);
      redraw();
    }
  });
  // And when a dictionary arrives or is given up, which is not a setting and used to leave
  // the page exactly as it was: a reader fetched the dictionary for the page they were
  // looking at and nothing on it changed.
  // And when lines of it have come back translated, which decides which word or which sense
  // some of its words are: what was drawn before was the dictionary's first.
  browser.storage.onChanged.addListener((changes, area) => {
    if (area !== 'local') return;
    if ('arriving' in changes) {
      coming = (changes.arriving.newValue as Record<string, number> | undefined) ?? {};
      if (showing()) following?.();
    }
    if (!('heldPacks' in changes || 'linesTranslated' in changes)) return;
    redraw();
  });
  coming = ((await browser.storage.local.get('arriving')).arriving as Record<string, number>) ?? {};
  wholeWanted = true;
  await pump();
}

/** Draw the whole page again, once whatever pass is under way has finished. */
function redraw(): void {
  wholeWanted = true;
  void pump();
}
