#!/usr/bin/env node
// Build a release here and put it on GitHub.
//
// A runner is for a machine that has none of this installed. This one has all of it, and a
// release is the only thing the workflow was really needed for, so the artifacts are built
// where the code is and uploaded to the release that holds them.
//
//   node scripts/release.mjs 0.39.0            build it, tag it, upload it
//   node scripts/release.mjs 0.39.0 --dry      build it and stop, nothing tagged or pushed
//   node scripts/release.mjs 0.39.0 --checked  skip the checks, for when they have just run on
//                                              this same tree and nothing has changed since
//
// The Firefox add-on is signed by Mozilla, which needs MOZ_API_KEY and MOZ_API_SECRET in the
// environment or in ~/.config/phonetix/amo.env; without them the xpi goes up unsigned.
//
// The Chrome build also goes up as a CRX, signed with ~/.config/phonetix/crx.pem (or the key in
// CRX_KEY): a browser that installs extensions from outside the store, such as Helium with
// "Handling of extension MIME type requests" set to always prompt, installs it on opening. It
// names the latest release's updates.xml as where it updates from, and this release carries
// that file, offering its own CRX; the store's zip names no such address, which the store
// refuses. Without a key the release has no CRX.
//
// Error reports go to the public address in ~/.local/state/glitchtip/dsn/phonetix-public (or
// WXT_REPORT_DSN), built
// into every browser's zip; without it the release reports nothing and says so here.
//
// This creates the release with GitHub's own generated notes and prints the URL to edit them.
import { execFileSync } from 'node:child_process';
import { cpSync, existsSync, mkdtempSync, readFileSync, readdirSync, renameSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { createHash, createPublicKey } from 'node:crypto';
import { homedir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
process.chdir(root);

const [version, flag = ''] = process.argv.slice(2);
if (!version) {
  console.error('usage: node scripts/release.mjs <version> [--dry|--checked]');
  process.exit(2);
}
const tag = `v${version}`;
const repo = 'nanbiz/phonetix';
const config = join(process.env.XDG_CONFIG_HOME || join(homedir(), '.config'), 'phonetix');

/** Run a command with its output on this terminal. */
const run = (command, args, options = {}) => execFileSync(command, args, { stdio: 'inherit', ...options });
/** Run a command and give back what it printed. */
const read = (command, args, options = {}) => execFileSync(command, args, { encoding: 'utf8', ...options }).trim();
const step = (what) => console.log(`== ${what}`);

if (read('git', ['status', '--porcelain'])) {
  console.error('the tree is not clean; commit or stash first');
  process.exit(1);
}

const dsnFile = join(homedir(), '.local/state/glitchtip/dsn/phonetix-public');
if (!process.env.WXT_REPORT_DSN && existsSync(dsnFile)) {
  process.env.WXT_REPORT_DSN = readFileSync(dsnFile, 'utf8').trim();
}
if (!process.env.WXT_REPORT_DSN) {
  console.warn(`== no error report address (${dsnFile}): this release reports no failures`);
} else {
  // The address is used once before it is built in: a client report (an envelope that counts
  // nothing and opens no issue) must be taken, or every copy of this release would report
  // into nothing.
  const dsn = new URL(process.env.WXT_REPORT_DSN);
  const project = dsn.pathname.replace(/^\//, '');
  const envelope = `${JSON.stringify({ dsn: dsn.href, sent_at: new Date().toISOString() })}\n`
    + `${JSON.stringify({ type: 'client_report' })}\n`
    + `${JSON.stringify({ timestamp: Date.now() / 1000, discarded_events: [] })}\n`;
  const taken = await fetch(`${dsn.protocol}//${dsn.host}/api/${project}/envelope/`, {
    method: 'POST',
    headers: {
      'Content-Type': 'application/x-sentry-envelope',
      'X-Sentry-Auth': `Sentry sentry_version=7, sentry_key=${dsn.username}, sentry_client=phonetix-release`,
    },
    body: envelope,
  }).then((r) => r.status, (e) => String(e));
  if (taken !== 200) {
    console.error(`the error report address ${dsn.host} does not take reports (${taken})`);
    process.exit(1);
  }
  step(`error reports go to ${dsn.host}`);
}

if (flag === '--checked') {
  step('the checks were run separately');
} else {
  step('the checks');
  run('scripts/ci.sh');
}

step('the version');
const pkg = JSON.parse(readFileSync('package.json', 'utf8'));
writeFileSync('package.json', `${JSON.stringify({ ...pkg, version }, null, 2)}\n`);

step('building');
// The Chrome Web Store's own zip first, built without what only a copy from outside the store
// uses, and put aside; the build that stays in .output/chrome-mv3 is the whole one, which an
// unpacked install and the CRX are made from.
run('pnpm', ['zip'], { env: { ...process.env, PHONETIX_STORE: '1' } });
renameSync(join('.output', `phonetix-${version}-chrome.zip`), join('.output', `phonetix-${version}-chrome-store.zip`));
run('pnpm', ['build']);
run('pnpm', ['build:firefox']);
run('pnpm', ['zip']);
run('pnpm', ['zip:firefox']);
run('./android/gradlew', ['--no-daemon', '-p', 'android', 'assembleDebug', '-q']);

const out = '.output';
const apk = join(out, `phonetix-${tag}-android-debug.apk`);
cpSync('android/app/build/outputs/apk/debug/app-debug.apk', apk);

// The keys are this machine's, kept outside the repository: the workflow that once held them
// runs on GitHub's machines, which this repository no longer gets.
const env = { ...process.env };
const amo = join(config, 'amo.env');
if (!env.MOZ_API_KEY && existsSync(amo)) {
  for (const line of readFileSync(amo, 'utf8').split('\n')) {
    // Read as the shell would read it: an "export " before the name, quotes round the value.
    const match = /^\s*(?:export\s+)?([A-Za-z_][A-Za-z0-9_]*)=(.*)$/.exec(line);
    if (match) env[match[1]] = match[2].trim().replace(/^(['"])(.*)\1$/, '$2');
  }
}
let signed = '';
if (env.MOZ_API_KEY && env.MOZ_API_SECRET) {
  step('signing with Mozilla');
  // Unlisted, as the add-on is on addons.mozilla.org: signed there and installed from this
  // release. With the source the build was made from, which Mozilla's reviewers ask for
  // because what ships is bundled and carries WebAssembly.
  // The key and secret go in web-ext's own environment variables rather than its arguments,
  // which any process on the machine can list and an error prints back whole. web-ext is a
  // version that has been out a while, not whatever was published this minute.
  run('pnpm', ['dlx', 'web-ext@10.8.0', 'sign',
    '--channel=unlisted',
    '--approval-timeout=5400000',
    `--source-dir=${join(out, 'firefox-mv2')}`,
    `--upload-source-code=${join(out, `phonetix-${version}-sources.zip`)}`,
    `--artifacts-dir=${join(out, 'signed')}`],
  { env: { ...process.env, WEB_EXT_API_KEY: env.MOZ_API_KEY, WEB_EXT_API_SECRET: env.MOZ_API_SECRET } });
  const dir = join(out, 'signed');
  signed = (existsSync(dir) ? readdirSync(dir) : [])
    .filter((name) => name.includes(version) && name.endsWith('.xpi'))
    .map((name) => join(dir, name))
    .sort((a, b) => statSync(b).mtimeMs - statSync(a).mtimeMs)[0] ?? '';
} else {
  step('no Mozilla keys in the environment; the Firefox build goes up unsigned');
}

// This version's files by name, not everything in the directory. The output directory keeps
// what earlier releases built, and a glob over all of it put three versions of the extension
// on one release for a reader to choose between.
const artifacts = [apk];
for (const zip of [join(out, `phonetix-${version}-chrome.zip`), join(out, `phonetix-${version}-chrome-store.zip`), join(out, `phonetix-${version}-firefox.zip`)]) {
  if (!existsSync(zip)) {
    console.error(`the build produced no ${zip}`);
    process.exit(1);
  }
  artifacts.push(zip);
}
if (signed) {
  artifacts.push(signed);
} else {
  // The same bytes under the name Firefox expects. An xpi is a zip, and what a signature adds
  // is Mozilla's approval, not a different container - so an unsigned build is installable
  // wherever signatures are not enforced (a Developer Edition, a Nightly, an ESR with
  // xpinstall.signatures.required off, or temporarily through about:debugging).
  const unsigned = join(out, `phonetix-${version}-firefox-unsigned.xpi`);
  cpSync(join(out, `phonetix-${version}-firefox.zip`), unsigned);
  artifacts.push(unsigned);
}

const keyFile = join(config, 'crx.pem');
const key = env.CRX_KEY || (existsSync(keyFile) ? readFileSync(keyFile, 'utf8') : '');
if (key) {
  step('packing the CRX');
  artifacts.push(...pack(key));
} else {
  step('no CRX key; the release goes up without a CRX');
}

step('what would go up');
for (const file of artifacts) console.log(`  ${file}`);

if (flag === '--dry') {
  console.log('(dry run; nothing tagged, nothing pushed)');
  process.exit(0);
}

// The repository belongs to a different account than the one gh happens to be signed in as,
// so the token is asked for by name rather than assumed.
const token = read('gh', ['auth', 'token', '--user', 'nanbiz']);
const withToken = { env: { ...process.env, GH_TOKEN: token } };

run('git', ['add', 'package.json']);
run('git', ['commit', '-m', version]);
// Annotated, because --follow-tags pushes those and silently leaves a lightweight tag
// behind, which is how a release ends up with everything built and nothing to hang it on.
run('git', ['tag', '-a', tag, '-m', tag]);
run('git', ['-c', `credential.helper=!f(){ echo username=nanbiz; echo password=$GH_TOKEN; };f`,
  'push', 'origin', 'main', '--follow-tags'], withToken);

// Marked the latest: the CRX's update address is the latest release's updates.xml.
run('gh', ['release', 'create', tag, '--repo', repo, '--title', tag, '--generate-notes', '--latest', ...artifacts], withToken);
console.log('\nthe release is up; its notes are edited at:');
run('gh', ['release', 'view', tag, '--repo', repo, '--json', 'url', '--jq', '.url'], withToken);

/**
 * Pack the Chrome build as a CRX that updates from the releases, and write the updates.xml
 * that offers it. Gives back both files.
 */
function pack(pem) {
  // Beside the build rather than in /tmp, which is memory here and would hold the whole copy.
  const stage = join(mkdtempSync(join(out, 'crx-')), 'chrome-mv3');
  const scratch = dirname(stage);
  try {
    cpSync(join(out, 'chrome-mv3'), stage, { recursive: true });
    const manifest = JSON.parse(readFileSync(join(stage, 'manifest.json'), 'utf8'));
    const updates = `https://github.com/${repo}/releases/latest/download/updates.xml`;
    writeFileSync(join(stage, 'manifest.json'), `${JSON.stringify({ ...manifest, update_url: updates }, null, 2)}\n`);
    const keyPath = join(scratch, 'key.pem');
    writeFileSync(keyPath, pem, { mode: 0o600 });
    run(process.env.PHONETIX_CHROMIUM || 'chromium', [
      '--headless=new', `--user-data-dir=${join(scratch, 'profile')}`,
      `--pack-extension=${stage}`, `--pack-extension-key=${keyPath}`,
    ]);
    const crx = join(out, `phonetix-${version}.crx`);
    renameSync(`${stage}.crx`, crx);
    // The extension id: the first half of the key's SHA-256, written a to p.
    const der = createPublicKey(pem).export({ type: 'spki', format: 'der' });
    const id = createHash('sha256').update(der).digest('hex').slice(0, 32)
      .replace(/[0-9a-f]/g, (digit) => String.fromCharCode(97 + parseInt(digit, 16)));
    const xml = join(out, 'updates.xml');
    writeFileSync(xml, `<?xml version='1.0' encoding='UTF-8'?>
<gupdate xmlns='http://www.google.com/update2/response' protocol='2.0'>
  <app appid='${id}'>
    <updatecheck codebase='https://github.com/${repo}/releases/download/${tag}/phonetix-${version}.crx' version='${manifest.version}' />
  </app>
</gupdate>
`);
    console.log(`  extension id ${id}, version ${manifest.version}`);
    return [crx, xml];
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
}
