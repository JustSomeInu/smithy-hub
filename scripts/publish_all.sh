#!/usr/bin/env bash
# Publishes all Smithy apps with the disk images that build_macs.sh made.
# GitHub then builds the Windows and Linux files and finishes each release.
#
# Smithy Hub goes first. The others follow only when its release is complete.
# Asks once to sign in to GitHub, and forgets the sign-in at the end.
# Running it again goes on where it stopped.
#
#   publish_all.sh --again smithy-hub audio-smithy
# takes these releases down and makes them anew from main, with the same disk images.
#
#   publish_all.sh --version 1.0.1 audio-smithy
# publishes this version of only these apps.
set -uo pipefail

main() {
  local owner=JustSomeInu tag=v1.0.0 dmgs="$HOME/Desktop/Smithy DMGs" gh_version=2.108.0
  local gh_sum=1d64e18a3b08c9c22109179b4c7e71efee59851afdcf36a67f0dbedbb77dc509
  local apps=(smithy-hub pdf-smithy image-smithy shrink-smithy download-smithy cut-smithy record-smithy audio-smithy rename-smithy)
  local titles=("Smithy Hub" "PDF Smithy" "Image Smithy" "Shrink Smithy" "Download Smithy" "Cut Smithy" "Record Smithy" "Audio Smithy" "Rename Smithy")
  local i file again=" " only=""
  if [ "${1:-}" = --again ]; then shift; again=" $* "; fi
  if [ "${1:-}" = --version ]; then
    tag="v$2"; shift 2; only=" $* "
    [ $# -gt 0 ] || { echo "Say which apps."; exit 1; }
    for i in "$@"; do
      case " ${apps[*]} " in *" $i "*) ;; *) echo "Unknown app: $i"; exit 1 ;; esac
    done
  fi

  # Everything has to be there before anything is published.
  for i in "${!apps[@]}"; do
    wanted "${apps[$i]}" || continue
    file=$(dmg "${titles[$i]}")
    [ -s "$file" ] || { echo "Missing: $file"; exit 1; }
  done

  work=$(mktemp -d) || exit 1
  trap 'rm -rf "$work"' EXIT
  export GH_CONFIG_DIR="$work/config" GH_NO_UPDATE_NOTIFIER=1
  unset GH_TOKEN GITHUB_TOKEN
  curl -fsSL --retry 3 -o "$work/gh.zip" \
    "https://github.com/cli/cli/releases/download/v$gh_version/gh_${gh_version}_macOS_arm64.zip" &&
    echo "$gh_sum  $work/gh.zip" | shasum -a 256 -c - >/dev/null &&
    unzip -q "$work/gh.zip" -d "$work" || { echo "GitHub's tool could not be downloaded."; exit 1; }
  PATH="$work/gh_${gh_version}_macOS_arm64/bin:$PATH"

  echo "Sign in to GitHub: copy the code shown here, press Enter, and paste it in the browser."
  gh auth login --hostname github.com --git-protocol ssh --skip-ssh-key --web --scopes workflow \
    --insecure-storage < /dev/tty || { echo "Not signed in. Nothing was published."; exit 1; }
  if [ "$(gh api user --jq .login)" != "$owner" ]; then
    echo "This is not the account $owner. Nothing was published."
    exit 1
  fi

  for i in "${!apps[@]}"; do
    wanted "${apps[$i]}" || continue
    case "$again" in *" ${apps[$i]} "*) take_down "${apps[$i]}" "${titles[$i]}" || exit 1 ;; esac
    publish "${apps[$i]}" "${titles[$i]}" || exit 1
    if [ "$i" = 0 ]; then finished "${apps[0]}" || exit 1; fi
  done
  echo
  echo "Everything is handed in. GitHub finishes the rest on its own; this window can be closed."
}

wanted() { case "${only:- $1 }" in *" $1 "*) ;; *) return 1 ;; esac; }

dmg() { echo "$dmgs/${1// /-}_${tag#v}_aarch64.dmg"; }

publish() {
  if gh release view "$tag" --repo "$owner/$1" >/dev/null 2>&1; then echo "✓ $2 was already handed in"; return; fi
  echo "… $2 is uploading"
  if gh release create "$tag" "$(dmg "$2")" --repo "$owner/$1" --target main --title "$2 $tag" --notes "" >/dev/null; then
    echo "✓ $2 is handed in"
  else
    echo "✗ $2 failed. Running this again goes on from here."
    return 1
  fi
}

take_down() {
  gh release view "$tag" --repo "$owner/$1" >/dev/null 2>&1 || return 0
  gh release delete "$tag" --repo "$owner/$1" --yes --cleanup-tag || { echo "✗ $2 could not be taken down."; return 1; }
  echo "… $2 is taken down, to be made anew"
  sleep "${PAUSE:-5}"
}

# Waits up to an hour until the release is public with its four files.
finished() {
  local state
  echo "… waiting until GitHub has finished this first release (about 10 to 20 minutes)"
  for _ in $(seq 120); do
    state=$(gh release view "$tag" --repo "$owner/$1" --json isDraft,assets --jq '"\(.isDraft) \(.assets | length)"' 2>/dev/null)
    if [ "$state" = "false 4" ]; then echo "✓ The first release is complete"; return; fi
    sleep "${WAIT:-30}"
  done
  echo "✗ It is not complete after an hour, so the other apps were not published."
  return 1
}

main "$@"
