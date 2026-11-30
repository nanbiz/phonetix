#!/usr/bin/env python3
"""A newer build written into the folder a browser loads unpacked takes over in the running browser.

The browser reads the folder once and keeps running that build. The worker looks at the build's
build.txt every half minute and reloads once it has changed; the reload cuts the open pages'
content scripts off, so the content script goes into every open page again and the old one
takes away what it drew.

On a copy of .output/chrome-mv3, so a browser that loads the real folder is not reloaded: a
page is opened and its card asked for, the content script goes into it again the way the
worker puts it into every open page after a reload, and the page, never reloaded, gives one
card, the old script's gone; then build.txt is rewritten and the worker reloads.

  pnpm build && uv run python scripts/proofread/rebuilt.py
"""
import http.server
import json
import os
import shutil
import sys
import tempfile
import threading
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import harness  # noqa: E402

PORT = int(os.environ.get("PHONETIX_REBUILT_PORT", "8943"))

PAGE = (
    "<!doctype html><html lang='en'><meta charset='utf-8'><body style='font:20px serif;margin:40px'>"
    "<p>The garden behind the house was full of roses and old apple trees.</p></body></html>"
).encode()

WORD_JS = """
(() => {
  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  for (let n; (n = walker.nextNode());) {
    const at = n.textContent.indexOf('garden');
    if (at < 0) continue;
    const r = document.createRange();
    r.setStart(n, at); r.setEnd(n, at + 6);
    const b = r.getBoundingClientRect();
    return {x: b.left + b.width / 2, y: b.top + b.height / 2};
  }
  return null;
})()
"""

CARD_JS = """
(() => {
  const hosts = document.querySelectorAll('#phonetix-card-host');
  const card = hosts[hosts.length - 1]?.shadowRoot?.querySelector('.card');
  return {hosts: hosts.length, word: card?.dataset.word || '', ipa: card?.querySelector('.card-strip .ipa')?.textContent.trim() ?? ''};
})()
"""


def serve():
    class Page(http.server.BaseHTTPRequestHandler):
        def log_message(self, *a):
            pass

        def do_GET(self):
            self.send_response(200)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.end_headers()
            self.wfile.write(PAGE)

    server = http.server.ThreadingHTTPServer(("127.0.0.1", PORT), Page)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server


def evaluate(cdp, session, expression):
    got = cdp.send("Runtime.evaluate", {"expression": expression, "awaitPromise": True,
                                        "returnByValue": True}, session=session)
    return got.get("result", {}).get("value")


def hover(cdp, session):
    """Rest the pointer on the word, from off it, and wait for its card."""
    at = evaluate(cdp, session, WORD_JS)
    for x, y in ((2, 2), (at["x"] - 2, at["y"]), (at["x"], at["y"])):
        cdp.send("Input.dispatchMouseEvent", {"type": "mouseMoved", "x": x, "y": y}, session=session)
        time.sleep(0.3)
    card = None
    for _ in range(40):
        time.sleep(0.3)
        card = evaluate(cdp, session, CARD_JS)
        if card and card["word"] == "garden" and card["ipa"]:
            break
    return card


def main():
    copy = os.path.join(tempfile.mkdtemp(prefix="phonetix-rebuilt-"), "chrome-mv3")
    shutil.copytree(harness.EXT, copy)
    harness.EXT = copy
    server = serve()
    cdp = harness.PipeCDP()
    failures = []
    try:
        cdp.send("Target.setDiscoverTargets", {"discover": True})
        ext = cdp.ensure_extension()
        target = cdp.send("Target.createTarget", {"url": f"chrome-extension://{ext}/viewbook.html"})["targetId"]
        book = cdp.send("Target.attachToTarget", {"targetId": target, "flatten": True})["sessionId"]
        time.sleep(2)
        values = {"on": True, "targetLanguage": "en", "knownLanguages": ["en"], "layer": "off"}
        evaluate(cdp, book, f"chrome.storage.local.set({json.dumps(values)})")
        evaluate(cdp, book, "chrome.runtime.sendMessage({phonetix:'getPack',data:{lang:'en'}})")
        target = cdp.send("Target.createTarget", {"url": f"http://127.0.0.1:{PORT}/"})["targetId"]
        page = cdp.send("Target.attachToTarget", {"targetId": target, "flatten": True})["sessionId"]
        cdp.send("Runtime.enable", session=page)
        time.sleep(5)
        before = hover(cdp, page)
        print(f"  before: {before}")
        if not before or before["word"] != "garden":
            failures.append(f"no card before the new build: {before}")

        # What the worker does into every open page after a reload: the content script again,
        # beside the one already there, which gives way to it.
        injected = evaluate(cdp, book, """
          chrome.tabs.query({url: ['http://*/*']}).then(tabs => Promise.all(tabs.map(tab =>
            chrome.scripting.executeScript({target: {tabId: tab.id},
              files: chrome.runtime.getManifest().content_scripts.flatMap(c => c.js)})
              .then(() => 'in', e => String(e))))).then(r => JSON.stringify(r))""")
        print(f"  the content script again: {injected}")
        time.sleep(4)
        cdp.send("Input.dispatchMouseEvent", {"type": "mouseMoved", "x": 2, "y": 2}, session=page)
        time.sleep(1)
        after = hover(cdp, page)
        print(f"  after, the same page never reloaded: {after}")
        if not after or after["word"] != "garden" or not after["ipa"]:
            failures.append(f"the page gives no card once the content script is in again: {after}")
        elif after["hosts"] != 1:
            failures.append(f"the page holds {after['hosts']} cards, the old content script's beside the new one's")

        # A new build arriving under a running worker: it reloads. Where it reloads into is the
        # browser's; a Chromium that loads the extension from the command line only because
        # the check lifted its switch for that leaves it unloaded, which still says the worker
        # asked for the reload.
        with open(os.path.join(copy, "build.txt"), "w") as f:
            f.write(f"{int(time.time() * 1000)}\n")
        reloaded = False
        for _ in range(60):
            time.sleep(1)
            try:
                now = evaluate(cdp, book, "chrome.runtime?.id ? 'alive' : 'cut off'")
            except Exception:
                now = "gone"
            if now != "alive":
                reloaded = True
                break
        print(f"  a new build.txt, and the extension reloaded: {reloaded}")
        if not reloaded:
            failures.append("the worker did not reload within a minute of a new build")
    finally:
        cdp.close()
        server.shutdown()
        shutil.rmtree(os.path.dirname(copy), ignore_errors=True)
    if failures:
        print("FAIL - " + "; ".join(failures))
        sys.exit(1)
    print("PASS - an open page keeps one working card when the content script goes in again, and a new build reloads the worker")


if __name__ == "__main__":
    main()
