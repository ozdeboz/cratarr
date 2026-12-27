#!/bin/sh
# The secrets a range of commits would carry out, by gitleaks (.gitleaks.toml: its own rules, a home network's addresses,
# personal folders), in the lines the commits change and in their messages, which gitleaks does not read by itself. What it finds
# is redacted. Nothing private is read, so it answers on any machine.
#
#   scripts/secrets-gate.sh <range>          base..tip, or one commit alone; git's history at GIT_DIR, the files at GIT_WORK_TREE
#
# Exit 0: none found. 1: findings, or a range that could not be read: one with no commit in it is no answer.
set -u
range=${1:?a range, base..tip}
top=${GIT_WORK_TREE:-$(git rev-parse --show-toplevel)} || exit 1
count=$(git rev-list --count "$range") || exit 1
if [ "$count" = 0 ]; then echo "secrets: no commit in $range" >&2 && exit 1; fi

# Known false positives in the changes by fingerprint (.gitleaksignore, invented test values), named so none is read by chance.
gitleaks git -v --no-color --no-banner --redact --config "$top/.gitleaks.toml" --gitleaks-ignore-path "$top/.gitleaksignore" --log-opts="$range" "$top"
changes=$?

# The messages, a file a commit named by its id, so a finding says whose it is.
dir=$(mktemp -d) || exit 1
trap 'rm -rf "$dir"' EXIT
mkdir "$dir/messages"
for c in $(git rev-list "$range"); do git show -s --format=%B "$c" >"$dir/messages/$c" || exit 1; done
gitleaks dir -v --no-color --no-banner --redact --config "$top/.gitleaks.toml" "$dir/messages"
messages=$?

echo "secrets: $count commits, their changes $changes, their messages $messages (0 none found)"
test "$changes" = 0 && test "$messages" = 0
