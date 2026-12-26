#!/bin/sh
# The development instance (decision 0093): a second Cratarr in docker on the development machine, with a data folder
# and music of its own, fenced off from the world. Made again from this script whenever it is run; its data folder is
# kept until it is thrown away by hand.
#
#   scripts/dev-instance.sh <folder> [port]
#
# <folder> holds, and is made with:
#   music/     the sample of real albums (scripts/dev-sample.sh copies them there), one folder per album artist
#   fixtures/  the fixture library (`cratarr-server --make-fixtures`), made once
#   data/      the instance's own settings, catalogue, user data and journal: never copied anywhere
#
# The fixtures are an Incoming library: Cratarr has one Music folder (the first Music library with audio), the sample.
#
# Fenced off: one account, the owner's, with sign-in switched off at its first start (nobody signs in; it is for the
# machine's own network: what is an account's own, Home's shelves and an artist's page, needs an account to be,
# 2026-11-02), MusicBrainz switched off then too, no service keys, no Lidarr, slskd or Jellyfin. 1024 MB, as production.
set -eu
DIR=${1:?usage: scripts/dev-instance.sh <folder> [port]}
PORT=${2:-8095}
NAME=cratarr-dev
IMAGE=cratarr:dev
REPO=$(cd "$(dirname "$0")/.." && pwd)
export MSYS_NO_PATHCONV=1
# A folder as the docker daemon sees it: from Git Bash on Windows the daemon is Docker CE inside WSL, where C:/x is
# /mnt/c/x; elsewhere the folder itself.
host() {
  p=$(cd "$1" && pwd)
  case "$(uname -s)" in
    MINGW*|MSYS*|CYGWIN*) d=$(printf %s "$p" | cut -d/ -f2); echo "/mnt/$d/${p#/$d/}" ;;
    *) echo "$p" ;;
  esac
}

mkdir -p "$DIR/music" "$DIR/fixtures" "$DIR/data"
H=$(host "$DIR")
# On a Windows folder (WSL's drvfs) only root may set a file's permissions, which every writer does when a written copy
# takes a file's place: there the instance runs as root. Elsewhere, as the image's own user.
case "$H" in /mnt/*) AS="--user 0:0" ;; *) AS="" ;; esac
echo "building $IMAGE from $REPO"
(cd "$REPO" && sh scripts/timed.sh dev-instance image docker build -q -t "$IMAGE" .) > /dev/null

if [ ! -d "$DIR/fixtures/library" ]; then
  echo "making the fixture library"
  docker run --rm $AS -v "$H/fixtures:/fixtures" --entrypoint /cratarr-server "$IMAGE" --make-fixtures /fixtures/library
fi

# A data folder with nothing in it is a first start: the server writes its own data (scripts/gate/no-hand-data.test.mjs),
# and the one account and the libraries are made through its routes once it answers, as a person makes them.
if [ -z "$(ls -A "$DIR/data")" ]; then FIRST=1; else FIRST=0; fi

docker rm -f "$NAME" > /dev/null 2>&1 || true
docker run -d --name "$NAME" --restart unless-stopped --memory 1024m $AS \
  -p "$PORT:8080" \
  -v "$H/data:/data" -v "$H/music:/music" -v "$H/fixtures:/fixtures" \
  "$IMAGE" > /dev/null

echo "waiting for it to answer on :$PORT"
i=0
until curl -fsS "http://127.0.0.1:$PORT/api/health" > /dev/null 2>&1; do
  i=$((i + 1))
  [ "$i" -gt 120 ] && { echo "it did not answer"; docker logs --tail 40 "$NAME"; exit 1; }
  sleep 1
done
if [ "$FIRST" = 1 ]; then
  # The one account, the owner's, an administrator: with no account yet, any caller may make the first. Its password is
  # made here and used only below; sign-in is switched off with it (Authentication's switch asks for it, decision 0043's
  # amendment), so it is kept nowhere.
  URL=http://127.0.0.1:$PORT
  PASSWORD=$(od -An -N16 -tx1 /dev/urandom | tr -d ' 
')
  curl -fsS -X POST -H 'content-type: application/json' -H "origin: $URL" -d "{\"name\":\"owner\",\"password\":\"$PASSWORD\",\"admin\":true}" "$URL/api/users" > /dev/null
  echo "the owner's account made"
  # Signed in once, as the page's form does: the settings and both switches are an administrator's while sign-in is on. The
  # cookie is read from the answer, not kept in a file: with MSYS_NO_PATHCONV, curl on Windows could not open a Git Bash path.
  COOKIE=$(curl -fsSi -d "username=owner&password=$PASSWORD" "$URL/signin" | sed -n 's/^[Ss]et-[Cc]ookie: \([^;]*\);.*/\1/p')
  # The libraries, as Settings adds them by their paths: the sample a Music library, the fixtures an Incoming one.
  curl -fsS -X PUT -H "cookie: $COOKIE" -H 'content-type: application/json' -H "origin: $URL" -d '{"sources":[{"id":"cratarr","kind":"cratarr","enabled":true,"libraries":[{"id":"/music","kind":"main"},{"id":"/fixtures/library","kind":"incoming"}],"values":{"folders":["/music","/fixtures/library"]}}]}'     "$URL/api/settings" > /dev/null
  echo "the sample and the fixtures added"
  curl -fsS -X PUT -H "cookie: $COOKIE" -H 'content-type: application/json' -d '{"enabled":false}' "$URL/api/settings/musicbrainz" > /dev/null
  echo "MusicBrainz switched off"
  curl -fsS -X PUT -H "cookie: $COOKIE" -H 'content-type: application/json' -d "{\"on\":false,\"password\":\"$PASSWORD\"}" "$URL/api/auth/required" > /dev/null
  echo "sign-in switched off"
fi
echo "up: http://127.0.0.1:$PORT"
