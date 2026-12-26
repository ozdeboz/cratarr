# How to back up Cratarr's data

Everything Cratarr keeps, apart from your music, is in its [data folder](../reference/configuration.md#the-data-folder). Back
it up regularly, and always before you update Cratarr: data still moves between versions. Your music folders need their own
backup.

## Steps

1. **Stop Cratarr:** `docker compose stop cratarr`. A database copied while it is being written can be a broken copy
   ([SQLite's own warning](https://www.sqlite.org/howtocorrupt.html#_backup_or_restore_while_a_transaction_is_active)).

2. **Copy the whole data folder**, for example `tar -czf cratarr-data-$(date +%F).tar.gz -C /srv cratarr` for a data folder at
   `/srv/cratarr`. The copy holds secrets (`settings.json`): keep it where only you can read it. `library.sqlite` can be left
   out ([the data folder](../reference/configuration.md#the-data-folder)).

3. **Start Cratarr again:** `docker compose start cratarr`.

## Restoring

Stop Cratarr, put the data folder back whole, and start the same version of Cratarr that the copy was made with. A newer version
upgrades it on its first start.

From 0.21, an update also makes a copy of its own before its first change, beside the data folder
([SRV-14](../reference/spec/server.md#srv-14-a-copy-before-the-first-change-and-the-way-back)). That copy is for going back
from a failed update; it does not replace a backup on another disk.
