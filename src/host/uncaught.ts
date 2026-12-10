// Errors nothing caught, in whichever part of the extension this runs in, handed to whoever
// reports them: the host itself, or the host by message from a page, the settings view or the
// offscreen page. Kept apart from the reporter so those parts do not carry its client.
import { sendMessage } from './messages';

/** Where in the extension something failed: the part's own name, never a page's. */
export type Part = 'host' | 'page' | 'settings' | 'offscreen' | 'viewbook' | 'listen' | 'microphone';

/** The extension's own address. A stack in these files is Phonetix's; a report names a file
 *  relative to it, so it carries no install's id. */
export const OWN = browser.runtime.getURL('/');

/** What crosses to the host: an error is not structured-cloneable across every browser's
 *  messaging, its parts are. */
export interface Failure {
  name: string;
  message: string;
  stack?: string;
  part: Part;
  what?: string;
}

export function failure(error: unknown, part: Part, what?: string): Failure {
  if (error instanceof Error) {
    return { name: error.name, message: error.message, stack: error.stack, part, what };
  }
  return { name: 'Error', message: String(error), part, what };
}

/** An Error again, on the host's side, with the stack it had where it was thrown. */
export function rebuilt(failed: Failure): Error {
  const error = new Error(failed.message);
  error.name = failed.name;
  if (failed.stack) error.stack = failed.stack;
  return error;
}

/** Hand a failure to the host. A host that cannot be reached is logged and nothing more: the
 *  failure is already in this console. */
export function toHost(error: unknown, part: Part, what?: string): void {
  console.error(`Phonetix ${part}${what ? ` (${what})` : ''}:`, error);
  void sendMessage('report', failure(error, part, what))
    .catch((e) => console.error('Phonetix: the failure could not reach the host', e));
}

/**
 * Errors nothing caught. A page's own errors pass the same listener in a content script and are
 * left alone: only a stack in Phonetix's own files is Phonetix's.
 */
export function catchUncaught(part: Part, send: (error: unknown, part: Part) => void = toHost): void {
  const ours = (error: unknown) =>
    part !== 'page' || (error instanceof Error && (error.stack ?? '').includes(OWN));
  self.addEventListener('error', (event) => {
    const error: unknown = (event as { error?: unknown }).error ?? (event as { message?: string }).message;
    if (ours(error)) send(error, part);
  });
  self.addEventListener('unhandledrejection', (event) => {
    if (ours(event.reason)) send(event.reason, part);
  });
}
