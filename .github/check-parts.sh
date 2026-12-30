#!/usr/bin/env bash
# Read NUL-separated paths from both sides of renames and say which parts have to be checked: what was changed, and what is built from it.
# The simulator takes longest and is asked for only where the app itself can have changed. What it links of mac/ is tested along with mac/.
set -eu
mac=false
tailnet=false
packages=false
app=false
while IFS= read -r -d '' file; do
  case "$file" in
    *.md|docs/*|licenses/*|LICENSE|.github/ISSUE_TEMPLATE/*) ;; # nothing is built from them
    mac/*) mac=true ;;
    route/*|engine/*) mac=true; app=true ;;
    tailnet/*) tailnet=true; app=true ;;
    voice/*|tools/env.sh) app=true ;;
    tools/*) ;; # no check runs them
    benchmark/*) ;; # pages in a browser; nothing that runs on a Mac is built from them
    ios/Reflex/*) packages=true; mac=true; app=true ;; # shared Rust test fixture
    ios/Looks/*|ios/project.yml|ios/App/Icons/*) packages=true; app=true ;; # Looks reads project.yml and the app icons
    ios/*) app=true ;;
    *) mac=true; tailnet=true; packages=true; app=true ;;
  esac
done
printf 'mac=%s\ntailnet=%s\npackages=%s\napp=%s\n' "$mac" "$tailnet" "$packages" "$app"
