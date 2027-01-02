#!/bin/zsh
# Walks every iPhone developer service and prints a short report of what each one returns.
# usage: tools/demo-hack.sh   (stops the service during the tour and restarts it on exit via env.sh)
source ${0:A:h}/env.sh
stop_service
FF=$FREEFALL
P=$FREEFALL_PHONE

# one backdoor, bounded so an idle service can never hang the tour
run() { perl -e 'alarm 30; exec @ARGV or die' $FF hack "$@" --phone $P 2>&1; }
sec() { print "\n\033[1m═══ $1 ═══\033[0m"; }
first() { head -"$1"; }

sec "RECON — processes"
run ps | first 3
print "  … $(run ps | tail -1)"

sec "RECON — hardware / network / filesystem"
run hardware | grep -E '^\s+"[a-zA-Z]' | first 3 | sed 's/^/  /'
run net-info | grep -E '^\s+"(en|aw|ll|pd)' | first 3 | sed 's/^/  /'
run ls / | first 1 | tr '\n' ' '; print

sec "PROCESS CONTROL — execname / launch / kill"
PID=$(run ps | first 1 | awk '{print $1}')
run execname "$PID" | first 1 | sed 's/^/  /'
run launch com.apple.mobilesafari | first 1 | sed 's/^/  /'

sec "LOCATION — GPS inject then clear"
run gps 41.01 28.97 | first 1 | sed 's/^/  /'
run clear-gps | first 1 | sed 's/^/  /'

sec "CLIPBOARD — write then read"
run clipboard --set "freefall demo $(date +%H%M%S)" | first 1 | sed 's/^/  /'
run clipboard | first 1 | sed 's/^/  /'

sec "SCREEN & POWER"
run screenshot | first 1 | sed 's/^/  /'
run battery | first 1 | sed 's/^/  /'

sec "DEEP HOOKS — debugserver / syslog / WebKit"
run debug qSupported | first 1 | cut -c1-96 | sed 's/^/  /'
run syslog | first 1 | cut -c1-96 | sed 's/^/  /'
run web-targets | first 2 | sed 's/^/  /'

print "\n\033[1m═══ done ═══\033[0m"