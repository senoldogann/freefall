#!/usr/bin/env bash
# Read NUL-separated paths from both sides of renames. The app links the
# Rust and Go libraries and both Swift packages, so always test it.
set -eu
mac=false
tailnet=false
packages=false
while IFS= read -r -d '' file; do
  case "$file" in
    mac/*|route/*) mac=true ;;
    tailnet/*) tailnet=true ;;
    ios/Reflex/*) packages=true; mac=true ;; # shared Rust test fixture
    ios/*) packages=true ;; # Looks reads project.yml and the app icons
    voice/*|engine/*) ;; # built by the app job
    *) mac=true; tailnet=true; packages=true ;;
  esac
done
printf 'mac=%s\ntailnet=%s\npackages=%s\n' "$mac" "$tailnet" "$packages"
