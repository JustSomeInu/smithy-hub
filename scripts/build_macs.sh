#!/usr/bin/env bash
# Builds the macOS disk images of all Smithy apps on a Mac with an Apple chip.
#
#   build_macs.sh                       all eight
#   build_macs.sh pdf-smithy cut-smithy only these
#   build_macs.sh --version 1.0.1 pdf-smithy   only this version, whatever else is there
#
# Needs only Apple's command line tools (xcode-select --install). Everything else is
# downloaded into /Users/Shared/smithy-build, away from the home folder, so that no
# path in the apps holds a user name. The finished files go to "Smithy DMGs" on the desktop.
# Running it again builds only what is still missing there.
set -uo pipefail

main() {
  local version="*"
  if [ "${1:-}" = --version ]; then version="$2"; shift 2; fi
  local root=/Users/Shared/smithy-build out="$HOME/Desktop/Smithy DMGs" owner=JustSomeInu
  local all="smithy-hub pdf-smithy image-smithy shrink-smithy download-smithy cut-smithy record-smithy audio-smithy"
  local rust=1.100.1 node=v22.24.0 cmake=4.1.2 handbrake=1.11.2
  local node_sum=3c50870c74752340f1413be9b5005f1b1d71dbbe8e1a890a9425568614a75b5b

  [ "$(uname -s) $(uname -m)" = "Darwin arm64" ] || { echo "This needs a Mac with an Apple chip."; exit 1; }
  if ! xcrun --find clang >/dev/null 2>&1; then
    echo "Apple's command line tools are missing. Run this, wait until it is done, then start again:"
    echo "  xcode-select --install"
    exit 1
  fi
  # Keep the Mac awake while this runs.
  caffeinate -i -w $$ &

  # Must not appear in any app.
  local private=("$HOME" "$(id -F 2>/dev/null)" "$(git config --global user.email 2>/dev/null)")

  mkdir -p "$out" "$root/logs" "$root/home" "$root/tmp" "$root/src"
  cd "$root" || exit 1
  export HOME="$root/home" TMPDIR="$root/tmp" CARGO_HOME="$root/cargo" RUSTUP_HOME="$root/rustup"
  export RUSTUP_TOOLCHAIN=$rust CI=true GIT_TERMINAL_PROMPT=0
  export PATH="$CARGO_HOME/bin:$root/node/bin:$root/CMake.app/Contents/bin:/usr/bin:/bin:/usr/sbin:/sbin"

  echo "Getting the build tools ready ..."
  tools > logs/tools.log 2>&1 || { tail -n 20 logs/tools.log; echo "The build tools could not be downloaded."; exit 1; }

  local app name failed=()
  [ $# -gt 0 ] || set -- $all
  for app in "$@"; do
    name=$(title "$app")
    # shellcheck disable=SC2086 # without --version, any version counts
    if ls "$out/${name// /-}"_$version"_aarch64.dmg" >/dev/null 2>&1; then echo "✓ $name is already there"; continue; fi
    echo "… $name (started $(date +%H:%M))"
    # In a subshell, so that one failure does not stop the others. Not directly in the "if":
    # there, bash would ignore -e.
    (set -e; build "$app" "$name") > "logs/$app.log" 2>&1
    if [ $? -eq 0 ]; then
      echo "✓ $name"
    else
      echo "✗ $name failed. The end of $root/logs/$app.log:"
      tail -n 25 "logs/$app.log"
      failed+=("$app")
    fi
    rm -rf "$root/src/$app"
  done

  echo
  if [ ${#failed[@]} -eq 0 ]; then
    echo "All done. The files are in: $out"
    echo "$root is no longer needed and can be deleted."
    open "$out"
  else
    echo "Not built: ${failed[*]}"
    exit 1
  fi
}

title() {
  case "$1" in
    smithy-hub) echo "Smithy Hub" ;;
    pdf-smithy) echo "PDF Smithy" ;;
    *) local word="${1%-smithy}"; echo "$(printf %s "${word:0:1}" | tr a-z A-Z)${word:1} Smithy" ;;
  esac
}

get() { curl -fsSL --retry 3 --retry-delay 2 -o "$2" "$1"; }

tools() {
  if ! "$CARGO_HOME/bin/rustc" --version; then
    get https://static.rust-lang.org/rustup/dist/aarch64-apple-darwin/rustup-init tmp/rustup-init &&
      chmod +x tmp/rustup-init &&
      tmp/rustup-init -y --no-modify-path --profile minimal --default-toolchain "$rust" || return 1
  fi
  if ! node/bin/node --version; then
    get "https://nodejs.org/dist/$node/node-$node-darwin-arm64.tar.gz" tmp/node.tgz &&
      echo "$node_sum  tmp/node.tgz" | shasum -a 256 -c - &&
      rm -rf node && mkdir node && tar -xzf tmp/node.tgz -C node --strip-components 1 || return 1
  fi
  if ! cmake --version; then
    get "https://github.com/Kitware/CMake/releases/download/v$cmake/cmake-$cmake-macos-universal.tar.gz" tmp/cmake.tgz &&
      tar -xzf tmp/cmake.tgz -C . --strip-components 1 || return 1
  fi
}

# The same steps as the macOS build in each app's release workflow.
build() {
  local app="$1" name="$2" tauri="npx --yes @tauri-apps/cli@^2" triple=aarch64-apple-darwin dmg
  rm -rf "$root/src/$app"
  git clone --depth 1 "https://github.com/$owner/$app" "$root/src/$app"
  cd "$root/src/$app"
  case "$app" in
    smithy-hub)
      (cd src-tauri && cargo test --locked)
      $tauri build --bundles dmg ;;
    pdf-smithy)
      get https://github.com/bblanchon/pdfium-binaries/releases/latest/download/pdfium-mac-arm64.tgz pdfium.tgz
      mkdir pdfium-dl && tar -xzf pdfium.tgz -C pdfium-dl
      cp pdfium-dl/lib/libpdfium.dylib src-tauri/resources/
      npm ci
      npx tauri build --bundles dmg ;;
    image-smithy)
      npm ci
      npx tauri build --bundles dmg ;;
    shrink-smithy)
      local mount="$TMPDIR/hbcli" cli="src-tauri/binaries/HandBrakeCLI-$triple"
      get "https://github.com/HandBrake/HandBrake/releases/download/$handbrake/HandBrakeCLI-$handbrake.dmg" "$TMPDIR/hbcli.dmg"
      hdiutil attach -nobrowse -readonly -noverify -mountpoint "$mount" "$TMPDIR/hbcli.dmg"
      mkdir -p src-tauri/binaries
      local found; found="$(find "$mount" -maxdepth 2 -type f -name HandBrakeCLI -print -quit)"
      if [ "$(lipo -archs "$found")" = arm64 ]; then cp "$found" "$cli"; else lipo "$found" -thin arm64 -output "$cli"; fi
      hdiutil detach "$mount"
      chmod +x "$cli"
      codesign -v --strict "$cli"
      $tauri build --bundles dmg ;;
    download-smithy)
      scripts/fetch_binaries.sh
      $tauri build --bundles dmg ;;
    cut-smithy)
      npm ci
      node scripts/fetch-ffmpeg.mjs "$triple"
      npx tauri build --bundles dmg --config src-tauri/tauri.bundle-ffmpeg.json ;;
    record-smithy)
      bash build_macos.sh ;;
    audio-smithy)
      scripts/fetch_ffmpeg.sh "$triple"
      (cd src-tauri && cargo test --release --locked)
      $tauri build --bundles dmg
      src-tauri/target/release/minimalist-audio-editor --self-test selftest.json
      grep -q '"sidecar": true' selftest.json ;;
    *) echo "Unknown app: $app"; return 1 ;;
  esac
  local folder=src-tauri/target/release/bundle/dmg
  if [ "$app" = record-smithy ]; then folder=dist; fi
  dmg="$(find "$folder" -maxdepth 1 -name "*_${version}_aarch64.dmg")"
  echo "Checking $dmg"
  [ -f "$dmg" ]
  check "$dmg" "$name"
  local file; file="$(basename "$dmg" | tr ' ' '-')"
  cp "$dmg" "$out/.$file.part"
  mv "$out/.$file.part" "$out/$file"
}

# The finished image: opens, is signed for this chip, and holds nothing private.
check() {
  local mount="$TMPDIR/check" text bad=0
  hdiutil attach -nobrowse -readonly -mountpoint "$mount" "$1"
  codesign --verify --deep --strict "$mount/$2.app" || bad=1
  case "$(file "$mount/$2.app/Contents/MacOS/"*)" in *arm64*) ;; *) bad=1 ;; esac
  for text in "${private[@]}"; do
    if [ ${#text} -ge 5 ] && grep -rqaF -- "$text" "$mount/$2.app"; then
      echo "A private detail (home folder, name or e-mail) is in the app."
      bad=1
    fi
  done
  hdiutil detach "$mount"
  [ "$bad" = 0 ]
}

main "$@"
