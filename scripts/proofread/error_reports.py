"""What the extension reports when it fails, and that a report carries nothing of the reader's.

PRIVACY.md promises that an error report holds the error, where in Phonetix's own code it
happened, the version and the browser, and no page address, no page text, no word and no
identifier. This makes the extension fail three ways a reader's can, in the built extension in a
real browser, and reads every report on its way out:

  - the host throws and nothing catches it,
  - a page hands the host a failure whose message and stack name the page and a word on it,
  - the dictionary host cannot be reached, the trouble the settings view shows.

Each must arrive as a report, and no report may hold the page's address, its words, the
extension's install id, a user, a request or breadcrumbs.

Reports are caught before they leave (CDP's Fetch domain on the service worker) and answered
here. PHONETIX_REPORT_SEND=1 lets them go on to the address built in, for one real event in the
tracker. The build needs an address: WXT_REPORT_DSN at build time.

  uv run scripts/proofread/error_reports.py
"""

import http.server
import json
import os
import sys
import threading
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from harness import PipeCDP, OFFLINE

PORT = 8791
SECRET = "Zauberwortgeheim"
PAGE = f"http://127.0.0.1:{PORT}/private-reading"
SEND = os.environ.get("PHONETIX_REPORT_SEND") == "1"


class Page(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        body = f"<!doctype html><html lang=de><body><p>Das {SECRET} steht hier.</p></body></html>"
        self.send_response(200)
        self.send_header("Content-Type", "text/html; charset=utf-8")
        self.end_headers()
        self.wfile.write(body.encode())

    def log_message(self, *args):
        pass


def evaluate(cdp, session, expression):
    got = cdp.send("Runtime.evaluate", {
        "expression": expression, "awaitPromise": True, "returnByValue": True,
    }, session=session)
    if "exceptionDetails" in got:
        raise RuntimeError(f"{expression[:60]}: {got['exceptionDetails']}")
    return got.get("result", {}).get("value")


def envelopes(cdp, worker, until, want):
    """Every report the worker sends until [want] arrived or [until] passed, answered here."""
    seen = []
    while time.time() < until and len(seen) < want:
        cdp.send("Runtime.evaluate", {"expression": "1"}, session=worker)
        for event in [e for e in cdp.events if e.get("method") == "Fetch.requestPaused"]:
            cdp.events.remove(event)
            params = event["params"]
            seen.append(params["request"].get("postData", ""))
            if SEND:
                cdp.send("Fetch.continueRequest", {"requestId": params["requestId"]},
                         session=event.get("sessionId"))
            else:
                cdp.send("Fetch.fulfillRequest", {
                    "requestId": params["requestId"], "responseCode": 200,
                    "responseHeaders": [{"name": "Content-Type", "value": "application/json"}],
                    "body": "e30=",
                }, session=event.get("sessionId"))
        time.sleep(0.2)
    return seen


def main():
    server = http.server.ThreadingHTTPServer(("127.0.0.1", PORT), Page)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    cdp = PipeCDP(extra_args=[OFFLINE])
    cdp.keep.add("Fetch.requestPaused")
    failures = []
    try:
        cdp.send("Target.setDiscoverTargets", {"discover": True})
        extid = cdp.ensure_extension()
        target = next(
            t for t in cdp.send("Target.getTargets")["targetInfos"]
            if t["type"] == "service_worker" and t["url"].startswith(f"chrome-extension://{extid}/"))
        worker = cdp.send("Target.attachToTarget",
                          {"targetId": target["targetId"], "flatten": True})["sessionId"]
        cdp.send("Fetch.enable", {"patterns": [{"urlPattern": "*/envelope/*"},
                                               {"urlPattern": "*/store/*"}]}, session=worker)

        # The page, read: a tab on it with the extension's content script.
        cdp.send("Target.createTarget", {"url": PAGE})
        # An extension page to ask the host from, as the settings view does.
        tab = cdp.send("Target.createTarget", {"url": f"chrome-extension://{extid}/popup.html"})
        settings = cdp.send("Target.attachToTarget",
                            {"targetId": tab["targetId"], "flatten": True})["sessionId"]
        time.sleep(2)

        # 1. The host throws, and nothing catches it.
        evaluate(cdp, worker, f"setTimeout(() => {{ throw new Error("
                              f"\"no entry for '{SECRET}' on {PAGE}\") }}, 0); 1")
        # 2. A page hands the host what failed on it.
        evaluate(cdp, settings, "chrome.runtime.sendMessage({phonetix: 'report', data: {"
                                f"name: 'TypeError', message: \"cannot draw '{SECRET}' at {PAGE}\", "
                                f"stack: 'TypeError: x\\n    at draw ({PAGE}:3:7)\\n    at "
                                f"chrome-extension://{extid}/content-scripts/content.js:10:2', "
                                "part: 'page', what: 'drawing'}}).then(() => 1)")
        # 3. The dictionary host cannot be reached.
        evaluate(cdp, settings, "chrome.storage.local.set({packBaseUrl: 'http://127.0.0.1:9'})"
                                ".then(() => chrome.runtime.sendMessage({phonetix: 'packs', data: {}}))"
                                ".then(() => 1, () => 1)")

        sent = envelopes(cdp, worker, time.time() + 20, 3)
        print(f"  {len(sent)} reports sent{' on to the tracker' if SEND else ''}")
        events = []
        for raw in sent:
            for line in raw.splitlines():
                try:
                    item = json.loads(line)
                except ValueError:
                    continue
                if "exception" in item or "message" in item:
                    events.append((item, line))
        parts = sorted((e.get("tags") or {}).get("part", "?") + ":" + (e.get("tags") or {}).get("what", "")
                       for e, _ in events)
        print(f"  reported: {parts}")
        if not any(p.startswith("host:") and p != "host:the dictionary host" for p in parts):
            failures.append("the host's uncaught error was not reported")
        if "page:drawing" not in parts:
            failures.append("the page's failure was not reported")
        if "host:the dictionary host" not in parts:
            failures.append("the unreachable dictionary host was not reported")
        for raw in sent:
            for leak in (SECRET, f"127.0.0.1:{PORT}", "private-reading", extid, "127.0.0.1:9"):
                if leak in raw:
                    failures.append(f"a report carries {leak!r}")
        for event, _ in events:
            for key in ("user", "request", "breadcrumbs", "extra", "server_name"):
                if event.get(key):
                    failures.append(f"a report carries {key}: {str(event[key])[:80]}")
    finally:
        cdp.close()
        server.shutdown()
    for failure in failures:
        print(f"FAIL {failure}")
    print("error reports: " + ("FAIL" if failures else "ok"))
    sys.exit(1 if failures else 0)


if __name__ == "__main__":
    main()
