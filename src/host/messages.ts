// What a page can ask the host, and nothing else.
//
// The host owns the core and the packs; a content script owns a document. Everything that
// crosses between them is here, so the boundary is one file rather than a habit.
//
// It is written on the browser's own runtime messaging directly. The boundary is four messages and a reply, and a
// library in the middle of it was one more place for a message to disappear between a page and
// a service worker with nothing to show for it.
import type { Spoken } from '@/data/interface';
import type { Answer, IpaSymbol } from '@/core/answer';
import type { Guess, Meant, Said, Screen } from '@/core';
import type { AnnotateOptions, Batch, TextRun } from '@/core/tokens';
import type { Offered } from './packs';
import type { Failure } from './uncaught';

export interface HostProtocol {
  /** Open a language's pack, fetching it from the configured host the first time. Returns
   *  the language the pack turned out to be for, or null when there is no pack to be had. */
  openPack: { data: { lang: string }; reply: string | null };
  /** Which languages the core can answer for right now. */
  languages: { data: Record<string, never>; reply: string[] };
  /** What the core says about one word, read from source into target. */
  lookUp: {
    data: {
      word: string;
      source: string;
      target: string;
      accent?: string;
      /** The word before it on the page, which decides a spelling that is several words. */
      before?: string;
      /** What the page drew over it, where it had decided which word it is: the card opens on
       *  that reading rather than asking what the page already answered. */
      drawn?: string;
      /** The sentence it is in, as the page wrote it, for the host to translate. */
      line?: string;
      /** Whether the card says what every word is in the reader's language, not only a word
       *  theirs has no word for or says the same way. */
      describe?: boolean;
      /** Answered from what is at hand, without waiting on the translator. */
      quick?: boolean;
      /** Answered from the dictionaries already here, fetching none: a word of a language on
       *  none of the reader's lists is not worth a dictionary they never asked for. */
      held?: boolean;
      /** Which of the line's words it is, counted as wordsOf counts them, so the words around
       *  it can be read as the phrase they make. */
      at?: number;
    };
    reply: Answer;
  };
  /** What a batch of runs gets drawn on it: one token per word, and the words the packs
   *  could not answer. */
  annotate: {
    data: { runs: TextRun[]; source: string; target: string; options: AnnotateOptions };
    reply: Batch;
  };
  /** What each position of the reader's frequency bar means, as one word in every N. */
  curve: { data: Record<string, never>; reply: number[] };
  /** What has stopped answering while this session was using it, in words a reader can act
   *  on. Empty is the ordinary state and shows nothing at all. */
  health: { data: Record<string, never>; reply: { trouble: string[] } };

  packs: {
    data: Record<string, never>;
    reply: { held: string[]; open: string[]; offered: Offered[] };
  };
  /** Fetch a language's pack and open it, or give one up. */
  getPack: { data: { lang: string }; reply: string | null };
  forgetPack: { data: { lang: string }; reply: boolean };
  /** A picture of the mouth making a sound, as a data URL: a page's own policy would refuse
   *  the load, and the host has no such policy. */
  diagram: { data: { file: string; width: number }; reply: string };
  /** What language a piece of text is in, and whether that is worth acting on. */
  detect: { data: { text: string }; reply: Guess };
  /** What a page is in, by the rule that decides how much text is enough. */
  readScreen: { data: { text: string }; reply: Screen };
  /** What each run of a page is in, since a page is not always in one language. */
  readRuns: { data: { texts: string[] }; reply: Screen[] };
  /** What the interface says in a language, for a page's script, which cannot read the
   *  extension's files. */
  interface: { data: { lang: string }; reply: Spoken | null };
  /** Which of two languages each of these words is in, by which dictionary holds it and, held
   *  by both, which says it more: true for the second. */
  inOther: { data: { words: string[]; mine: string; other: string }; reply: boolean[] };
  /** A transcription, symbol by symbol, for a surface with no answer to read them off. */
  symbols: { data: { ipa: string; lang?: string }; reply: IpaSymbol[] };
  /** What Wiktionary says about a word: a transcription a person wrote, and a recording of
   *  a person saying it, neither of which is in a pack. */
  enrich: { data: { word: string; lang: string }; reply: Said | null };
  /** Any sound from the network, as bytes: a recording of a sound made by a person. */
  fetch: { data: { url: string }; reply: number[] };
  /** Say one word: WAV bytes, because a page's own media policy can block an audio element
   *  loading a URL and cannot block Web Audio playing bytes. */
  speak: { data: { word: string; lang: string; accent?: string }; reply: number[] };
  /** What the engine makes of one word no dictionary means anything by, or nothing. Asked
   *  after a card is up rather than before, so a card never waits on an engine. */
  guess: { data: { word: string; source: string; target: string }; reply: string };
  /** Several words a reader selected, which only an engine can answer. */
  phrase: {
    data: { text: string; source: string; target: string; accent?: string };
    reply: Answer;
  };
  /** The other direction: something the reader wants to say, in the language they are
   *  learning, with that word's own entry so the machine's answer can be judged. Nothing
   *  comes back with a reason for it, because "no word for that" and "no model for that
   *  direction" are different things to be told. */
  say: {
    data: { text: string; source: string; target: string };
    reply: { answer: Answer | null; missing: boolean };
  };
  /** What the panel answers something typed into it with, between the reader's own language
   *  and the one they are learning: which way it was answered, and every meaning of one word
   *  or the translation of anything longer. [turned] is the way the reader set by hand. */
  ask: {
    data: { text: string; mine: string; learning: string; turned?: boolean };
    reply: PanelAnswer;
  };
  /** Something said to the panel instead of typed, in [lang], written down; or that the reader
   *  would not let the extension hear them, or that nothing was said. */
  listen: { data: { lang: string }; reply: Heard };
  /** End what the panel is recording now. */
  stopListening: { data: Record<string, never>; reply: boolean };
  /** The settings, opened from a page: the side button held and let go where it started. */
  openSettings: { data: Record<string, never>; reply: boolean };
  /** Something failed in a page, the settings view or the offscreen page, for the host to
   *  report (src/host/report.ts). */
  report: { data: Failure; reply: boolean };
}

/** What the panel's microphone heard. */
export type Heard =
  | { kind: 'said'; text: string }
  | { kind: 'refused' }
  | { kind: 'nothing' };

/** The panel's answer: which way it went, and what came back. */
export type PanelAnswer =
  | { forward: boolean; kind: 'meanings'; meanings: Meant[] }
  // A phrase: the engine's line, and where the dictionary holds the whole phrase as an entry
  // of its own ("buenos días", "auf jeden Fall"), what it says that phrase means besides.
  | { forward: boolean; kind: 'line'; line: string; ipa: string; meanings?: Meant[] }
  | { forward: boolean; kind: 'nothing' };

type Named = keyof HostProtocol;

/** What travels: the name of the question and its data, and nothing else. */
interface Asked<K extends Named = Named> {
  phonetix: K;
  data: HostProtocol[K]['data'];
}

/** What comes back, so a thrown error on the far side arrives as one here. */
type Answered<K extends Named> = { ok: HostProtocol[K]['reply'] } | { failed: string };

function isAsked(message: unknown): message is Asked {
  return typeof message === 'object' && message !== null && 'phonetix' in message;
}

/** Ask the host something. */
export async function sendMessage<K extends Named>(
  name: K,
  data: HostProtocol[K]['data']
): Promise<HostProtocol[K]['reply']> {
  const asked: Asked<K> = { phonetix: name, data };
  // Through `browser` rather than `chrome`: on Firefox the chrome namespace is the
  // callback-style one, and awaiting it there is awaiting undefined.
  const answered: Answered<K> | undefined = await browser.runtime.sendMessage(asked);
  if (!answered) throw new Error(`the host did not answer ${name}`);
  if ('failed' in answered) throw new Error(answered.failed);
  return answered.ok;
}

const handlers = new Map<Named, (data: unknown, tab?: number) => Promise<unknown>>();
let listening = false;
let failed: (error: unknown, name: Named) => void = () => undefined;

/** Who hears of a question the host failed to answer: the one who asked hears it as an error,
 *  and nobody else would. */
export function onFailure(hear: (error: unknown, name: Named) => void): void {
  failed = hear;
}

/**
 * Answer one kind of question.
 *
 * One listener for all of them, because a listener per message type is a listener per type
 * that has to decide whether a message is its own, and the ones that decide wrongly are the
 * ones that answer twice.
 */
export function onMessage<K extends Named>(
  name: K,
  handle: (message: {
    data: HostProtocol[K]['data'];
    /** The tab that asked, where a page did. */
    tab?: number;
  }) => Promise<HostProtocol[K]['reply']>
): void {
  handlers.set(name, (data, tab) => handle({ data: data as HostProtocol[K]['data'], tab }));
  if (listening) return;
  listening = true;
  browser.runtime.onMessage.addListener((message, sender, respond) => {
    if (!isAsked(message)) return false;
    const handler = handlers.get(message.phonetix);
    if (!handler) return false;
    handler(message.data, sender.tab?.id)
      .then((ok) => respond({ ok }))
      .catch((e) => {
        failed(e, message.phonetix);
        respond({ failed: String(e) });
      });
    // The reply comes later, and a listener that does not say so has its channel closed
    // before the answer is ready.
    return true;
  });
}
