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

# the voice "Ema" is a network of its own. Its files are pickles, which unpack-ema.py reads as numbers and nothing else
published=$CACHE/voices/ema-lightning from=https://huggingface.co/canberkkkkkk/ema-lightning/resolve/1ff3873991abec587ec6fc68e95df4e72b9d297a
mkdir -p $published
for file in ema.pt decoder.pt; do [ -s $published/$file ] || curl -fL --progress-bar -o $published/$file $from/$file || exit 1; done
echo "95aec03dafbe0e1d69bca774ab597c779464729a14bc99bfcb52480090c7dfe6  $published/ema.pt
9595819b173f411340f63d11332695121a97f8bf1f6d8b6fef0b21cf99c7ad67  $published/decoder.pt" | shasum -a 256 -c --quiet || exit 1
python3 -I $ROOT/tools/unpack-ema.py $published $pack/ema.safetensors || exit 1
xcrun devicectl device copy to --device $FREEFALL_PHONE --domain-type appDataContainer --domain-identifier dev.freefall.app \
  --source $pack --destination "Library/Application Support/Voice" 2>&1 | grep -iE 'error|failed|copied|bytes' | cut -c1-200
