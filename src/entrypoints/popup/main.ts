// The settings view, where the browser puts it. Everything it does is in src/ext/popup.
import { mount, unmount } from 'svelte';
import App from '@/ext/popup/App.svelte';
import './app.css';
import { themeOf } from '@/ui/theme';
import { current, darkSide, watch } from '@/settings';
import { interfaceFor, markDocument, speakIn, spokenFrom } from '@/data/interface';
import { catchUncaught } from '@/host/uncaught';

catchUncaught('settings');

// The palette on the document itself. The tokens are defined per theme and mode, so a
// stylesheet binding a component library to them has to find them at the root: put them on an
// element inside the page instead and :root carries none of them, the library falls back to
// its own colours, and the settings view comes out in a palette this product does not use.
const dark = window.matchMedia('(prefers-color-scheme: dark)').matches;
// The palette the reader chose and the side of it they asked for, read before the view is
// drawn so it opens in theirs rather than flickering out of the product's own.
void current().then((settings) => {
  document.documentElement.className = themeOf(darkSide(settings, dark), settings.theme);
});
document.documentElement.classList.add(...themeOf(dark).split(' '));

// Opened from the button's menu, which gave the button this popup for the one opening: the
// button has its press back, which turns Phonetix off or on (src/host/button.ts). Opened in a
// tab, the button has none already.
void (browser.action ?? browser.browserAction)?.setPopup({ popup: '' }).catch(() => undefined);

const app = document.getElementById('app')!;

// A whole number of pixels tall. The browser sizes the popup window to the document and rounds
// a fractional height down, and rows set in a line height of 1.3 are fractions of a pixel: a
// view 506.8px tall got a 506px window and scrolled by the pixel it lost.
// The body is held to the view's height rounded up, and the view itself is left free, so it is
// still told when a screen half as tall replaces it.
new ResizeObserver(() => {
  document.body.style.minHeight = `${Math.ceil(app.getBoundingClientRect().height)}px`;
}).observe(app);

// In the reader's own language, read before the view is drawn so it opens in theirs; and drawn
// again in another when they make another language their own.
let shown: string | null = null;
let drawn: ReturnType<typeof mount> | null = null;
/** One drawing at a time: the first settings read and a change arriving while its words load
 *  would otherwise each draw a view, one over the other. */
let drawing = Promise.resolve();
function draw(mine: string): void {
  drawing = drawing.then(async () => {
    const lang = interfaceFor(mine);
    if (lang === shown) return;
    shown = lang;
    speakIn(lang, await spokenFrom(lang));
    markDocument();
    if (drawn) await unmount(drawn);
    drawn = mount(App, { target: app });
  });
}
void current().then((settings) => draw(settings.target));
watch((settings) => draw(settings.target));
