#!/usr/bin/env bash
# Builds the macOS disk images of all Smithy apps on a Mac with an Apple chip.
#
#   build_macs.sh                       all of them
#   build_macs.sh pdf-smithy cut-smithy only these
#   build_macs.sh --version 1.0.1 pdf-smithy   only this version, whatever else is there
#   build_macs.sh --certificate         make the signing certificate, once, and try it
#
# All versions are signed with the same certificate of our own, so that macOS takes a new
# version for the same app and keeps the permissions it was given. It is no certificate of
# Apple: the warning at the first start stays. It lies in the folder "Smithy Signing" in
# ~/Library/Application Support. Without that folder, permissions have to be given anew.
#
# Needs only Apple's command line tools (xcode-select --install). Everything else is
# downloaded into /Users/Shared/smithy-build, away from the home folder, so that no
# path in the apps holds a user name. The finished files go to "Smithy DMGs" on the desktop.
# Running it again builds only what is still missing there.
set -uo pipefail

main() {
  local version="*" only_certificate=""
  if [ "${1:-}" = --certificate ]; then only_certificate=yes; shift; fi
  if [ "${1:-}" = --version ]; then version="$2"; shift 2; fi
  local root=/Users/Shared/smithy-build out="$HOME/Desktop/Smithy DMGs" owner=JustSomeInu
  local all="smithy-hub pdf-smithy image-smithy shrink-smithy download-smithy cut-smithy record-smithy audio-smithy rename-smithy"
  local rust=1.100.1 node=v22.24.0 cmake=4.1.2 handbrake=1.11.2
  local node_sum=3c50870c74752340f1413be9b5005f1b1d71dbbe8e1a890a9425568614a75b5b

  [ "$(uname -s) $(uname -m)" = "Darwin arm64" ] || { echo "This needs a Mac with an Apple chip."; exit 1; }
  if ! xcrun --find clang >/dev/null 2>&1; then
    echo "Apple's command line tools are missing. Run this, wait until it is done, then start again:"
    echo "  xcode-select --install"
    exit 1
  fi
  user_home="$HOME" signing="$HOME/Library/Application Support/Smithy Signing" keychain=""
  if [ -n "$only_certificate" ]; then try_certificate; exit; fi
  if [ ! -s "$signing/key.pem" ] || [ ! -s "$signing/cert.pem" ]; then
    echo "The signing certificate is missing. Run this once with --certificate, or put back the folder:"
    echo "  $signing"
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

  # An earlier run that was stopped may have left its images open.
  local left
  for left in unsigned check hbcli; do hdiutil detach -force "$TMPDIR/$left" >/dev/null 2>&1; done

  trap close_keychain EXIT
  open_keychain > logs/signing.log 2>&1 || { tail -n 20 logs/signing.log; echo "The certificate could not be used."; exit 1; }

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
    smithy-hub | rename-smithy)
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
  sign_image "$dmg" "$name"
  check "$dmg" "$name"
  local file; file="$(basename "$dmg" | tr ' ' '-')"
  cp "$dmg" "$out/.$file.part"
  mv "$out/.$file.part" "$out/$file"
}

# ---- signing ----

make_certificate() {
  mkdir -p "$signing" && chmod 700 "$signing" || return 1
  cat > "$signing/new.conf" <<'EOF'
[req]
distinguished_name = name
x509_extensions = use
prompt = no
[name]
CN = Smithy Apps
[use]
basicConstraints = critical, CA:false
keyUsage = critical, digitalSignature
extendedKeyUsage = critical, codeSigning
EOF
  (umask 077 && openssl req -x509 -newkey rsa:2048 -nodes -sha256 -days 7300 -config "$signing/new.conf" \
    -keyout "$signing/new.key" -out "$signing/new.cert") || return 1
  rm "$signing/new.conf"
  mv "$signing/new.key" "$signing/key.pem" && mv "$signing/new.cert" "$signing/cert.pem"
}

# A keychain of its own for as long as this runs. HOME has to be the real one for "security".
open_keychain() {
  local pass; pass="$(openssl rand -hex 16)"
  keychain="$TMPDIR/smithy-signing-$$.keychain-db"
  identity="$(openssl x509 -in "$signing/cert.pem" -noout -fingerprint -sha1 | sed 's/.*=//; s/://g')"
  [ ${#identity} = 40 ] || return 1
  HOME="$user_home" security create-keychain -p "$pass" "$keychain" &&
    HOME="$user_home" security set-keychain-settings "$keychain" &&
    HOME="$user_home" security unlock-keychain -p "$pass" "$keychain" || return 1
  local p12="$TMPDIR/smithy-signing-$$.p12"
  (umask 077 && openssl pkcs12 -export -inkey "$signing/key.pem" -in "$signing/cert.pem" -name "Smithy Apps" \
    -passout "pass:$pass" -out "$p12") &&
    HOME="$user_home" security import "$p12" -k "$keychain" -f pkcs12 -P "$pass" -T /usr/bin/codesign
  local result=$?
  rm -f "$p12"
  [ $result = 0 ] || return 1
  HOME="$user_home" security set-key-partition-list -S apple-tool:,apple: -s -k "$pass" "$keychain" > /dev/null
}

# Deleting it also takes it off the list of keychains.
close_keychain() {
  if [ -n "$keychain" ] && [ -e "$keychain" ]; then HOME="$user_home" security delete-keychain "$keychain"; fi
}

# Only the app itself: the programs in it are signed already, some by their makers.
sign_app() {
  sign_with "$1" && return
  # Some versions of macOS find only keychains on the user's list.
  local list=() line
  while IFS= read -r line; do
    line="${line#*\"}"; line="${line%\"*}"
    if [ -n "$line" ] && [ "$line" != "$keychain" ]; then list+=("$line"); fi
  done < <(HOME="$user_home" security list-keychains -d user)
  HOME="$user_home" security list-keychains -d user -s ${list[@]+"${list[@]}"} "$keychain" && sign_with "$1"
}

sign_with() {
  HOME="$user_home" codesign --force --timestamp=none --preserve-metadata=entitlements \
    --keychain "$keychain" --sign "$identity" "$1"
}

# Signs the app in a disk image and packs the image again, with the same contents.
sign_image() {
  local mount="$TMPDIR/unsigned" stage="$TMPDIR/signed" item
  rm -rf "${TMPDIR:?}/signed" "${TMPDIR:?}/signed.dmg"
  mkdir "$stage"
  hdiutil attach -nobrowse -readonly -mountpoint "$mount" "$1"
  for item in "$mount"/* "$mount/.DS_Store" "$mount/.VolumeIcon.icns" "$mount/.background"; do
    if [ -L "$item" ]; then cp -P "$item" "$stage/"; elif [ -e "$item" ]; then ditto "$item" "$stage/$(basename "$item")"; fi
  done
  hdiutil detach "$mount"
  sign_app "$stage/$2.app"
  hdiutil create -volname "$2" -srcfolder "$stage" -format UDZO -ov "$TMPDIR/signed.dmg"
  mv "$TMPDIR/signed.dmg" "$1"
  rm -rf "${TMPDIR:?}/signed"
}

# Makes the certificate if there is none, and signs two versions of a tiny app with it:
# the second has to pass for the first.
try_certificate() {
  if [ -s "$signing/key.pem" ] && [ -s "$signing/cert.pem" ]; then
    echo "✓ The certificate is already there"
  else
    make_certificate > /dev/null 2>&1 || { echo "✗ The certificate could not be made."; return 1; }
    echo "✓ The certificate is made"
  fi
  TMPDIR="$(mktemp -d)" || return 1
  export TMPDIR
  trap 'close_keychain; rm -rf "${TMPDIR:?}"' EXIT
  if (set -e; try_signing) > "$TMPDIR/log" 2>&1; then
    echo "✓ macOS takes a new version for the same app"
    echo
    echo "It works. Keep this folder, and never share it: $signing"
  else
    echo "✗ Signing did not work. Please send this:"
    tail -n 25 "$TMPDIR/log"
    return 1
  fi
}

try_signing() {
  trap close_keychain EXIT
  open_keychain || exit 1
  local n app rule
  for n in 1 2; do
    app="$TMPDIR/$n/Test.app/Contents"
    mkdir -p "$app/MacOS"
    echo "int main(void) { return $n - $n; } const char version[] = \"$n\";" > "$TMPDIR/$n.c"
    xcrun clang -o "$app/MacOS/test" "$TMPDIR/$n.c"
    cat > "$app/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict><key>CFBundleIdentifier</key><string>smithy.signing.test</string>
<key>CFBundleExecutable</key><string>test</string><key>CFBundleVersion</key><string>$n</string>
<key>CFBundlePackageType</key><string>APPL</string></dict></plist>
EOF
    sign_app "$TMPDIR/$n/Test.app" || exit 1
    codesign --verify --strict --verbose=2 "$TMPDIR/$n/Test.app" || exit 1
    "$app/MacOS/test" || exit 1
  done
  rule="$(codesign -d -r- "$TMPDIR/1/Test.app" 2>/dev/null | sed -n 's/^.*designated => //p')"
  echo "Rule: $rule"
  case "$rule" in *certificate*) ;; *) exit 1 ;; esac
  codesign --verify --strict -R="$rule" "$TMPDIR/2/Test.app" || exit 1
}

# The finished image: opens, is signed for this chip, and holds nothing private.
check() {
  local mount="$TMPDIR/check" text bad=0
  hdiutil attach -nobrowse -readonly -mountpoint "$mount" "$1"
  codesign --verify --deep --strict "$mount/$2.app" || bad=1
  if ! grep -qi "certificate.*$identity" <<< "$(codesign -d -r- "$mount/$2.app" 2>&1)"; then
    echo "Not signed with the certificate."
    bad=1
  fi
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
