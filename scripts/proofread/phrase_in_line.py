#!/usr/bin/env python3
"""An expression the dictionary holds is the card's answer only where the translated line says it.

Words around the one asked about can be one entry of the dictionary - "a través de" is
"through", "you're right" is "tener razón" - and as often they are not meant together: "del
brazo" is arm in arm, and "debajo del brazo" is under the arm. The card takes the expression
where the line translated says what it means, in any of its words' forms ("Tienes razón" says
"tener razón"), and the word alone where the line says something else.

Asked of the built extension's host in a headless Chrome, with the published dictionaries.

  pnpm build && uv run python scripts/proofread/phrase_in_line.py
"""
import json
import os
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from harness import PipeCDP  # noqa: E402
from on_a_page import evaluate  # noqa: E402

# (source, target, line, word, the word's place in the line, the line translated, the expression
# it is part of where the line says it, or None where the word is meant alone)
CASES = [
    ("en", "es", "You're right, that is a hack.", "right", 1, "Tienes razón, eso es un truco.", "tener razón"),
    ("en", "es", "You're right.", "right", 1, "Usted tiene razón.", "tener razón"),
    ("es", "en", "Miró a través de la ventana.", "través", 2, "He looked through the window.", "through"),
    ("es", "en", "Llevaba el libro debajo del brazo.", "brazo", 5, "He carried the book under his arm.", None),
    ("es", "en", "Compré un libro de color rojo.", "color", 4, "I bought a red book.", None),
    ("es", "en", "Es la foto de una ciudad.", "una", 4, "It is the photo of a city.", None),
]

ASK = """chrome.runtime.sendMessage({phonetix: 'lookUp', data: {word: %s, source: %s, target: %s,
  accent: '', before: '', drawn: %s, line: %s, at: %d, describe: false, quick: true}})
  .then(r => { const a = r.ok || r; return JSON.stringify({span: a.span || null, says: a.says, pos: a.pos}); })"""


def main():
    cdp = PipeCDP()
    failures = []
    try:
        cdp.send("Target.setDiscoverTargets", {"discover": True})
        ext = cdp.ensure_extension()
        target = cdp.send("Target.createTarget", {"url": f"chrome-extension://{ext}/viewbook.html"})["targetId"]
        book = cdp.send("Target.attachToTarget", {"targetId": target, "flatten": True})["sessionId"]
        cdp.send("Runtime.enable", session=book)
        time.sleep(2)
        if os.environ.get("PHONETIX_PACKS"):
            evaluate(cdp, book, f"chrome.storage.local.set({{packBaseUrl: {json.dumps(os.environ['PHONETIX_PACKS'])}}})")
        for lang in ("en", "es"):
            evaluate(cdp, book, f"chrome.runtime.sendMessage({{phonetix:'getPack',data:{{lang:'{lang}'}}}})")
        for source, into, line, word, at, said, phrase in CASES:
            got = json.loads(evaluate(cdp, book, ASK % (json.dumps(word), json.dumps(source), json.dumps(into),
                                                        json.dumps(said), json.dumps(line), at)) or "{}")
            print(f"  {word!r} in {line!r}: {got}")
            whole = got.get("span") is not None
            if phrase and (not whole or phrase not in (got.get("says") or [""])[0]):
                failures.append(f"{word!r} in {line!r} is not the expression {phrase!r} the line says: {got}")
            if not phrase and whole:
                failures.append(f"{word!r} in {line!r} was read as an expression the line does not say: {got}")
    finally:
        cdp.close()
    if failures:
        print("FAIL - " + "; ".join(failures))
        sys.exit(1)
    print("PASS - an expression is the answer where the translated line says it, the word alone where not")


if __name__ == "__main__":
    main()
