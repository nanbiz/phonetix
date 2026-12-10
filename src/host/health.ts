// What has stopped answering, as it happens.
//
// An engine that quietly fails looks exactly like a word no dictionary holds: the annotation is
// simply missing, and a reader concludes the product is bad at the language they are reading.
// The one place they can find out is the settings view, and what it shows is this.
//
// Recorded rather than probed. Asking each engine whether it is alive means waking it, running
// a word through it and taking down whatever it had going - which is how a health check ends up
// being the thing that breaks the health it reports on. What is reported here is what actually
// failed while answering something a reader asked for.

import { report } from './report';

/** One thing that went wrong, and when. */
interface Trouble {
  what: string;
  said: string;
  at: number;
}

/** How long a failure is worth reporting. Older than this and the reader has moved on. */
const REMEMBERED = 10 * 60 * 1000;

const seen = new Map<string, Trouble>();

/**
 * Something failed. Kept under its own name, so one engine failing repeatedly is one line
 * rather than a hundred.
 *
 * What is kept is the sentence a reader can act on, not the exception: "Failed to fetch" is
 * what the console is for, and a reader reading it learns nothing they can do. The caller says
 * what happened in words because the caller is the one that knows what it was trying to do.
 */
export function noted(what: string, said: string): void {
  // Reported once when it starts, not on every word that meets it again.
  if (seen.get(what)?.said !== said) report(new Error(`${what} ${said}`), 'host', what);
  seen.set(what, { what, said, at: Date.now() });
}

/** Something answered. Whatever it was blamed for before is over. */
export function answered(what: string): void {
  seen.delete(what);
}

/**
 * A clean slate, for when what failed is no longer the situation.
 *
 * Changing where the dictionaries come from is the case this exists for: everything recorded
 * against the old host was about the old host, and leaving it up afterwards leaves a reader
 * who has just fixed their setting looking at a complaint about it. The engines will record
 * again soon enough if they are still not answering.
 */
export function afresh(): void {
  seen.clear();
}

/** What has failed recently, in the words a reader can act on. */
export function recent(): string[] {
  const now = Date.now();
  const out: string[] = [];
  for (const [name, trouble] of seen) {
    if (now - trouble.at > REMEMBERED) {
      seen.delete(name);
      continue;
    }
    // A sentence of its own, with what it costs, as the phone writes its own.
    const named = trouble.what.charAt(0).toUpperCase() + trouble.what.slice(1);
    out.push(`${named} ${trouble.said}. Words it would have answered are missing until it does.`);
  }
  return out;
}
