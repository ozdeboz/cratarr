#!/bin/sh
# The privacy check in the Dockerfile's privacy stage (0.20, server/crates/privacy/README.md): a range's names, identities and
# attribution through cratarr-privacy; its secrets and its commit rules are steps of their own. The list, the mailmap, the emails of
# commits made by hand and those of authors taken in from outside come as BuildKit secrets (/run/secrets/privacy-*), never a
# layer's file; git's history as the gate's repo context at GIT_DIR. A list or a mailmap that is missing or cannot be read is no
# check made (the binary's exit 2, or 3), which fails the stage.
#
#   scripts/privacy-gate.sh <range> <binary>
set -u
range=${1:?a range, base..tip}
bin=${2:?the cratarr-privacy binary}

# The history is mounted from the machine, another user's files here.
git config --global --add safe.directory '*'

# The settings as git config from the environment (GIT_CONFIG_COUNT), so nothing is written: the paths, and each email.
set -- cratarr.privacyList /run/secrets/privacy-list cratarr.privacyMailmap /run/secrets/privacy-mailmap
for key in privacyByHand:privacy-by-hand privacyOutside:privacy-outside; do
  if [ -f "/run/secrets/${key#*:}" ]; then
    while read -r email; do
      if [ -n "$email" ]; then set -- "$@" "cratarr.${key%%:*}" "$email"; fi
    done <"/run/secrets/${key#*:}"
  fi
done
i=0
while [ $# -gt 0 ]; do
  export "GIT_CONFIG_KEY_$i=$1" "GIT_CONFIG_VALUE_$i=$2"
  i=$((i + 1))
  shift 2
done
export GIT_CONFIG_COUNT=$i

"$bin" "$range"
