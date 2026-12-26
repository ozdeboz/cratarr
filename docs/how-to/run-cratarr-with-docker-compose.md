# How to run Cratarr with Docker Compose

For a server that keeps running: Cratarr in a container that starts again by itself, your music mounted writable, and its data
kept in one folder you back up. What each port, mount and variable takes is in the [configuration](../reference/configuration.md).

## Before you start

- Docker with Compose on the server that holds your music.
- Cratarr's image. There is no published release yet: build it from the repository (`docker build -t cratarr .` in a clone).
  Once releases are published, the image is `ghcr.io/ozdeboz/cratarr:latest`.

## Steps

1. **Find the user that owns your music files**, for example with `stat -c '%u:%g' /srv/music`. Cratarr runs as that user and
   group ([user](../reference/configuration.md#user)).

2. **Choose the mounts.** Cratarr changes your music folders: Keep moves a record from Incoming into a main library, and what you
   change in a record is written into its files ([0092](../decisions/0092-one-way-to-change-files.md)). So:

   - Mount the folder that holds your music folders (a main library, Incoming, ...) writable, as one mount. A move between them
     is then a rename: instant, with nothing copied ([0010](../decisions/0010-writable-libraries.md)).
   - When that folder also holds other media, mount it read-only and each music folder over it writable
     (`/srv/media:/media:ro`, then `/srv/media/Music:/media/Music`). A move then copies the record first.
   - Give the data folder a mount of its own: it holds the settings and databases.

3. **Write `compose.yaml`:**

   ```yaml
   services:
     cratarr:
       image: cratarr                 # ghcr.io/ozdeboz/cratarr:latest once releases are published
       user: "1000:1000"              # the user and group that own your music files
       ports:
         - "8080:8080"                # the web app, Cratarr's API and OpenSubsonic (/rest)
         - "1704:1704"                # playing in step, for players on your network
       volumes:
         - /srv/music:/music          # writable: the folder that holds your music folders
         - /srv/cratarr:/data         # settings and databases: back it up
       mem_limit: 1024m
       restart: unless-stopped
   ```

   For the memory limit: on a library of about 31,000 tracks, Cratarr's own memory stayed under 525 MB for 99% of a month, with
   short peaks above it, and a container's limit also counts the cache of the files it reads. About 1 GB suits a library that
   size.

4. **Start it:** `docker compose up -d`.

5. **Make the first account at once,** at `http://<your server>:8080`. Until it exists, anyone who reaches the server can make
   it and act as its owner ([signing in](../reference/api.md#signing-in)). Make it before the server can be reached from outside
   your home.

6. **Choose your music folder** in Settings → Libraries. Cratarr reads it once (covers, waveforms, tempo, loudness), and plays
   while it does.

## Next

- [Reach Cratarr from outside your home](reach-cratarr-from-outside-your-home.md), behind a reverse proxy with HTTPS.
- [Back up Cratarr's data](back-up-cratarrs-data.md).
- [Add analysis from AudioMuse-AI or Beat This!](add-analysis-from-audiomuse-ai-or-beat-this.md), both optional.
