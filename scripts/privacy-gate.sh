#!/bin/sh
# The privacy check in the Dockerfile's privacy stage (0.20, server/crates/privacy/README.md), the gate's fast tier: the range
# through cratarr-privacy (names, identities, shape) and through gitleaks (secrets, redacted). The list, the mailmap and the
# emails of commits made by hand come as BuildKit secrets (/run/secrets/privacy-*), never a layer's file; git's history as
# the gate's repo context at GIT_DIR. A missing list or mailmap is no check made (the binary's exit 2), which fails the stage.
#
#   scripts/privacy-gate.sh <range> <binary>
set -u
range=${1:?a range, base..tip}
bin=${2:?the cratarr-privacy binary}

# The history is mounted from the machine, another user's files here.
git config --global --add safe.directory '*'

# The settings as git config from the environment (GIT_CONFIG_COUNT), so nothing is written: the paths, and each email.
set -- cratarr.privacyList /run/secrets/privacy-list cratarr.privacyMailmap /run/secrets/privacy-mailmap
if [ -f /run/secrets/privacy-by-hand ]; then
  while read -r email; do
    if [ -n "$email" ]; then set -- "$@" cratarr.privacyByHand "$email"; fi
  done </run/secrets/privacy-by-hand
fi
i=0
while [ $# -gt 0 ]; do
  export "GIT_CONFIG_KEY_$i=$1" "GIT_CONFIG_VALUE_$i=$2"
  i=$((i + 1))
  shift 2
done
export GIT_CONFIG_COUNT=$i

"$bin" "$range"
privacy=$?
# Its known false positives by fingerprint (.gitleaksignore, invented test values), named so none is read by chance.
gitleaks git --no-banner --redact --gitleaks-ignore-path "$GIT_WORK_TREE/.gitleaksignore" --log-opts="$range" "$GIT_WORK_TREE"
leaks=$?
echo "privacy: cratarr-privacy $privacy (0 none, 1 findings, 2 no check made), gitleaks $leaks"
test "$privacy" = 0 && test "$leaks" = 0
