#!/usr/bin/env python3
"""A word no dictionary holds, translated anyway, and marked as a machine's answer.

The cascade answers what a dictionary can and reports the rest as misses. Until the engine
existed the host dropped every one of those on the floor: a word with no entry got no meaning
at all, on a product whose whole point is that a reader is told what a word means. Taplex had
this and called it a guess; the merge lost it.

So this serves a real translation model the way the reader's own host would, points the
extension at it, and asks for a sentence with a word the fixture packs do not hold. What
matters is not only that something comes back, but that it comes back marked: a machine's
answer wearing a dictionary's authority is what the whole cascade is shaped to avoid.

The model is fetched once into PHONETIX_MODELS and reused. Without it, this says so and stops
rather than passing quietly.

  uv run scripts/proofread/translates.py
"""
import http.server
import json
import os
import subprocess
import sys
import threading
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from harness import PipeCDP, OFFLINE

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
CORE = os.path.join(ROOT, "core")
WORK = os.environ.get("PHONETIX_WORK", os.path.expanduser("~/.cache/phonetix/translates"))
MODELS = os.environ.get("PHONETIX_MODELS", os.path.expanduser("~/.cache/phonetix/models"))
PORT = int(os.environ.get("PHONETIX_PACK_PORT", "8927"))

# What the model has to be, and where it is published. Fetched rather than committed: it is
# seventeen megabytes of somebody else's weights.
BASE = "https://storage.googleapis.com/bergamot-models-sandbox/0.3.3/esen"
FILES = {
    "model": "model.esen.intgemm.alphas.bin",
    "lex": "lex.50.50.esen.s2t.bin",
    "vocab": "vocab.esen.spm",
}

# A Spanish sentence whose words the fixture packs do not hold, so nothing but the engine can
# answer it. "murciélago" is the word the other checks use for exactly this: a real word, and
# a miss.
SENTENCE = "El murciélago vuela sobre la montaña."
WORD = "murciélago"


def run(cmd, **kw):
    return subprocess.run(cmd, capture_output=True, text=True, timeout=1800, **kw)


def fetch_model():
    os.makedirs(MODELS, exist_ok=True)
    for name in FILES.values():
        path = os.path.join(MODELS, name)
        if os.path.exists(path) and os.path.getsize(path) > 1000:
            continue
        got = run(["curl", "-sL", f"{BASE}/{name}", "-o", path])
        if got.returncode != 0 or os.path.getsize(path) < 1000:
            raise SystemExit(
                f"the translation model could not be fetched ({name}). "
                f"Put it in {MODELS} or set PHONETIX_MODELS.")


# A spelling that is two words, which nothing on the page decides between: the line the engine
# translates does. With the host treating that request as a word to translate alone, such a
# word came back as the machine's reading of it, marked a guess, over the dictionary's answer.
# "llama" is an animal and a flame, the animal listed first. "banco" is one word whose senses
# are a bank and a bench, the bank first, as the published dictionary lists it.
HOMOGRAPH = [
    {"word": "llama", "pos": "noun", "lang_code": "es", "senses": [{"glosses": ["llama"]}],
     "sounds": [{"ipa": "/ˈʝa.ma/"}]},
    {"word": "llama", "pos": "noun", "lang_code": "es", "senses": [{"glosses": ["flame"]}],
     "sounds": [{"ipa": "/ˈʝa.ma/"}]},
    {"word": "banco", "pos": "noun", "lang_code": "es",
     "senses": [{"glosses": ["bank (financial institution)"]}, {"glosses": ["bench"]}],
     "sounds": [{"ipa": "/ˈbaŋ.ko/"}]},
]
BENCH = "Me senté en el banco del parque."
FLAME = "La llama del fuego es alta."
# Two more such lines as a page a reader is on, which draws first and is drawn again when the
# lines come back translated. Lines of their own: the ones above are already translated by the
# time the page opens, and would be answered without the page ever having to be drawn again.
PAGE = (
    "<!doctype html><html lang='es'><meta charset='utf-8'><body><main>"
    "<p>Nos sentamos en el banco del parque.</p>"
    "<p>La llama de la vela es pequeña.</p></main></body></html>"
).encode()


def build_packs():
    os.makedirs(WORK, exist_ok=True)
    for lang in ("es", "de"):
        source = os.path.join(CORE, "packbuild", "fixtures", f"{lang}.jsonl")
        if lang == "es":
            joined = os.path.join(WORK, "es-with-homograph.jsonl")
            with open(joined, "w") as out:
                out.write(open(source).read().rstrip("\n") + "\n")
                for entry in HOMOGRAPH:
                    out.write(json.dumps(entry, ensure_ascii=False) + "\n")
            source = joined
        got = run(["cargo", "run", "-q", "-p", "packbuild", "--", lang, source,
                   os.path.join(WORK, f"{lang}.pack")], cwd=CORE)
        if got.returncode != 0:
            raise SystemExit(f"packbuild failed for {lang}: {got.stderr[:400]}")


SERVED = []


def serve():
    """The reader's own host: the packs, and the translation models beside them."""
    registry = json.dumps([{
        "from": "es",
        "to": "en",
        "files": {key: {"name": name} for key, name in FILES.items()},
    }]).encode()

    class Handler(http.server.BaseHTTPRequestHandler):
        def log_message(self, *a):
            pass

        def do_GET(self):
            SERVED.append(self.path)
            if self.path == "/models.json":
                body, kind = registry, "application/json"
            elif self.path.startswith("/models/"):
                path = os.path.join(MODELS, os.path.basename(self.path))
                if not os.path.exists(path):
                    self.send_error(404)
                    return
                body, kind = open(path, "rb").read(), "application/octet-stream"
            elif self.path == "/lines.html":
                body, kind = PAGE, "text/html; charset=utf-8"
            elif self.path.endswith(".pack"):
                path = os.path.join(WORK, os.path.basename(self.path))
                if not os.path.exists(path):
                    self.send_error(404)
                    return
                body, kind = open(path, "rb").read(), "application/octet-stream"
            else:
                self.send_error(404)
                return
            self.send_response(200)
            self.send_header("Content-Type", kind)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

    httpd = http.server.ThreadingHTTPServer(("127.0.0.1", PORT), Handler)
    threading.Thread(target=httpd.serve_forever, daemon=True).start()


def ask(cdp, session, message, tries=1, gap=3):
    expression = (
        "chrome.runtime.sendMessage(" + json.dumps(message) + ")"
        ".then(r => JSON.stringify(r)).catch(e => JSON.stringify({failed: String(e)}))"
    )
    last = None
    for _ in range(tries):
        got = cdp.send("Runtime.evaluate", {
            "expression": expression, "awaitPromise": True, "returnByValue": True,
        }, session=session, timeout=180)
        last = got.get("result", {}).get("value")
        if last and '"failed"' not in last:
            return json.loads(last)
        time.sleep(gap)
    return json.loads(last) if last else {"failed": "no answer"}


def main():
    fetch_model()
    build_packs()
    serve()
    base = f"http://127.0.0.1:{PORT}"

    cdp = PipeCDP(extra_args=[OFFLINE])
    cdp.send("Target.setDiscoverTargets", {"discover": True})
    extid = cdp.ensure_extension()
    failures = []
    try:
        target = cdp.send("Target.createTarget",
                          {"url": f"chrome-extension://{extid}/viewbook.html"})
        session = cdp.send(
            "Target.attachToTarget", {"targetId": target["targetId"], "flatten": True},
        )["sessionId"]
        cdp.send("Runtime.enable", session=session)
        time.sleep(3)

        cdp.send("Runtime.evaluate", {
            "expression": f"chrome.storage.local.set({{packBaseUrl:'{base}',"
                          f"targetLanguage:'en',selectedLanguage:'es'}})",
            "awaitPromise": True, "returnByValue": True,
        }, session=session)

        opened = ask(cdp, session, {"phonetix": "openPack", "data": {"lang": "es"}}, tries=6)
        if opened.get("ok") != "es":
            failures.append(f"the Spanish pack did not open ({opened})")

        # The word first, on its own: the dictionary has nothing for it, which is what makes
        # the rest of this check about the engine.
        alone = ask(cdp, session, {
            "phonetix": "lookUp",
            "data": {"word": WORD, "source": "es", "target": "en"},
        })
        state = (alone.get("ok") or {}).get("state")
        meaning = (alone.get("ok") or {}).get("says") or (alone.get("ok") or {}).get("glosses")
        print(f"  the dictionary on {WORD}: {state}")
        # How it is said may come from the voice; what it means comes from no dictionary.
        if state not in ("None", "IpaOnly") or meaning:
            failures.append(
                f"{WORD} is answered by a pack ({state}), so this proves nothing about the engine")

        # The page, annotated. The first ask is answered with what the dictionaries hold, and
        # the engine is loaded, its model fetched and the word translated behind it: asked
        # again, the page is answered with the engine's word as well.
        def annotated():
            batch = ask(cdp, session, {
                "phonetix": "annotate",
                "data": {
                    "runs": [{"id": 1, "text": SENTENCE}],
                    "source": "es", "target": "en",
                    "options": {"mode": "meaning", "density": 1},
                },
            }, tries=4, gap=10)
            return (batch.get("ok") or {}).get("tokens") or [], batch

        tokens, batch = annotated()
        for _ in range(30):
            if any(t["spelling"] == WORD and t.get("gloss") for t in tokens):
                break
            time.sleep(2)
            tokens, batch = annotated()
        if not tokens:
            print(f"FAIL - nothing was annotated ({batch})")
            sys.exit(1)

        answered = [(t["spelling"], t["gloss"], t.get("provenance")) for t in tokens if t["gloss"]]
        print(f"  {len(answered)} of {len(tokens)} words carry a meaning")
        for spelling, gloss, _ in answered[:6]:
            print(f"    {spelling:14} {gloss}")

        got = next((t for t in tokens if t["spelling"] == WORD), None)
        if not got or not got.get("gloss"):
            failures.append(
                f"{WORD} came back with no meaning, so the engine filled nothing ({got})")
        else:
            # What it says. The model is a real one, so this is the word's actual translation.
            if "bat" not in got["gloss"].lower():
                failures.append(f"{WORD} was translated {got['gloss']!r}")
            # And that a reader is told a machine said it.
            kind = (got.get("provenance") or {}).get("kind")
            engine = (got.get("provenance") or {}).get("engine")
            print(f"  {WORD} -> {got['gloss']!r}, from {kind} {engine or ''}")
            if kind != "guess":
                failures.append(
                    f"a machine's answer is marked {kind!r}, not as a guess")
            if got.get("state") != "Guess":
                failures.append(f"the token's state is {got.get('state')!r}, not Guess")

        # A word the dictionary has twice over, and a word with two senses, each decided by its
        # line translated rather than by the word translated on its own. The page is drawn
        # before the lines come back, with the dictionary's first; asked again once they have,
        # it is drawn with what each line is about.
        def drawn_on(run_id, line, word):
            batch = ask(cdp, session, {
                "phonetix": "annotate",
                "data": {
                    "runs": [{"id": run_id, "text": line}],
                    "source": "es", "target": "en",
                    "options": {"mode": "meaning", "density": 1},
                },
            }, tries=4, gap=10)
            return next((t for t in (batch.get("ok") or {}).get("tokens") or []
                         if t["spelling"] == word), None) or {}

        for run_id, line, word, meant in ((2, BENCH, "banco", "bench"),
                                          (3, FLAME, "llama", "flame")):
            first = drawn_on(run_id, line, word)
            got = first
            for _ in range(15):
                if got.get("gloss") == meant and got.get("state") != "Homograph":
                    break
                time.sleep(2)
                got = drawn_on(run_id, line, word)
            kind = (got.get("provenance") or {}).get("kind")
            print(f"  {word} in {line!r}: first {first.get('gloss')!r}, then {got.get('gloss')!r} "
                  f"({got.get('state')}, from {kind})")
            if got.get("gloss") != meant:
                failures.append(f"{word} on {line!r} is drawn {got.get('gloss')!r}, not {meant!r}")
            if kind != "dictionary":
                failures.append(f"{word}, which the dictionary holds, is answered by {kind!r}")
            if got.get("state") == "Homograph":
                failures.append(f"the translated line decided nothing about {word}")

        # The card a reader opens on a line the engine has not read yet: up with what the
        # dictionary says at once, rather than waiting on the translator a second or more, and
        # asked again for what the translated line decides.
        fresh = "Vimos la llama del fuego en la noche."
        card = {"word": "llama", "source": "es", "target": "en", "line": fresh}
        began = time.monotonic()
        quick = ask(cdp, session, {"phonetix": "lookUp", "data": {**card, "quick": True}})
        took = time.monotonic() - began
        began = time.monotonic()
        full = ask(cdp, session, {"phonetix": "lookUp", "data": card})
        waited = time.monotonic() - began
        first = ((quick.get("ok") or {}).get("says") or [""])[0]
        then = ((full.get("ok") or {}).get("says") or [""])[0]
        print(f"  the card on llama, a new line: {first!r} in {took * 1000:.0f} ms, "
              f"then {then!r} in {waited * 1000:.0f} ms")
        if took > 0.4:
            failures.append(f"a card on a line not yet translated waited {took:.2f}s")
        if then != "flame":
            failures.append(f"the card asked again on {fresh!r} says {then!r}, not 'flame'")

        # And on the card a reader opens on that word: what the engine makes of it, asked once
        # the card is up, the way the page asks it.
        guess = ask(cdp, session, {
            "phonetix": "guess",
            "data": {"word": WORD, "source": "es", "target": "en"},
        }, tries=10, gap=3)
        print(f"  the card's guess at {WORD}: {guess.get('ok')!r}")
        if "bat" not in (guess.get("ok") or "").lower():
            failures.append(f"the card's guess at {WORD} is {guess}")

        # Several words at once, which is a gesture of its own and only an engine can answer.
        # Asked of the host the way the page asks it after a drag.
        said = ask(cdp, session, {
            "phonetix": "phrase",
            "data": {"text": "El murciélago vuela sobre la montaña",
                     "source": "es", "target": "en"},
        }, tries=3, gap=6)
        clause = said.get("ok") or {}
        print(f"  the phrase: {clause.get('says')} ({clause.get('state')})")
        if clause.get("state") != "Phrase":
            failures.append(f"a selection came back as {clause.get('state')!r}, not a phrase")
        if not (clause.get("says") or []):
            failures.append("a selection came back with no translation at all")
        elif "bat" not in clause["says"][0].lower():
            failures.append(f"the phrase was translated {clause['says'][0]!r}")
        if (clause.get("provenance") or {}).get("kind") != "guess":
            failures.append("a phrase is not marked as a machine's answer")
        # How it is said, word after word, as the card for a word says it.
        print(f"  the phrase said: {clause.get('ipa')}")
        if not clause.get("ipa"):
            failures.append("a phrase does not say how it is said, as a word's card does")

        # And pointed at on a page, the moment it is drawn, while the engine is still reading
        # its lines: the card is up at once, and says what the line decides once it has.
        cdp.send("Runtime.evaluate", {
            "expression": "chrome.storage.local.set({on:true,layer:'sound',density:1})",
            "awaitPromise": True, "returnByValue": True,
        }, session=session)
        tab = cdp.send("Target.createTarget", {"url": f"{base}/lines.html"})
        page = cdp.send(
            "Target.attachToTarget", {"targetId": tab["targetId"], "flatten": True},
        )["sessionId"]
        cdp.send("Runtime.enable", session=page)

        def on_page(expression):
            got = cdp.send("Runtime.evaluate", {
                "expression": expression, "returnByValue": True,
            }, session=page)
            return got.get("result", {}).get("value")

        where = None
        for _ in range(40):
            where = on_page("""(() => {
              if (!document.querySelector('.px-w')) return null;
              const words = [...document.querySelectorAll('.px-w')];
              const word = words.find(w => /llama/.test(w.textContent));
              if (!word) return null;
              const r = word.getBoundingClientRect();
              return {x: r.left + r.width / 2, y: r.top + r.height / 2};
            })()""")
            if where:
                break
            time.sleep(0.25)
        seen = []
        if not where:
            failures.append("llama was never drawn on the page: " + str(on_page(
                "document.querySelectorAll('.px-w').length + ' ' + document.body.innerHTML.slice(0, 300)")))
        else:
            for step in (0, 1):
                cdp.send("Input.dispatchMouseEvent", {
                    "type": "mouseMoved", "x": where["x"] + step, "y": where["y"],
                }, session=page)
            began = time.monotonic()
            while time.monotonic() - began < 5:
                text = on_page("""(() => {
                  const host = document.getElementById('phonetix-card-host');
                  const card = host && host.shadowRoot && host.shadowRoot.querySelector('.card');
                  return card ? card.textContent.replace(/\\s+/g, ' ').trim() : '';
                })()""")
                if text and (not seen or seen[-1][1] != text):
                    seen.append((time.monotonic() - began, text))
                time.sleep(0.03)
            for at, text in seen:
                print(f"  the card on llama at {at * 1000:.0f} ms: {text[:70]!r}")
            if not seen:
                failures.append("no card opened on llama on the page")
            else:
                if seen[0][0] > 0.6:
                    failures.append(f"the card on llama took {seen[0][0]:.2f}s to open")
                if "flame" not in seen[-1][1]:
                    failures.append(f"the card on llama ended as {seen[-1][1]!r}, without flame")

        # The models came from the reader's own host and nowhere else.
        asked = [p for p in SERVED if p.startswith("/models")]
        print(f"  asked of the host: {sorted(set(asked))}")
        if not asked:
            failures.append("no model was fetched from the host at all")
    finally:
        cdp.close()

    if failures:
        print("\nFAIL")
        for line in failures:
            print(f"  {line}")
        sys.exit(1)
    print("\nPASS - a word no dictionary holds is translated, and marked as a guess")


if __name__ == "__main__":
    main()
