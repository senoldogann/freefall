#!/bin/zsh
# Gets the Turkish voices, makes them small and puts them on the phone. Needed once, and again when the app was deleted.
source ${0:A:h}/env.sh
trap - EXIT INT TERM
published=$CACHE/voices/pocket-tts-turkish pack=$CACHE/voices/pack
from=https://huggingface.co/wite-tech/pocket-tts-turkish/resolve/fcbd37c74dc127be846face0ff36062e9a939f7b
mkdir -p $published/voices
for file in model.safetensors tokenizer.model voices/{female_1,female_2,female_3,male_2,male_3}.wav; do
  [ -s $published/$file ] || curl -fL --progress-bar -o $published/$file $from/$file || exit 1
done
echo "c43b72ed336b64c66adceba8fbbb059e869f753b60de086e3f32bf1b118d5a77  $published/model.safetensors" | shasum -a 256 -c --quiet || exit 1
build_voice --release --features pack --bin pack || exit 1
rm -rf $pack && $CACHE/target-voice/release/pack $published $pack || exit 1
xcrun devicectl device copy to --device $FREEFALL_PHONE --domain-type appDataContainer --domain-identifier dev.freefall.app \
  --source $pack --destination "Library/Application Support/Voice" 2>&1 | grep -iE 'error|failed|copied|bytes' | cut -c1-200
