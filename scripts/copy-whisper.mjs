// The speech engine's own files, put where the extension can load them at runtime.
//
// The same arrangement as the voice and the translator: the library and the WebAssembly runtime
// it runs the model in are loaded from the extension's own files rather than bundled, so the
// build stays readable and each file is one a reviewer can identify as the package's own. The model itself is not
// here: it is fetched the first time a reader speaks to the panel.
import fs from "node:fs";
import path from "node:path";

const library = path.join(process.cwd(), "node_modules", "@huggingface", "transformers");
// The runtime the library was built against, wherever the package manager put it.
const runtime = path.join(fs.realpathSync(library), "..", "..", "onnxruntime-web", "dist");
const dest = path.join(process.cwd(), "public", "whisper");

fs.mkdirSync(dest, { recursive: true });
// The library as one file with its runtime's JavaScript inside it, unminified. Its fallback
// for where the runtime's files are is a CDN, which the Chrome Web Store refuses as remotely
// hosted code even though the extension always names its own copies; the fallback is made the
// folder the library itself is loaded from, which holds those copies. A library whose fallback
// reads differently stops the build rather than ship the CDN again.
const cdn = "`https://cdn.jsdelivr.net/npm/onnxruntime-web@${ONNX_ENV.versions.web}/dist/`";
const source = fs.readFileSync(path.join(library, "dist", "transformers.js"), "utf8");
if (!source.includes(cdn)) {
  throw new Error("transformers.js no longer names its runtime's CDN the way copy-whisper.mjs replaces it");
}
const own = source.replaceAll(cdn, 'new URL("./", import.meta.url).href');
for (const remote of ["cdn.jsdelivr.net", "unpkg.com", "cdnjs.cloudflare.com"]) {
  if (own.includes(remote)) throw new Error(`transformers.js still names ${remote}`);
}
fs.writeFileSync(path.join(dest, "transformers.js"), own);
// The plain WebAssembly build: the model runs on the processor, which every browser has.
for (const file of ["ort-wasm-simd-threaded.mjs", "ort-wasm-simd-threaded.wasm"]) {
  fs.copyFileSync(path.join(runtime, file), path.join(dest, file));
}

console.log("Copied the speech engine to public/whisper/");
