#!/bin/zsh
# Builds the Mac part and signs it, so that the Keychain and the local network permission know it again.
source ${0:A:h}/env.sh
trap - EXIT INT TERM
cd $ROOT/mac && cargo build --release --quiet --bins || exit 1
identity=$(security find-identity -v -p codesigning | awk -F'"' '/Apple Development/ {print $2; exit}')
for program in freefall lab; do codesign --force --options runtime --identifier dev.freefall.$program --sign "$identity" $CACHE/target/release/$program 2>/dev/null || exit 1; done
