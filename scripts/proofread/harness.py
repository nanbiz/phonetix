#!/usr/bin/env python3
"""
Proofreading harness: drive the built chrome-mv3 extension over real pages and
extract every rendered IPA span + a screenshot, for structured analysis.

NixOS notes: Playwright's pip binaries break (libstdc++), and a chromium
--remote-debugging-*port* gets killed by the sandbox. So this speaks CDP over
--remote-debugging-*pipe* (fd 3/4, no listening socket) to the nix chromium.

Run (needs sandbox disabled for chromium + pure-python websocket not required):
  uv run python scripts/proofread/harness.py --corpus scripts/proofread/corpus.txt
"""
import argparse, base64, json, os, shutil, subprocess, sys, tempfile, time

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
EXT = os.path.join(ROOT, ".output", "chrome-mv3")
OUT = os.path.join(ROOT, "scripts", "proofread", "out")

# Every check's throwaway profiles and servers live on disk under the repository, not in /tmp,
# which on these machines is memory: a browser profile is hundreds of megabytes, and a check
# killed before its own cleanup ran left it there until the memory was full. What a killed run
# left is cleared by the next one, once it is a day old and so no longer any running check's.
SCRATCH = os.path.join(ROOT, ".cache", "scratch")
os.makedirs(SCRATCH, exist_ok=True)
for _left in os.listdir(SCRATCH):
    _path = os.path.join(SCRATCH, _left)
    if time.time() - os.path.getmtime(_path) > 86400:
        shutil.rmtree(_path, ignore_errors=True)
tempfile.tempdir = SCRATCH

EXTRACT_JS = r"""
(() => {
  const spans = Array.from(document.querySelectorAll('.phonetix')).map(s => ({
    o: s.dataset.original || '',
    ipa: (s.querySelector('.px-ipa')?.textContent) || '',
    lang: s.dataset.lang || '',
    src: s.dataset.src || '',
  }));
  return { url: location.href, htmlLang: document.documentElement.lang || '',
           title: document.title, spanCount: spans.length, spans: spans.slice(0, 2500) };
})()
"""


# The published release made unreachable, for a check that serves its own dictionaries: the
# extension falls back to the release for a pack its own host refuses or lacks, and a real
# download arriving mid-check changes what the check is looking at.
OFFLINE = ("--host-resolver-rules=MAP github.com ~NOTFOUND, MAP *.github.com ~NOTFOUND, "
           "MAP *.githubusercontent.com ~NOTFOUND")


class QuietAudio:
    """A PulseAudio server of the check's own whose one output goes nowhere.

    Firefox plays a card's word through whatever server it finds, which was the reader's: a
    check that pressed play said the word through their speakers. Firefox given this one plays
    for real - the tab still marks itself as making sound, which a check reads - and nothing is
    heard. Started without the desktop's session bus, display or runtime directory, so nothing
    of the reader's audio is touched: given the display, it found the desktop's bus through X11
    and quit, the desktop's own sound server holding the name it asks for."""

    def __init__(self):
        self.where = tempfile.mkdtemp(prefix="phonetix-quiet-")
        socket_path = os.path.join(self.where, "pulse.sock")
        config = os.path.join(self.where, "default.pa")
        with open(config, "w") as f:
            f.write(f"load-module module-native-protocol-unix socket={socket_path} auth-anonymous=1\n"
                    "load-module module-null-sink sink_name=quiet\nset-default-sink quiet\n")
        env = {k: v for k, v in os.environ.items()
               if k not in ("PULSE_SERVER", "DBUS_SESSION_BUS_ADDRESS", "DISPLAY",
                            "WAYLAND_DISPLAY")}
        env["XDG_RUNTIME_DIR"] = self.where
        env["HOME"] = self.where
        server = ["pulseaudio"] if shutil.which("pulseaudio") else \
            ["nix", "shell", "nixpkgs#pulseaudio", "-c", "pulseaudio"]
        self.server = subprocess.Popen(
            server + ["-n", "--daemonize=no", "--exit-idle-time=-1", "--disallow-exit",
                      "-F", config, "--use-pid-file=no"],
            env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        for _ in range(300):
            if os.path.exists(socket_path):
                break
            time.sleep(0.1)
        else:
            raise SystemExit("the check's own audio server did not start")
        self.address = f"unix:{socket_path}"

    def env(self, base=None):
        """An environment that plays into this server."""
        env = dict(os.environ if base is None else base)
        env["PULSE_SERVER"] = self.address
        return env

    def close(self):
        self.server.terminate()
        try:
            self.server.wait(timeout=10)
        except subprocess.TimeoutExpired:
            self.server.kill()
        shutil.rmtree(self.where, ignore_errors=True)


class PipeCDP:
    """Minimal CDP client over chromium --remote-debugging-pipe (fd 3 read, 4 write)."""

    def __init__(self, extra_args=None, headless=True, profile=None):
        self.tc_r, self.tc_w = os.pipe()   # parent -> chrome (chrome fd 3)
        self.fc_r, self.fc_w = os.pipe()   # chrome -> parent (chrome fd 4)
        for fd in (self.tc_r, self.fc_w):
            os.set_inheritable(fd, True)
        # A profile of its own, thrown away afterwards. Without one every check ran in the
        # browser's default profile and inherited whatever the last one left in extension
        # storage - and the last thing the settings check does is switch the extension off
        # for the site, so the next run started with it off and saw a page with nothing on
        # it. It also means these checks never touch a profile the user has open.
        # Or one a check keeps across two runs of the browser, which is how a check sees what a
        # reader's browser holds after a restart; that one is the check's to remove.
        self.kept = profile is not None
        self.profile = profile or tempfile.mkdtemp(prefix="phonetix-chrome-")
        args = [
            os.environ.get("PHONETIX_CHROMIUM", "chromium"),
            # Headful only where a check presses real keys: the browser's own shortcuts reach
            # an extension only through a window, and then under a display of the check's own.
            *(["--headless=new"] if headless else ["--ozone-platform=x11"]),
            "--no-sandbox", "--disable-gpu",
            # Nothing a check plays reaches the reader's sound server: the card says its word
            # aloud, and a check that pressed play spoke through their speakers. The page still
            # plays, into a sink that goes nowhere, which is what the checks ask about.
            "--disable-audio-output", "--mute-audio",
            "--disable-dev-shm-usage", "--remote-debugging-pipe",
            f"--user-data-dir={self.profile}",
            "--no-first-run", "--no-default-browser-check",
            "--window-size=1280,2000", "--force-device-scale-factor=1",
            # Recent Chrome ignores --load-extension unless this kill switch is off.
            "--disable-features=DisableLoadExtensionCommandLineSwitch",
            f"--load-extension={EXT}", f"--disable-extensions-except={EXT}",
        ] + (extra_args or []) + ["about:blank"]
        # A window goes on the display the check made for itself and nowhere else: a Wayland
        # socket inherited from the desktop is preferred over DISPLAY and puts it on the user's
        # screen.
        env = dict(os.environ)
        if not headless:
            env.pop("WAYLAND_DISPLAY", None)
        self.proc = subprocess.Popen(
            args, close_fds=False, preexec_fn=self._dup, env=env,
            stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        os.close(self.tc_r); os.close(self.fc_w)
        self.buf = b""
        self._id = 0
        self.events: list = []   # CDP events seen while waiting for replies
        self.keep: set = set()   # further event methods a check wants kept among them

    def _dup(self):
        os.dup2(self.tc_r, 3)
        os.dup2(self.fc_w, 4)
        os.set_inheritable(3, True)
        os.set_inheritable(4, True)

    def _send_raw(self, obj):
        os.write(self.tc_w, json.dumps(obj).encode() + b"\0")

    def send(self, method, params=None, session=None, timeout=30):
        # An extension page is isolated (its manifest sets COOP and COEP), and a tab committing
        # one moves to a process of its own: asked straight after attaching, it has no context
        # to evaluate in for a moment. Asked again until it has, for as long as a page takes.
        if method == "Runtime.evaluate":
            for _ in range(50):
                try:
                    return self._send(method, params, session, timeout)
                except RuntimeError as e:
                    if "Cannot find default execution context" not in str(e):
                        raise
                    time.sleep(0.1)
        return self._send(method, params, session, timeout)

    def _send(self, method, params=None, session=None, timeout=30):
        self._id += 1
        mid = self._id
        msg = {"id": mid, "method": method, "params": params or {}}
        if session:
            msg["sessionId"] = session
        self._send_raw(msg)
        deadline = time.time() + timeout
        while time.time() < deadline:
            while b"\0" not in self.buf:
                chunk = os.read(self.fc_r, 1 << 20)
                if not chunk:
                    raise RuntimeError("cdp pipe closed")
                self.buf += chunk
            raw, self.buf = self.buf.split(b"\0", 1)
            m = json.loads(raw)
            if m.get("id") == mid:
                if "error" in m:
                    raise RuntimeError(f"{method}: {m['error']}")
                return m.get("result", {})
            if m.get("method") in ("Runtime.consoleAPICalled", "Runtime.exceptionThrown",
                                   "Log.entryAdded", "Target.targetCreated") \
                    or m.get("method") in self.keep \
                    or str(m.get("method", "")).startswith("WebAudio."):
                self.events.append(m)
                del self.events[:-200]
        raise TimeoutError(method)

    def ensure_extension(self) -> str:
        """Make sure our extension is actually loaded, and return its id.

        Chrome ships component extensions of its own (Google Hangouts has a
        background page), so a target is ours only if it runs the background
        script named in our built manifest. Taking the first chrome-extension://
        target would hand back Chrome's and let every assertion run against a
        browser without Phonetix.

        `--load-extension` is being removed from Chrome, so fall back to the CDP
        Extensions domain. Raises if it could not be loaded — a suite that runs
        against a browser with no extension would pass vacuously.
        """
        try:
            ver = self.send("Browser.getVersion").get("product", "?")
        except Exception:
            ver = "?"

        with open(os.path.join(EXT, "manifest.json")) as f:
            manifest = json.load(f)
        script = (manifest.get("background") or {}).get("service_worker")
        if not script:
            raise RuntimeError("built manifest declares no background service worker")
        suffix = "/" + script.lstrip("/")

        def find():
            for t in self.send("Target.getTargets")["targetInfos"]:
                url = t["url"]
                if url.startswith("chrome-extension://") and url.split("?")[0].endswith(suffix):
                    return url.split("/")[2]
            return None

        for _ in range(15):
            extid = find()
            if extid:
                self.how = f"--load-extension ({ver})"
                return extid
            time.sleep(1)
        try:
            self.send("Extensions.loadUnpacked", {"path": EXT})
        except Exception as e:
            raise RuntimeError(f"extension not loaded; Extensions.loadUnpacked failed on {ver}: {e}")
        for _ in range(15):
            extid = find()
            if extid:
                self.how = f"Extensions.loadUnpacked ({ver})"
                return extid
            time.sleep(1)
        raise RuntimeError(f"{manifest.get('name')} did not load on {ver}")

    def close(self):
        try:
            self.proc.terminate(); self.proc.wait(timeout=5)
        except Exception:
            self.proc.kill()
        if not getattr(self, "kept", False):
            shutil.rmtree(getattr(self, "profile", ""), ignore_errors=True)


def visit(cdp, url, settle=8.0, shot=True):
    tgt = cdp.send("Target.createTarget", {"url": "about:blank"})["targetId"]
    sess = cdp.send("Target.attachToTarget", {"targetId": tgt, "flatten": True})["sessionId"]
    cdp.send("Page.enable", session=sess)
    cdp.send("Runtime.enable", session=sess)
    out = {"url": url}
    try:
        cdp.send("Page.navigate", {"url": url}, session=sess, timeout=45)
    except Exception as e:
        out["error"] = f"navigate: {e}"
        cdp.send("Target.closeTarget", {"targetId": tgt})
        return out
    time.sleep(settle)
    data = None
    for _ in range(10):
        try:
            r = cdp.send("Runtime.evaluate",
                         {"expression": EXTRACT_JS, "returnByValue": True, "awaitPromise": True},
                         session=sess, timeout=30)
            data = r.get("result", {}).get("value")
            if data and data.get("spanCount", 0) > 0:
                break
        except Exception as e:
            data = {"url": url, "error": f"evaluate: {e}"}
        time.sleep(1.5)
    if data:
        out.update(data)
    if shot and not out.get("error"):
        try:
            img = cdp.send("Page.captureScreenshot", {"format": "png", "captureBeyondViewport": True},
                           session=sess, timeout=30)["data"]
            safe = url.split("://")[-1].replace("/", "_")[:80]
            with open(os.path.join(OUT, f"{safe}.png"), "wb") as f:
                f.write(base64.b64decode(img))
        except Exception:
            pass
    cdp.send("Target.closeTarget", {"targetId": tgt})
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("urls", nargs="*")
    ap.add_argument("--corpus")
    ap.add_argument("--settle", type=float, default=8.0)
    ap.add_argument("--out", default="results.jsonl")
    ap.add_argument("--no-shots", action="store_true")
    ap.add_argument("--resume", action="store_true")
    args = ap.parse_args()

    urls = list(args.urls)
    if args.corpus:
        with open(args.corpus) as f:
            urls += [l.strip() for l in f if l.strip() and not l.startswith("#")]
    if not urls:
        print("no urls"); sys.exit(1)

    os.makedirs(OUT, exist_ok=True)
    path = os.path.join(OUT, args.out)
    # Skip URLs already captured (resume across foreground batches).
    done = set()
    if os.path.exists(path) and args.resume:
        for l in open(path):
            try: done.add(json.loads(l)["url"])
            except Exception: pass
    fout = open(path, "a" if args.resume else "w", buffering=1)
    cdp = PipeCDP()
    cdp.send("Target.setDiscoverTargets", {"discover": True})
    n = 0
    try:
        for i, url in enumerate(urls, 1):
            if url in done:
                print(f"[{i}/{len(urls)}] skip (done)  {url}", flush=True)
                continue
            t0 = time.time()
            try:
                r = visit(cdp, url, settle=args.settle, shot=not args.no_shots)
            except Exception as e:
                r = {"url": url, "error": str(e)}
            fout.write(json.dumps(r, ensure_ascii=False) + "\n")  # stream: survives timeout
            n += 1
            print(f"[{i}/{len(urls)}] spans={r.get('spanCount',0):4d} "
                  f"lang={r.get('htmlLang','?'):5s} {int(time.time()-t0)}s  {url}  {r.get('error','')}",
                  flush=True)
    finally:
        cdp.close()
        fout.close()
    print(f"\nappended {n} pages to {path}")


if __name__ == "__main__":
    main()
