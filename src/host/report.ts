// What went wrong, sent to the project's error tracker (GlitchTip, which speaks Sentry's
// protocol), so a failure a reader meets reaches whoever can fix it.
//
// Sent from the host alone. The other parts of the extension (pages, the settings view, the
// offscreen page) hand what failed to the host by message, so there is one client, one place
// that decides what a report may carry, and one address the extension talks to.
//
// A report carries what failed and where in Phonetix's own code: the error, its stack, the
// version and the browser. It never carries what the reader was reading: no page address, no
// page text, no word, no breadcrumbs of what happened before, no IP address. PRIVACY.md says
// the same, and the two change together.
//
// The address is built in (WXT_REPORT_DSN, set by scripts/release.mjs). A build without one
// reports nothing and says so in the console; it is never an error to have none.
import {
  BrowserClient, Scope, dedupeIntegration, defaultStackParser, linkedErrorsIntegration,
  makeFetchTransport, type ErrorEvent as Reported, type StackFrame,
} from '@sentry/browser';
import { OWN, type Part } from './uncaught';

export type { Part };

const DSN: string = (import.meta.env as { WXT_REPORT_DSN?: string }).WXT_REPORT_DSN ?? '';

let scope: Scope | null | undefined;

/** A path in the extension's own files as the build names it, or nothing for anything else:
 *  a frame from a page's script says where the reader was. */
function ownPath(path: string | undefined): string | undefined {
  if (!path) return path;
  return path.startsWith(OWN) ? `~/${path.slice(OWN.length)}` : '<elsewhere>';
}

/** Words between quotes are where a message would carry what the reader read ("no entry for
 *  'casa'"), and an address is where they read it. Both go. */
export function scrubbed(text: string): string {
  return text
    .replace(/(["'«“‘])[^"'»”’]{1,200}(["'»”’])/g, '$1…$2')
    .replace(/\b[a-z][a-z0-9+.-]*:\/\/[^\s)"']+/gi, (url) => (url.startsWith(OWN) ? `~/${url.slice(OWN.length)}` : '<address>'))
    .slice(0, 500);
}

/** Only what says where in Phonetix it failed, and the version and the browser. */
export function stripped(event: Reported): Reported {
  delete event.request;
  delete event.user;
  delete event.breadcrumbs;
  delete event.extra;
  delete event.server_name;
  if (event.message) event.message = scrubbed(event.message);
  for (const exception of event.exception?.values ?? []) {
    if (exception.value) exception.value = scrubbed(exception.value);
    for (const frame of exception.stacktrace?.frames ?? ([] as StackFrame[])) {
      frame.filename = ownPath(frame.filename);
      frame.abs_path = ownPath(frame.abs_path);
      delete frame.vars;
      delete frame.pre_context;
      delete frame.context_line;
      delete frame.post_context;
    }
  }
  return event;
}

/** The client, made the first time something is reported. Null where this build has no
 *  address, or where the reader has not allowed it (Firefox, which asks). */
async function client(): Promise<Scope | null> {
  if (scope !== undefined) return scope;
  if (!DSN) {
    console.warn('Phonetix: this build has no error report address; failures are only logged here');
    return (scope = null);
  }
  // Firefox lets an add-on send technical data only where the reader allowed it, at install
  // or later in the add-on's permissions.
  if (import.meta.env.FIREFOX) {
    const allowed = await browser.permissions
      .contains({ data_collection: ['technicalAndInteraction'] } as never)
      .catch(() => false);
    if (!allowed) return null;
  }
  const made = new BrowserClient({
    dsn: DSN,
    release: `phonetix@${browser.runtime.getManifest().version}`,
    environment: import.meta.env.BROWSER,
    transport: makeFetchTransport,
    stackParser: defaultStackParser,
    // None of the defaults that watch the page, its console, its requests or its clicks:
    // those are what a reader did, and the host has no page anyway.
    integrations: [dedupeIntegration(), linkedErrorsIntegration()],
    dataCollection: { userInfo: false },
    maxBreadcrumbs: 0,
    beforeSend: stripped,
  });
  const fresh = new Scope();
  fresh.setClient(made);
  made.init();
  return (scope = fresh);
}

/** Something failed. Logged here as well, so the console still shows it. */
export function report(error: unknown, part: Part, what?: string): void {
  console.error(`Phonetix ${part}${what ? ` (${what})` : ''}:`, error);
  void client().then((s) => {
    if (!s) return;
    const forked = s.clone();
    forked.setTag('part', part);
    if (what) forked.setTag('what', what);
    if (error instanceof Error) forked.captureException(error);
    else forked.captureMessage(scrubbed(String(error)), 'error');
  }).catch((e) => console.error('Phonetix: the error report could not be sent', e));
}
