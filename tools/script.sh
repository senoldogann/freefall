#!/bin/zsh
# Runs action lines on the phone without asking Claude, to time or debug single steps. Blocks for separate answers are
# divided by a line "---". usage: script.sh [--trace] < lines   Call `freefall install` afterwards.
source ${0:A:h}/env.sh
cat > $CACHE/fake-lines
stop_service
apps=com.apple.Maps,com.apple.weather,com.apple.AppStore,com.apple.Preferences,com.apple.mobiletimer,com.apple.mobilesafari,com.apple.calculator
PATH=$ROOT/tools/fake-claude:$PATH $FREEFALL run --phone $FREEFALL_PHONE --only $apps $1 "script" 2>&1
