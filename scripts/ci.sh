#!/usr/bin/env bash
# Everything CI checks, run here.
#
# The workflow exists for a pull request and for a runner that has none of this installed.
# This machine has all of it, so the same checks run in a fraction of the time and without
# spending a month of runner minutes in a week.
#
#   scripts/ci.sh            everything
#   scripts/ci.sh fast       seconds: the tables, the core, the types. Nothing boots a browser
#   scripts/ci.sh core       the reading core alone
#   scripts/ci.sh browser    the extension and the checks that drive it
#   scripts/ci.sh android    the app and its unit tests
#
# The fast tier is what belongs in front of a commit. The rest boots browsers and builds an
# app, which is worth doing before a push and not worth doing between two edits.
#
# `act -j build` runs the workflow itself in Docker, which is what to use after editing it.
set -euo pipefail

cd "$(dirname "$0")/.."
what="${1:-all}"
failed=()

# A check that hangs fails after STEP_LIMIT (forty minutes unless set) rather than holding a
# release for hours: a headless browser that stops answering leaves its check waiting forever.
step() {
  local name="$1"
  shift
  printf '\n\033[1m%s\033[0m\n' "$name"
  if timeout --kill-after=30 "${STEP_LIMIT:-40m}" "$@"; then
    printf '  ok\n'
  else
    local code=$?
    if [[ $code == 124 || $code == 137 ]]; then
      printf '  FAILED: still running after %s\n' "${STEP_LIMIT:-40m}"
    else
      printf '  FAILED\n'
    fi
    failed+=("$name")
  fi
}

if [[ "$what" == fast ]]; then
  step "the tables both platforms read are current" uv run python tools/gen_types.py --check
  step "the phone's icons are the icon sets' own" uv run python tools/android_icons.py --check
  step "the homograph classifiers are built" uv run python tools/build_homographs.py
  step "the core's tests" cargo test --workspace --manifest-path core/Cargo.toml
  step "the core's formatting" cargo fmt --all --check --manifest-path core/Cargo.toml
  step "the core's lints" \
    cargo clippy --workspace --all-targets --manifest-path core/Cargo.toml -- -D warnings
  step "the extension typechecks" pnpm check
  step "the extension's lint" node_modules/.bin/eslint src
fi

if [[ "$what" == all || "$what" == core ]]; then
  step "the tables both platforms read are current" uv run python tools/gen_types.py --check
  step "the phone's icons are the icon sets' own" uv run python tools/android_icons.py --check
  step "the homograph classifiers are built" uv run python tools/build_homographs.py
  step "the core's tests" cargo test --workspace --manifest-path core/Cargo.toml
  step "the core's formatting" cargo fmt --all --check --manifest-path core/Cargo.toml
  step "the core's lints" \
    cargo clippy --workspace --all-targets --manifest-path core/Cargo.toml -- -D warnings
  step "the core builds for a browser" \
    cargo build -p lexcore --target wasm32-unknown-unknown --manifest-path core/Cargo.toml
  step "the core builds for a phone" \
    cargo build -p lexcore --target aarch64-linux-android --manifest-path core/Cargo.toml
fi

if [[ "$what" == all || "$what" == core ]]; then
  # Only where the packs have been built here: they are gigabytes of dump away otherwise.
  if [[ -f .cache/release/es.pack ]]; then
    step "the published dictionaries draw what their words mean" \
      uv run python scripts/proofread/meanings.py
  fi
fi

if [[ "$what" == all || "$what" == browser ]]; then
  step "a reader hears a speaker of the accent they chose" \
    node --experimental-strip-types --no-warnings scripts/proofread/recordings.ts
  step "the core, compiled for the browser" node scripts/build-core-wasm.mjs
  step "the extension typechecks" pnpm check
  step "the extension's lint" node_modules/.bin/eslint src
  # An error report address, so the checks see reports leave; error_reports.py catches every
  # one before it goes anywhere.
  export WXT_REPORT_DSN="${WXT_REPORT_DSN:-http://check@reports.invalid/1}"
  step "the extension builds" pnpm build
  step "the core answers inside the extension" uv run python scripts/proofread/lex_extension.py
  step "every card state draws what it means" uv run python scripts/proofread/card_states.py
  step "a page is annotated and comes back" uv run python scripts/proofread/on_a_page.py
  step "every setting changes what is seen" uv run python scripts/proofread/settings_view.py
  step "the settings view looks like one surface" uv run scripts/proofread/popup_view.py
  step "a failure is reported and carries nothing of the reader's" uv run scripts/proofread/error_reports.py
  step "a word no dictionary holds is translated" uv run scripts/proofread/translates.py
  step "the word for something a reader wants to say" uv run scripts/proofread/says.py
  step "a pack published again replaces the one held" uv run python scripts/proofread/pack_update.py
  step "a form's card names it and opens its terms" uv run --with pillow python scripts/proofread/grammar_card.py chrome
  # The other engine, which differs in the one place that decides whether anything works:
  # awaiting the chrome namespace on Gecko returns nothing at all.
  step "the extension builds for the other engine" pnpm zip:firefox
  # Headful, under a display of its own, because the browser's shortcuts reach an extension only
  # through a window and the keys are pressed for real; after the other engine's build, which
  # both run in.
  step "the translator panel and the keyboard, with real keys" \
    nix shell nixpkgs#firefox nixpkgs#xorg.xvfb nixpkgs#xdotool -c uv run python scripts/proofread/panel.py
  # The browser's own microphone prompt is answered on screen, so this too has a display, and
  # Firefox hears through an audio server of the check's own.
  step "the translator panel hears a question said" \
    nix shell nixpkgs#firefox nixpkgs#xorg.xvfb nixpkgs#xdotool nixpkgs#ffmpeg \
    nixpkgs#imagemagick nixpkgs#pulseaudio -c uv run scripts/proofread/speak.py
  # Firefox from the store, as the checks run it: the desktop's own browser is another one.
  step "the other engine annotates a page" \
    nix shell nixpkgs#firefox -c uv run python scripts/proofread/on_firefox.py
  step "a word of another of the reader's languages quoted in a page is read in it" \
    nix shell nixpkgs#firefox -c uv run python scripts/proofread/quoted_word.py
  step "a language met on three pages is offered, and the star keeps a word" \
    nix shell nixpkgs#firefox -c uv run python scripts/proofread/met_and_kept.py
  step "an expression is the answer where the translated line says it, the word alone where not" \
    uv run python scripts/proofread/phrase_in_line.py
  step "on a chat page that scrolls in a box, selections and drawn words have cards that fit and follow" \
    uv run python scripts/proofread/chat_page.py
  step "an open page keeps its cards when the extension is reloaded into a new build" \
    uv run python scripts/proofread/rebuilt.py
fi

if [[ "$what" == all || "$what" == android ]]; then
  step "the app's tests" ./android/gradlew --no-daemon -p android testDebugUnitTest -q
  step "the app builds" ./android/gradlew --no-daemon -p android assembleDebug -q
fi

printf '\n'
if [[ ${#failed[@]} -gt 0 ]]; then
  printf '\033[1mFAILED:\033[0m %s\n' "${failed[*]}"
  exit 1
fi
printf '\033[1mall of it passed\033[0m\n'
