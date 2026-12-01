#!/usr/bin/env python3
"""A chat page that scrolls inside a box of its own, the way an assistant's answers are read.

Taken from a recording of a reader on such a page (Paseo, dark): words replaced by how they are
said, a paragraph selected for its card, and the page scrolled with the card up. What has to
hold there:

- A paragraph selected opens its card, inside the window, and the card's transcription stays
  inside the card: a long one ran past both its edges.
- A transcription the text quotes ("/ʃut/") is said as it is written, not spelled out letter by
  letter as though it were a word.
- Scrolled with the card up, the card and the light round the selection go with the text.
- A word drawn over is answered by its card when the pointer rests on it, and the word it
  replaced is shown over it as tall as the line, on a ground of its own.

  pnpm build && uv run python scripts/proofread/chat_page.py
Pictures of each step go to $PHONETIX_SHOTS (default .cache/shots/chat_page).
"""
import base64
import http.server
import json
import os
import sys
import threading
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from harness import PipeCDP  # noqa: E402
from on_a_page import ChromeHand, evaluate  # noqa: E402

PORT = int(os.environ.get("PHONETIX_CHAT_PORT", "8945"))
SHOTS = os.environ.get("PHONETIX_SHOTS", os.path.join(os.path.dirname(os.path.dirname(HERE)), ".cache", "shots", "chat_page"))

QUOTED = ("What would answer that directly is a line on US cards for these pairs, like "
          "\"u is long in /ʃut/, as in shoot; ʊ is short, as in foot\". Do you want that?")
LONG = ("So the fix belongs in how the card explains any vowel. Each vowel's explanation states "
        "whether it is long or short in the accent shown, whether a length mark says so or the "
        "symbol does. That covers every pair in every accent through one rule.")

PAGE = f"""<!doctype html><html lang='en'><meta charset='utf-8'>
<style>
  html, body {{ margin: 0; height: 100%; background: #1e1f20; color: #d6d6d6;
    font: 14px/1.6 system-ui, sans-serif; overflow: hidden; }}
  #list {{ position: absolute; inset: 0; overflow-y: auto; padding: 24px 24px 600px; }}
  .bubble {{ margin: 24px 0 24px auto; width: fit-content; max-width: 60%; background: #3a3b3c;
    border-radius: 14px; padding: 10px 14px; }}
  .answer p {{ max-width: 620px; }}
</style>
<body><div id='list'>
  <div class='answer'><p>You're right, a special line for that one pair would be a hack. The
  general rule is this: where a transcription writes no length mark, the symbol itself carries
  the length.</p><p id='long'>{LONG}</p></div>
  <div class='bubble'>cool, would the ipa only tooltip have helped me there?</div>
  <div class='answer'><p>Partly, yes. In the card, every sound of the transcription can be
  tapped. It names the symbol, plays the sound, shows a mouth making it, and gives an example
  word.</p><p id='quoted'>{QUOTED}</p></div>
  <div class='bubble'>what? no specific hacks idiot! thats like a super basic rule!</div>
</div></body></html>""".encode()

CARD_JS = """(() => {
  const host = document.getElementById('phonetix-card-host');
  const frame = host?.shadowRoot?.querySelector('.card')?.parentElement;
  const card = host?.shadowRoot?.querySelector('.card');
  if (!card) return null;
  const r = card.getBoundingClientRect();
  const over = [...card.querySelectorAll('*')].filter(e => {
    const b = e.getBoundingClientRect();
    return b.width > 0 && (b.left < r.left - 1 || b.right > r.right + 1);
  }).map(e => e.className + ':' + (e.textContent || '').slice(0, 30));
  return {text: card.innerText.replace(/\\s+/g, ' ').slice(0, 300),
          ipa: card.querySelector('.card-strip .ipa')?.textContent ?? '',
          left: r.left, right: r.right, top: r.top, bottom: r.bottom,
          width: innerWidth, height: innerHeight, over};
})()"""

LIGHTS_JS = """(() => {
  const e = document.getElementById('phonetix-card-host-ember')?.shadowRoot;
  return [...(e?.querySelectorAll('[data-span]') ?? [])].map(x => {
    const r = x.getBoundingClientRect(); return Math.round(r.top); });
})()"""

PARA_JS = """(() => {
  const p = document.getElementById(%s); const r = document.createRange(); r.selectNodeContents(p);
  const rects = [...r.getClientRects()].filter(b => b.width > 0);
  const a = rects[0], z = rects[rects.length - 1];
  return {x0: a.left + 1, y0: a.top + a.height / 2, x1: z.right - 1, y1: z.top + z.height / 2,
          top: p.getBoundingClientRect().top};
})()"""


def serve():
    class Page(http.server.BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def do_GET(self):
            self.send_response(200)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.end_headers()
            self.wfile.write(PAGE)

    server = http.server.ThreadingHTTPServer(("127.0.0.1", PORT), Page)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server


def shot(cdp, session, name):
    os.makedirs(SHOTS, exist_ok=True)
    got = cdp.send("Page.captureScreenshot", {"format": "png"}, session=session)
    path = os.path.join(SHOTS, f"{name}.png")
    with open(path, "wb") as f:
        f.write(base64.b64decode(got["data"]))
    return path


def card_now(hand, want=None, tries=30):
    card = None
    for _ in range(tries):
        card = hand.ask(CARD_JS)
        if card and card["text"] and (want is None or want(card)):
            return card
        time.sleep(0.3)
    return card


def select(hand, which):
    hand.click(5, 5)
    time.sleep(0.6)
    at = hand.ask(PARA_JS % json.dumps(which))
    hand.drag((at["x0"], at["y0"]), (at["x1"], at["y1"]), steps=14)
    return at


def main():
    server = serve()
    cdp = PipeCDP()
    failures = []
    try:
        cdp.send("Target.setDiscoverTargets", {"discover": True})
        ext = cdp.ensure_extension()

        def attach(url):
            target = cdp.send("Target.createTarget", {"url": url})["targetId"]
            session = cdp.send("Target.attachToTarget", {"targetId": target, "flatten": True})["sessionId"]
            cdp.send("Runtime.enable", session=session)
            return session

        book = attach(f"chrome-extension://{ext}/viewbook.html")
        time.sleep(2)
        values = {"on": True, "targetLanguage": "de", "knownLanguages": ["de", "en"], "learn": "es",
                  "layer": "sound", "density": 3, "delay": 300}
        if os.environ.get("PHONETIX_PACKS"):
            values["packBaseUrl"] = os.environ["PHONETIX_PACKS"]
        evaluate(cdp, book, f"chrome.storage.local.set({json.dumps(values)})")
        for lang in ("en", "es", "de"):
            evaluate(cdp, book, f"chrome.runtime.sendMessage({{phonetix:'getPack',data:{{lang:'{lang}'}}}})")
        # The toolbar button: a press turns Phonetix off or on, so it has no popup, and its
        # tooltip says what a press does; the settings open in its popup from its menu, and the
        # popup gives the button its press back once it is up.
        button = lambda: evaluate(cdp, book, "Promise.all([chrome.action.getPopup({}), chrome.action.getTitle({})]).then(r => JSON.stringify(r))")
        time.sleep(1)
        on = json.loads(button())
        evaluate(cdp, book, "chrome.storage.local.set({on: false})")
        time.sleep(1)
        off = json.loads(button())
        evaluate(cdp, book, "chrome.storage.local.set({on: true})")
        time.sleep(1)
        opened = evaluate(cdp, book, "chrome.action.setPopup({popup: 'popup.html'}).then(() => chrome.action.openPopup()).then(() => 'opened', e => String(e))")
        time.sleep(2)
        after = json.loads(button())
        print(f"  button: on {on}, off {off}, settings {opened}, then {after}")
        # In the reader's own language, German here.
        with open(os.path.join(os.path.dirname(os.path.dirname(HERE)), "public", "interface", "de.json")) as f:
            says = json.load(f)["says"]
        if on != ["", says["button-turn-off"]] or off != ["", says["button-turn-on"]]:
            failures.append(f"the button does not turn Phonetix off and on with a press that says so: on {on}, off {off}")
        if opened == "opened" and after[0] != "":
            failures.append(f"the settings popup did not give the button its press back: {after}")
        # A sound tapped on a card says how long it is where the transcription does, in the
        # vowel itself in American English: /ʃut/ and /fʊt/ have no length mark between them.
        for word, vowel, want in (("shoot", "u", "long close back rounded vowel"),
                                  ("foot", "ʊ", "short near-close back rounded vowel")):
            named = evaluate(cdp, book, "chrome.runtime.sendMessage({phonetix:'lookUp',data:{word:%s,source:'en',"
                             "target:'de',accent:'en-US',before:'',drawn:'',line:'',describe:false,quick:true}})"
                             ".then(r => JSON.stringify((r.ok || r).symbols.filter(x => x.token === %s).map(x => x.name)))"
                             % (json.dumps(word), json.dumps(vowel)))
            print(f"  {word}, its {vowel}: {named}")
            if want not in (named or ""):
                failures.append(f"the {vowel} of {word} is not named {want!r}: {named}")
        page = attach(f"http://127.0.0.1:{PORT}/")
        cdp.send("Emulation.setDeviceMetricsOverride",
                 {"width": 1124, "height": 640, "deviceScaleFactor": 1, "mobile": False}, session=page)
        time.sleep(7)
        hand = ChromeHand(cdp, page)

        # The paragraph that quotes a transcription, selected.
        select(hand, "quoted")
        card = card_now(hand)
        shot(cdp, page, "1-quoted-selected")
        print(f"  quoted, selected: {card}")
        if not card:
            failures.append("selecting the paragraph that quotes /ʃut/ opened no card")
        else:
            if card["left"] < 0 or card["right"] > card["width"] or card["top"] < 0 or card["bottom"] > card["height"]:
                failures.append(f"the card is outside the window: {card}")
            para = hand.ask(PARA_JS % json.dumps("quoted"))
            if card["bottom"] > para["top"] + 2 and card["top"] < para["y1"]:
                failures.append(f"the card covers the words it is about: card {card['top']:.0f}-{card['bottom']:.0f}, words from {para['top']:.0f}")
            if card["over"]:
                failures.append(f"what the card says runs out of it: {card['over'][:4]}")
            if "ʃut" not in card["ipa"]:
                failures.append(f"the quoted /ʃut/ is not said as written: {card['ipa']!r}")

            # Scrolled with the card up: the card and the light go with the text.
            time.sleep(1.5)
            lights = hand.ask(LIGHTS_JS)
            para = hand.ask(PARA_JS % json.dumps("quoted"))
            if not lights or abs(lights[0] - para["top"]) > 12:
                failures.append(f"the light is not round the selected paragraph (at {para['top']:.0f}): {lights}")
            hand.ask("(() => { document.getElementById('list').scrollBy(0, 120); return 1; })()")
            time.sleep(0.8)
            moved = hand.ask(CARD_JS)
            lights_moved = hand.ask(LIGHTS_JS)
            para = hand.ask(PARA_JS % json.dumps("quoted"))
            shot(cdp, page, "2-scrolled")
            print(f"  scrolled 120: card {card['top']:.0f}-{card['bottom']:.0f} -> {moved and (round(moved['top']), round(moved['bottom']))}, "
                  f"paragraph at {para['top']:.0f}, lights {lights} -> {lights_moved}")
            # The card beside its paragraph still: touching it from above or below, or over it
            # only where the window leaves no room.
            if moved and not (abs(moved["bottom"] - para["top"]) < 30 or abs(moved["top"] - para["y1"] - 10) < 30
                              or (moved["top"] < para["y1"] and moved["bottom"] > para["top"])):
                failures.append(f"the card is not by its paragraph after the scroll: card {moved}, paragraph {para}")
            if lights and (not lights_moved or abs((lights[0] - lights_moved[0]) - 120) > 6):
                failures.append(f"the light stayed where it was while the text scrolled 120: {lights} -> {lights_moved}")

        # A long paragraph, as a reader selects one, has its card too.
        hand.ask("(() => { document.getElementById('list').scrollTo(0, 0); return 1; })()")
        time.sleep(0.5)
        select(hand, "long")
        card = card_now(hand, want=lambda c: "vowel" in c["text"] or "ˈvaʊ" in c["ipa"], tries=40)
        shot(cdp, page, "3-long-selected")
        print(f"  long paragraph, selected: {card and card['text'][:120]}")
        if not card or not card["text"]:
            failures.append(f"selecting a paragraph of {len(LONG)} characters opened no card")

        # A word drawn over: its card, and the word it replaced shown over it.
        hand.click(5, 5)
        time.sleep(0.8)
        drawn = hand.ask("""(() => {
          const w = [...document.querySelectorAll('.px-w')].find(e => e.querySelector('.px-was'));
          if (!w) return null; const r = w.getBoundingClientRect();
          return {x: r.left + r.width / 2, y: r.top + r.height / 2, was: w.querySelector('.px-was').textContent,
                  height: r.height};
        })()""")
        if not drawn:
            failures.append("no word on the page was drawn over")
        else:
            hand.move(drawn["x"] - 40, drawn["y"] - 30)
            time.sleep(0.3)
            hand.move(drawn["x"] - 2, drawn["y"])
            hand.move(drawn["x"], drawn["y"])
            card = card_now(hand, tries=20)
            reveal = hand.ask("""(() => {
              const w = document.querySelector('.px-w.px-showing'); if (!w) return null;
              const was = w.querySelector('.px-was'), r = w.getBoundingClientRect(), s = was.getBoundingClientRect();
              const cs = getComputedStyle(was);
              return {boxTop: r.top, boxBottom: r.bottom, top: s.top, bottom: s.bottom, bg: cs.backgroundColor,
                      shadow: cs.boxShadow, line: parseFloat(getComputedStyle(w.parentElement).lineHeight)};
            })()""")
            shot(cdp, page, "4-drawn-word")
            print(f"  drawn word {drawn['was']!r}: card {card and card['text'][:80]}; shown over it {reveal}")
            if not card or not card["text"]:
                failures.append(f"resting on the drawn word {drawn['was']!r} opened no card")
            if not reveal:
                failures.append(f"the word {drawn['was']!r} replaced is not shown over its drawing")
            else:
                if abs((reveal["bottom"] - reveal["top"]) - (reveal["boxBottom"] - reveal["boxTop"])) > 1.5:
                    failures.append(f"the word shown is not as tall as its drawing: {reveal}")
                if reveal["shadow"] in ("none", "") and "rgba(0, 0, 0, 0)" in reveal["bg"]:
                    failures.append(f"the word shown has no ground of its own: {reveal}")
    finally:
        cdp.close()
        server.shutdown()
    print(f"  pictures in {SHOTS}")
    if failures:
        print("FAIL - " + "; ".join(failures))
        sys.exit(1)
    print("PASS - on a chat page that scrolls in a box: selections have cards that fit and follow, "
          "quoted transcriptions are said as written, drawn words have cards")


if __name__ == "__main__":
    main()
