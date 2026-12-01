// A newer build of the extension taking over in a browser that is already running.
//
// A browser that loads the extension unpacked from a folder reads it once, at its start or a
// reload, and keeps running that build while a newer one is written into the same folder. The
// build compiles a stamp of its own into the code and writes the same stamp into build.txt last
// of all; the worker reads the file every half minute, and reloads into the folder's build
// once it holds another.
//
// A reload, from the folder or from an update the store or a package delivered, cuts every
// page's content script off from the extension: the page keeps its drawing and its listeners,
// and every card it opens asks a worker that no longer answers it. So after one the content
// script goes into every open page again, and the one already there gives way to it.

import { interfaceFor, speakIn, spokenFrom } from '@/data/interface';
import { say } from '@/data/wording';
import { current } from '@/settings';

/** The alarm that looks at the folder. Half a minute is the shortest a packed build allows. */
const LOOK = 'look-for-a-newer-build';

/** What the folder's build.txt says, or nothing where it has none or is being rewritten. */
async function onDisk(): Promise<string | null> {
  try {
    const response = await fetch(browser.runtime.getURL('/build.txt' as never), { cache: 'no-store' });
    return response.ok ? (await response.text()).trim() : null;
  } catch {
    return null;
  }
}

/** Follow the folder's builds, where the extension was loaded from one. */
export function followBuilds(): void {
  // The store's copy is built without alarms: the store updates it, and asks for no permission
  // that copy has no use for.
  if (import.meta.env.FIREFOX || import.meta.env.SAFARI || !browser.alarms) return;
  // As the worker starts, so an alarm that wakes it is heard.
  browser.alarms.onAlarm.addListener(({ name }) => {
    if (name === LOOK) void look();
  });
  void (async () => {
    const self = await browser.management.getSelf().catch(() => null);
    if (self?.installType !== 'development' || !RUNNING) return;
    await look();
    await keep(LOOK, 0.5);
  })();
}

/** An alarm every so many minutes, made once: made again, its next turn moves out by that much,
 *  and a worker started more often than that would never hear it. */
async function keep(name: string, periodInMinutes: number): Promise<void> {
  if (!(await browser.alarms.get(name))) await browser.alarms.create(name, { periodInMinutes });
}

/** This build's stamp, compiled in; nothing outside a build. */
const RUNNING: string = (import.meta.env as { PHONETIX_BUILD?: string }).PHONETIX_BUILD ?? '';

/** Reload into the folder's build, where it is another than this one. */
async function look(): Promise<void> {
  const now = await onDisk();
  if (now && RUNNING && now !== RUNNING) browser.runtime.reload();
}

/** Put the content script back into every open page after the extension was reloaded. */
export function reachOpenPages(): void {
  if (import.meta.env.FIREFOX || import.meta.env.SAFARI) return;
  browser.runtime.onInstalled.addListener(({ reason }) => {
    if (reason !== 'update') return;
    void (async () => {
      const files = browser.runtime.getManifest().content_scripts?.flatMap((script) => script.js ?? []) ?? [];
      const tabs = await browser.tabs.query({ url: ['http://*/*', 'https://*/*', 'file:///*'] });
      const ids = tabs.flatMap((tab) => (tab.id === undefined ? [] : [tab.id]));
      await Promise.all(ids.map((tabId) =>
        browser.scripting.executeScript({ target: { tabId }, files: files as never[] }).catch(() => null)));
    })();
  });
}

/** The alarm that asks the release for a newer package. */
const ASK = 'ask-for-a-newer-package';

/** The toolbar button's menu entry. */
const CHECK = 'check-for-updates';

/** In the reader's own language, where the interface has words in it. */
async function speakTheirs(): Promise<void> {
  const lang = interfaceFor((await current()).target);
  speakIn(lang, await spokenFrom(lang));
}

/**
 * Follow the project's releases, where the extension was installed from one of their packages.
 *
 * A package names the release's updates.xml as where it updates from. The browser asks there
 * every few hours on its own and runs a new version once the extension reloads; this asks every
 * hour, and at once from the toolbar button's menu, and reloads as soon as one is ready. The
 * store's own builds update from the store, which names no such address.
 */
export function followReleases(): void {
  if (import.meta.env.FIREFOX || import.meta.env.SAFARI || !browser.alarms) return;
  const address = (browser.runtime.getManifest() as { update_url?: string }).update_url ?? '';
  if (!address || /(^|\.)google\.com$/.test(new URL(address).hostname)) return;
  browser.runtime.onUpdateAvailable.addListener(() => browser.runtime.reload());
  browser.alarms.onAlarm.addListener(({ name }) => {
    if (name === ASK) void ask(false);
  });
  void keep(ASK, 60);
  browser.contextMenus.onClicked.addListener(({ menuItemId }) => {
    if (menuItemId === CHECK) void ask(true);
  });
  browser.runtime.onInstalled.addListener(() => {
    void speakTheirs().then(() => browser.contextMenus.create(
      { id: CHECK, title: say('check-updates'), contexts: ['action'] }, () => void browser.runtime.lastError));
  });
  // What a check said is put back when the worker next starts, as well as after a minute: a
  // worker that idles out takes the minute's timer with it.
  void speakTheirs().then(() => browser.contextMenus.update(CHECK, { title: say('check-updates') }))
    .catch(() => undefined);
}

/** Ask the release for a newer package, and where the reader asked, say on the menu what came back. */
async function ask(asked: boolean): Promise<void> {
  const running = browser.runtime.getManifest().version;
  const { status, version } = await browser.runtime.requestUpdateCheck()
    .then((got) => (Array.isArray(got) ? { status: got[0], version: got[1]?.version } : got) as { status: string; version?: string })
    .catch(() => ({ status: 'failed', version: undefined }));
  if (!asked) return;
  await speakTheirs();
  const title = {
    update_available: say('updating-to', version ?? ''),
    no_update: say('up-to-date', running),
    throttled: say('checked-recently', running),
  }[status] ?? say('update-no-answer');
  await browser.contextMenus.update(CHECK, { title }).catch(() => undefined);
  setTimeout(() => void browser.contextMenus.update(CHECK, { title: say('check-updates') }).catch(() => undefined), 60_000);
}
