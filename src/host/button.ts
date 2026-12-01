// The toolbar button: a press turns Phonetix off or on, and its menu opens the settings.
//
// The button is the one control a reader always has in reach, and off or on is what they reach
// for most. So it has no popup of its own: the settings open from the menu its right click
// shows, in the same popup at the same place, and whatever opened that popup gives the button
// back its press once it is open (src/entrypoints/popup/main.ts). The button shows which it is:
// in colour while Phonetix reads, grey while it is off, and its tooltip says what a press does.
import { current, set, watch, type Settings } from '@/settings';
import { say } from '@/data/wording';
import { interfaceFor, speakIn, spokenFrom } from '@/data/interface';

/** The menu entry that opens the settings. */
const SETTINGS = 'open-settings';

/** The button, by its Manifest V3 name or by Firefox's Manifest V2 one. */
function button(): typeof browser.action {
  return (browser.action ?? browser.browserAction) as typeof browser.action;
}

/** Where on the button's own menu an entry goes, in this browser's manifest version. */
const ON_BUTTON = (import.meta.env.MANIFEST_VERSION === 2 ? 'browser_action' : 'action') as 'action';

/** Turn Phonetix off or on with a press, open the settings from the menu, and show which it is. */
export function buttonSwitches(): void {
  button().onClicked.addListener(() => {
    void current().then((settings) => set('on', !settings.on));
  });
  browser.contextMenus.onClicked.addListener(({ menuItemId }) => {
    if (menuItemId === SETTINGS) openSettings();
  });
  browser.runtime.onInstalled.addListener(() => {
    browser.contextMenus.create({ id: SETTINGS, title: 'Settings', contexts: [ON_BUTTON] },
      () => void browser.runtime.lastError);
    void current().then(shown);
  });
  let was: Settings | null = null;
  watch((settings) => {
    if (was && was.on === settings.on && was.target === settings.target) return;
    was = settings;
    void shown(settings);
  });
  void current().then((settings) => {
    was = settings;
    return shown(settings);
  });
}

/**
 * Open the settings in the button's popup, where they always open. The press that opens them
 * has gone to the menu, so the button is given its popup for this one opening; the popup hands
 * the button its press back as soon as it is up. Where the browser will not open it, in a tab.
 */
export function openSettings(): void {
  const at = button();
  // Not awaited: Firefox opens a popup only while the press that asked is being handled.
  void at.setPopup({ popup: '/popup.html' });
  at.openPopup().catch(() => {
    void at.setPopup({ popup: '' });
    void browser.tabs.create({ url: browser.runtime.getURL('/popup.html') });
  });
}

/** Draw the button the way Phonetix is now, and say on it what a press does. */
async function shown(settings: Settings): Promise<void> {
  const lang = interfaceFor(settings.target);
  speakIn(lang, await spokenFrom(lang));
  const at = button();
  await at.setTitle({ title: say(settings.on ? 'button-turn-off' : 'button-turn-on') });
  await browser.contextMenus.update(SETTINGS, { title: say('button-settings') }).catch(() => undefined);
  if (settings.on) {
    await at.setIcon({ path: iconPaths() });
    return;
  }
  const grey = await greyIcons().catch(() => null);
  if (grey) await at.setIcon({ imageData: grey as never });
}

/** The icons the manifest names, by size. */
function iconPaths(): Record<string, string> {
  const manifest = browser.runtime.getManifest() as { icons?: Record<string, string> };
  return Object.fromEntries(
    Object.entries(manifest.icons ?? {}).map(([size, path]) => [size, path.startsWith('/') ? path : `/${path}`]));
}

/** The button's icons in grey, drawn from its own, at the sizes a toolbar shows. */
let greyed: Promise<Record<number, ImageData>> | null = null;
function greyIcons(): Promise<Record<number, ImageData>> {
  greyed ??= (async () => {
    const paths = iconPaths();
    const sizes = Object.keys(paths).map(Number).sort((a, b) => a - b);
    const out: Record<number, ImageData> = {};
    for (const size of [16, 32]) {
      const source = sizes.find((s) => s >= size) ?? sizes[sizes.length - 1];
      const blob = await (await fetch(browser.runtime.getURL(paths[source] as never))).blob();
      const image = await createImageBitmap(blob);
      const canvas = new OffscreenCanvas(size, size);
      const context = canvas.getContext('2d')!;
      context.drawImage(image, 0, 0, size, size);
      const data = context.getImageData(0, 0, size, size);
      for (let at = 0; at < data.data.length; at += 4) {
        const [r, g, b] = [data.data[at], data.data[at + 1], data.data[at + 2]];
        const y = Math.round(r * 0.299 + g * 0.587 + b * 0.114);
        data.data[at] = data.data[at + 1] = data.data[at + 2] = y;
        data.data[at + 3] = Math.round(data.data[at + 3] * 0.55);
      }
      out[size] = data;
    }
    return out;
  })();
  return greyed;
}
