-- User data as 0.18.12 leaves it (FX18, beside `catalogue.sql`): FX01's after 0.17's step and 0.18's parts, each part's
-- report in `migration_report`, dumped whole. No accounts: a test makes its own.
CREATE TABLE added (album TEXT PRIMARY KEY, at INTEGER NOT NULL, origin TEXT NOT NULL);
CREATE TABLE album_complete (album TEXT PRIMARY KEY, at INTEGER NOT NULL, found TEXT, discs INTEGER, rule INTEGER NOT NULL DEFAULT 0) WITHOUT ROWID;
CREATE TABLE album_matches (album TEXT PRIMARY KEY, at INTEGER NOT NULL, found TEXT) WITHOUT ROWID;
INSERT INTO "album_matches" VALUES('al-1',1793900000,'{"release":"00000000-0000-4000-8000-000000000001","release_group":"00000000-0000-4000-8000-000000000101","title":"Tide Tables","artist":"Glass Harbour","artist_id":"00000000-0000-4000-8000-000000000201","year":2012,"certain":true,"why":"Tide Tables, 2012, CD · all 6 tracks within 2 s","tracks":[["01 Slack Water.flac","00000000-0000-4000-8000-000000000301","00000000-0000-4000-8000-000000000201"],["02 Neap.flac","00000000-0000-4000-8000-000000000302","00000000-0000-4000-8000-000000000201"],["03 Spring Tide.flac","00000000-0000-4000-8000-000000000303","00000000-0000-4000-8000-000000000201"],["04 Ebb.flac","00000000-0000-4000-8000-000000000304","00000000-0000-4000-8000-000000000201"],["05 Flood.flac","00000000-0000-4000-8000-000000000305","00000000-0000-4000-8000-000000000201"],["06 Low Water.flac","00000000-0000-4000-8000-000000000306","00000000-0000-4000-8000-000000000201"]],"lengths":[181,203,240,198,215,262]}');
INSERT INTO "album_matches" VALUES('al-10',1794700050,'{"release":"ABCDEF00-0000-4000-8000-000000000020","release_group":"ABCDEF00-0000-4000-8000-000000000120","title":"Ferry Lights","artist":"Kite Theory","artist_id":"00000000-0000-4000-8000-000000000203","year":2016,"certain":true,"why":"Ferry Lights, 2016, CD · all 2 tracks within 2 s","tracks":[],"lengths":[]}');
INSERT INTO "album_matches" VALUES('al-11',1794700150,'{"release":"abcdef00-0000-4000-8000-000000000020","release_group":"abcdef00-0000-4000-8000-000000000120","title":"Ferry Lights","artist":"Kite Theory","artist_id":"00000000-0000-4000-8000-000000000203","year":2016,"certain":true,"why":"Ferry Lights, 2016, CD · all 2 tracks within 2 s","tracks":[],"lengths":[]}');
INSERT INTO "album_matches" VALUES('al-12',1794800050,'{"release":"00000000-0000-4000-8000-000000000030","release_group":"ABCDEF00-0000-4000-8000-000000000130","title":"Undertow","artist":"Orbit Lane","artist_id":"00000000-0000-4000-8000-000000000205","year":2018,"certain":true,"why":"Undertow, 2018, Digital Media · all 3 tracks within 2 s","tracks":[],"lengths":[]}');
INSERT INTO "album_matches" VALUES('al-3',1793900000,'{"release":"00000000-0000-4000-8000-000000000003","release_group":"00000000-0000-4000-8000-000000000103","title":"Night Walks","artist":"Kite Theory","artist_id":"00000000-0000-4000-8000-000000000203","year":2020,"certain":false,"why":"Night Walks, 2020, Digital Media · 3 of 3 tracks within 5 s","tracks":[["01 Lamplight.mp3","00000000-0000-4000-8000-000000000311","00000000-0000-4000-8000-000000000203"],["02 Crossing.mp3","00000000-0000-4000-8000-000000000312","00000000-0000-4000-8000-000000000203"],["03 Home.mp3","00000000-0000-4000-8000-000000000313","00000000-0000-4000-8000-000000000203"]],"lengths":[200,null,187]}');
INSERT INTO "album_matches" VALUES('al-4',1793900000,NULL);
INSERT INTO "album_matches" VALUES('al-7',1794300000,'{"release":"00000000-0000-4000-8000-000000000007","release_group":"00000000-0000-4000-8000-000000000107","title":"Signal","artist":"Noor Field","artist_id":"00000000-0000-4000-8000-000000000202","year":2021,"certain":true,"why":"Signal, 2021, Digital Media · all 1 tracks within 2 s","tracks":[["01 Signal.flac","00000000-0000-4000-8000-000000000371","00000000-0000-4000-8000-000000000202"]],"lengths":[215]}');
INSERT INTO "album_matches" VALUES('al-7Qm2VxRb9KfPz3LcWnTd5h',1780000000,'{"release":"00000000-0000-4000-8000-000000000010","release_group":"00000000-0000-4000-8000-000000000110","title":"Junk Dates","artist":"Orbit Lane","artist_id":"00000000-0000-4000-8000-000000000205","year":2010,"certain":true,"why":"Junk Dates, 2010, CD · all 2 tracks within 2 s","tracks":[["01 Zero.flac","00000000-0000-4000-8000-000000000341",null],["02 One.flac","00000000-0000-4000-8000-000000000342",null]],"lengths":[180,175]}');
INSERT INTO "album_matches" VALUES('al-8',1794600050,'{"release":"00000000-0000-4000-8000-0000000');
INSERT INTO "album_matches" VALUES('al-9',1794600200,'{"release":"00000000-0000-4000-8000-000000000002","release_group":"00000000-0000-4000-8000-000000000102","title":"Two Rooms","artist":"Noor Field","artist_id":"00000000-0000-4000-8000-000000000202","year":2019,"certain":true,"why":"Two Rooms, 2019, CD · all 6 tracks within 2 s","tracks":[],"lengths":[]}');
CREATE TABLE album_review (album TEXT NOT NULL, folder INTEGER NOT NULL DEFAULT -1, base TEXT NOT NULL, state TEXT NOT NULL, at INTEGER NOT NULL, undo TEXT,
  name TEXT NOT NULL, album_artist TEXT NOT NULL, PRIMARY KEY (album, folder));
CREATE TABLE album_tags (album TEXT NOT NULL, tag TEXT NOT NULL, at INTEGER NOT NULL, PRIMARY KEY (album, tag)) WITHOUT ROWID;
CREATE TABLE annotation (
  user TEXT NOT NULL, item TEXT NOT NULL, kind TEXT NOT NULL, pid TEXT,
  play_count INTEGER NOT NULL DEFAULT 0, play_date INTEGER, rating INTEGER NOT NULL DEFAULT 0,
  starred INTEGER NOT NULL DEFAULT 0, starred_at INTEGER, own_count INTEGER NOT NULL DEFAULT 0, own_date INTEGER,
  PRIMARY KEY (user, item, kind)) WITHOUT ROWID;
CREATE TABLE app_queue (
  user TEXT NOT NULL, client TEXT NOT NULL, songs TEXT NOT NULL, current INTEGER, position_ms INTEGER NOT NULL DEFAULT 0,
  changed INTEGER NOT NULL, PRIMARY KEY (user, client)) WITHOUT ROWID;
CREATE TABLE artist_person (artist TEXT PRIMARY KEY, person TEXT, name TEXT, discogs INTEGER, at INTEGER NOT NULL DEFAULT 0) WITHOUT ROWID;
CREATE TABLE bandcamp_found (album TEXT PRIMARY KEY, at INTEGER NOT NULL, page TEXT) WITHOUT ROWID;
INSERT INTO "bandcamp_found" VALUES('00000000-0000-4000-8000-000000000101',1793900000,'https://glassharbour.bandcamp.com/album/tide-tables');
INSERT INTO "bandcamp_found" VALUES('00000000-0000-4000-8000-000000000111',1793950000,'https://glassharbour.bandcamp.com/album/harbour-lights');
INSERT INTO "bandcamp_found" VALUES('00000000-0000-4000-8000-000000000116',1793950900,'https://paperlantern.bandcamp.com/album/tape-club-long-player-paper-lantern');
INSERT INTO "bandcamp_found" VALUES('ABCDEF00-0000-4000-8000-000000000130',1794800100,'https://orbitlane.bandcamp.com/album/undertow');
INSERT INTO "bandcamp_found" VALUES('glassharbour|partialshore',1794600000,'https://glassharbour.bandcamp.com/album/partial-shore');
INSERT INTO "bandcamp_found" VALUES('kitetheory|nightwalksep',1793900000,'https://kitetheory.bandcamp.com/album/night-walks');
INSERT INTO "bandcamp_found" VALUES('kitetheory|undated',1793900000,NULL);
INSERT INTO "bandcamp_found" VALUES('noorfield|signal',1794300000,'https://noorfield.bandcamp.com/music');
INSERT INTO "bandcamp_found" VALUES('paperlantern|tapeclubafterhourspaperlantern',1793950800,'https://paperlantern.bandcamp.com/album/after-hours');
CREATE TABLE bookmark (
  user TEXT NOT NULL, item TEXT NOT NULL, pid TEXT, position_ms INTEGER NOT NULL, comment TEXT NOT NULL DEFAULT '',
  created INTEGER NOT NULL, changed INTEGER NOT NULL, changed_by TEXT,
  PRIMARY KEY (user, item)) WITHOUT ROWID;
CREATE TABLE change_at (
  account TEXT NOT NULL, kind TEXT NOT NULL, item TEXT NOT NULL, at INTEGER NOT NULL,
  PRIMARY KEY (account, kind, item)) WITHOUT ROWID;
CREATE TABLE change_log (
  rev INTEGER PRIMARY KEY AUTOINCREMENT, account TEXT NOT NULL, kind TEXT NOT NULL, item TEXT NOT NULL, op TEXT NOT NULL,
  at INTEGER NOT NULL, shared INTEGER NOT NULL DEFAULT 0, seen_by TEXT NOT NULL DEFAULT '', into_item TEXT);
INSERT INTO "change_log" VALUES(1,'','record','al-15','changed',1796728703043,1,'',NULL);
INSERT INTO "change_log" VALUES(2,'','record','al-16','changed',1796728703043,1,'',NULL);
INSERT INTO "change_log" VALUES(3,'','record','al-17','changed',1796728703043,1,'',NULL);
INSERT INTO "change_log" VALUES(4,'','record','al-18','changed',1796728703043,1,'',NULL);
INSERT INTO "change_log" VALUES(5,'','record','al-14','changed',1796728703043,1,'',NULL);
INSERT INTO "change_log" VALUES(6,'','record','al-20','changed',1796728703043,1,'',NULL);
INSERT INTO "change_log" VALUES(7,'','record','al-21','changed',1796728703043,1,'',NULL);
INSERT INTO "change_log" VALUES(8,'','record','al-22','changed',1796728703043,1,'',NULL);
INSERT INTO "change_log" VALUES(9,'','record','al-19','changed',1796728703043,1,'',NULL);
INSERT INTO "change_log" VALUES(10,'','record','al-2','changed',1796728703043,1,'',NULL);
INSERT INTO "change_log" VALUES(11,'','record','al-6','changed',1796728703043,1,'',NULL);
INSERT INTO "change_log" VALUES(12,'','record','al-10','changed',1796728703043,1,'',NULL);
INSERT INTO "change_log" VALUES(13,'','record','al-11','changed',1796728703043,1,'',NULL);
INSERT INTO "change_log" VALUES(14,'','record','al-12','changed',1796728703043,1,'',NULL);
INSERT INTO "change_log" VALUES(15,'','record','al-3','changed',1796728703043,1,'',NULL);
INSERT INTO "change_log" VALUES(16,'','record','al-4','changed',1796728703043,1,'',NULL);
INSERT INTO "change_log" VALUES(17,'','record','al-7','changed',1796728703043,1,'',NULL);
INSERT INTO "change_log" VALUES(18,'','record','al-8','changed',1796728703043,1,'',NULL);
INSERT INTO "change_log" VALUES(19,'','record','al-9','changed',1796728703043,1,'',NULL);
INSERT INTO "change_log" VALUES(20,'','record','al-5','changed',1796728703043,1,'',NULL);
INSERT INTO "change_log" VALUES(21,'','record','al-13','deleted',1796728703043,1,'',NULL);
INSERT INTO "change_log" VALUES(22,'','record','al-1','changed',1796728703043,1,'',NULL);
INSERT INTO "change_log" VALUES(23,'','artist','ar-2','changed',1796728703044,1,'',NULL);
INSERT INTO "change_log" VALUES(24,'','artist','ar-3','changed',1796728703044,1,'',NULL);
INSERT INTO "change_log" VALUES(25,'','artist','ar-5','changed',1796728703044,1,'',NULL);
INSERT INTO "change_log" VALUES(26,'','artist','ar-4','changed',1796728703044,1,'',NULL);
INSERT INTO "change_log" VALUES(27,'','artist','ar-1','changed',1796728703044,1,'',NULL);
INSERT INTO "change_log" VALUES(28,'','label','la-1','changed',1796728703046,1,'',NULL);
CREATE TABLE change_log_floor (one INTEGER PRIMARY KEY CHECK (one = 1), rev INTEGER NOT NULL);
CREATE TABLE change_log_kind_floor (kind TEXT PRIMARY KEY, rev INTEGER NOT NULL) WITHOUT ROWID;
CREATE TABLE classical_marks (album TEXT PRIMARY KEY, mark TEXT NOT NULL, at INTEGER NOT NULL) WITHOUT ROWID;
CREATE TABLE composer_keys (key TEXT PRIMARY KEY, name TEXT NOT NULL, alias_of TEXT, at INTEGER NOT NULL) WITHOUT ROWID;
CREATE TABLE discography (artist TEXT PRIMARY KEY, at INTEGER NOT NULL, groups TEXT NOT NULL) WITHOUT ROWID;
INSERT INTO "discography" VALUES('00000000-0000-4000-8000-000000000201',1793900000,'[{"id":"00000000-0000-4000-8000-000000000106","title":"Partial Shore","kind":"Album","year":2011,"genres":[],"date":"2011"},{"id":"00000000-0000-4000-8000-000000000101","title":"Tide Tables","kind":"Album","year":2012,"genres":["ambient","dub techno"],"date":"2012-03-05"},{"id":"00000000-0000-4000-8000-000000000111","title":"Harbour Lights","kind":"EP","year":2014,"genres":["ambient"],"date":"2014-06"},{"id":"00000000-0000-4000-8000-000000000112","title":"Deep Water","kind":"Album","year":2016,"genres":["ambient"],"date":"2016-09-30"}]');
INSERT INTO "discography" VALUES('00000000-0000-4000-8000-000000000202',1793900000,'[{"id":"00000000-0000-4000-8000-000000000102","title":"Two Rooms","kind":"Album","year":2019,"genres":["electronic"],"date":"2019-04-12"},{"id":"00000000-0000-4000-8000-000000000114","title":"Open Plan","kind":"Album","year":2023,"genres":["electronic","minimal"],"date":"2023-02-03"}]');
INSERT INTO "discography" VALUES('00000000-0000-4000-8000-000000000203',1780000000,'[{"id":"00000000-0000-4000-8000-000000000103","title":"Night Walks","kind":"EP","year":2020,"genres":[]},{"id":"00000000-0000-4000-8000-000000000113","title":"Paper Kites","kind":"Album","year":2018,"genres":[]}]');
INSERT INTO "discography" VALUES('00000000-0000-4000-8000-000000000204',1793950000,'[{"id":"00000000-0000-4000-8000-000000000115","title":"Lost Tapes","kind":"Album","year":1999,"genres":[],"date":"1999"},{"id":"00000000-0000-4000-8000-000000000116","title":"Long Player","kind":"Album","year":2015,"genres":["rock"],"date":"2015-05-01"}]');
CREATE TABLE discogs_facts (subject TEXT PRIMARY KEY, at INTEGER NOT NULL, facts TEXT) WITHOUT ROWID;
INSERT INTO "discogs_facts" VALUES('album:al-1',1793900000,'{"master":1000001,"release":2000001,"year":2012,"genres":["Electronic"],"styles":["Dub Techno","Ambient"],"labels":[{"name":"Low Tide Records","catno":"LTR-012"}],"credits":[{"name":"Glass Harbour","role":"Written-By"},{"name":"Pressing Plant Mastering","role":"Mastered By","tracks":"1 to 6"}],"url":"https://www.discogs.com/master/1000001"}');
INSERT INTO "discogs_facts" VALUES('album:al-2',1793900000,'{"master":null,"release":2000002,"year":2019,"genres":["Electronic"],"styles":["Minimal"],"labels":[{"name":"Not On Label (Noor Field Self-released)","catno":"none"}],"credits":[],"url":"https://www.discogs.com/release/2000002"}');
INSERT INTO "discogs_facts" VALUES('album:al-4',1793900000,'{"master":null,"release":2000003,"year":2020,"genres":["Electronic"],"styles":["Ambient"],"labels":[{"name":"Paper Lantern","catno":"PL-03"}],"credits":[],"url":"https://www.discogs.com/release/2000003"}');
INSERT INTO "discogs_facts" VALUES('album:al-5',1793900000,NULL);
INSERT INTO "discogs_facts" VALUES('album:al-6',1780000000,'{"master":1000006,"release":2000006,"year":2011,"genres":["Electronic"],"styles":["Ambient"],"labels":[{"name":"Low Tide Records","catno":"LTR-009"}],"credits":[],"url":"https://www.discogs.com/master/1000006"}');
INSERT INTO "discogs_facts" VALUES('rg:00000000-0000-4000-8000-000000000112',1793950000,'{"master":1000012,"release":2000012,"year":2016,"genres":["Electronic"],"styles":["Ambient"],"labels":[{"name":"Low Tide Records","catno":"LTR-020"}],"credits":[],"url":"https://www.discogs.com/master/1000012"}');
CREATE TABLE discogs_genres (album TEXT PRIMARY KEY, genres TEXT NOT NULL, at INTEGER NOT NULL) WITHOUT ROWID;
CREATE TABLE discogs_link_genres (link TEXT PRIMARY KEY, genres TEXT NOT NULL, at INTEGER NOT NULL) WITHOUT ROWID;
CREATE TABLE discogs_names (discogs INTEGER PRIMARY KEY, realname TEXT, aliases TEXT NOT NULL, at INTEGER NOT NULL);
CREATE TABLE discover_answer (
  user TEXT NOT NULL, album TEXT NOT NULL, artist TEXT NOT NULL, answer TEXT NOT NULL, at INTEGER NOT NULL, name TEXT, artist_name TEXT, year INTEGER, cover TEXT,
  PRIMARY KEY (user, album)) WITHOUT ROWID;
CREATE TABLE discover_around (user TEXT PRIMARY KEY, state TEXT NOT NULL) WITHOUT ROWID;
CREATE TABLE discover_found (user TEXT PRIMARY KEY, at INTEGER NOT NULL, found TEXT NOT NULL) WITHOUT ROWID;
CREATE TABLE excluded_artist (
           user TEXT NOT NULL, key TEXT NOT NULL, name TEXT NOT NULL, at INTEGER NOT NULL, records TEXT,
           PRIMARY KEY (user, key)) WITHOUT ROWID;
CREATE TABLE excluded_label (
           user TEXT NOT NULL, label TEXT NOT NULL, at INTEGER NOT NULL,
           PRIMARY KEY (user, label)) WITHOUT ROWID;
CREATE TABLE import_choices (source TEXT PRIMARY KEY, choice TEXT NOT NULL);
INSERT INTO "import_choices" VALUES('crates:favourites-in-conditions','1');
CREATE TABLE imported (
  account TEXT NOT NULL, source TEXT NOT NULL, server_user TEXT NOT NULL, kind TEXT NOT NULL, item TEXT NOT NULL,
  server_item TEXT, pid TEXT, plays INTEGER NOT NULL DEFAULT 0, played INTEGER, starred INTEGER NOT NULL DEFAULT 0,
  rating INTEGER NOT NULL DEFAULT 0, at INTEGER NOT NULL,
  PRIMARY KEY (account, source, server_user, kind, item)) WITHOUT ROWID;
CREATE TABLE intake_heard (album TEXT NOT NULL, folder INTEGER NOT NULL DEFAULT -1, at INTEGER NOT NULL, heard TEXT NOT NULL, PRIMARY KEY (album, folder)) WITHOUT ROWID;
CREATE TABLE kept_answer (
  user TEXT NOT NULL, key TEXT NOT NULL, asked TEXT NOT NULL, status INTEGER NOT NULL, kind TEXT, body BLOB NOT NULL,
  at INTEGER NOT NULL, PRIMARY KEY (user, key)) WITHOUT ROWID;
CREATE TABLE mb_releases (release TEXT PRIMARY KEY, found INTEGER NOT NULL, facts TEXT NOT NULL, at INTEGER NOT NULL) WITHOUT ROWID;
INSERT INTO "mb_releases" VALUES('00000000-0000-4000-8000-000000000001',1,'{"genres":["ambient","dub techno"],"discogs":["release:2000001","master:1000001"],"performers":[],"performed":false,"tracks":[],"with_parents":true}',1793900000);
INSERT INTO "mb_releases" VALUES('00000000-0000-4000-8000-000000000003',1,'{"genres":[],"discogs":["release:2000003"],"performers":[],"performed":false,"tracks":[],"with_parents":true}',1793900000);
INSERT INTO "mb_releases" VALUES('00000000-0000-4000-8000-000000000007',1,'{"genres":[],"discogs":[],"performers":[],"performed":false,"tracks":[],"with_parents":true}',1794300000);
INSERT INTO "mb_releases" VALUES('00000000-0000-4000-8000-000000000097',1,'{"genres":["amb',1794000000);
INSERT INTO "mb_releases" VALUES('00000000-0000-4000-8000-000000000098',1,'{"genres":[],"discogs":["release:2000098"],"performers":[],"performed":false,"tracks":[],"with_parents":true}',1794000000);
INSERT INTO "mb_releases" VALUES('00000000-0000-4000-8000-000000000099',0,'{}',1793900000);
CREATE TABLE mb_work_parents (work TEXT PRIMARY KEY, parent TEXT NOT NULL, title TEXT NOT NULL, number INTEGER, at INTEGER NOT NULL) WITHOUT ROWID;
CREATE TABLE mb_works (work TEXT PRIMARY KEY, title TEXT NOT NULL, composers TEXT NOT NULL, at INTEGER NOT NULL) WITHOUT ROWID;
CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
INSERT INTO "meta" VALUES('week_before_the_log','written');
INSERT INTO "meta" VALUES('step_018:library_ids','{}');
INSERT INTO "meta" VALUES('catalogue','1796728702588655375');
INSERT INTO "meta" VALUES('catalogue_top','44');
INSERT INTO "meta" VALUES('work_titles_from','1796728703 0 -8361132716489852102');
CREATE TABLE migration_report (part TEXT PRIMARY KEY, at INTEGER NOT NULL, report TEXT NOT NULL) WITHOUT ROWID;
INSERT INTO "migration_report" VALUES('018:artists',1796728702,'{"added":[],"entries":0,"lists":[]}');
INSERT INTO "migration_report" VALUES('018:crates',1796728702,'{"by name":0,"dismissed":0,"lists":[],"one":0,"seeds":[],"several":0}');
INSERT INTO "migration_report" VALUES('018:discogs',1796728702,'{"by name":0,"shown":0,"unshown":0}');
INSERT INTO "migration_report" VALUES('018:filters',1796728702,'{"dropped":[]}');
INSERT INTO "migration_report" VALUES('018:ghosts',1796728702,'{"ghosts":[]}');
INSERT INTO "migration_report" VALUES('018:journal',1796728702,'{"by name":0,"lists":[],"one":0,"several":0,"stale":[]}');
INSERT INTO "migration_report" VALUES('018:photos',1796728703,'{"by name":0,"files":0,"left":[],"rows":0,"shown":0,"unnamed":[],"unshown":0}');
INSERT INTO "migration_report" VALUES('018:pictures',1796728703,'{"copied":0,"moved":0,"several":[],"unclaimed":[]}');
INSERT INTO "migration_report" VALUES('018:playlist_keys',1796728703,'{"links":{"dropped":[],"moved":0},"pins":[]}');
INSERT INTO "migration_report" VALUES('018:preferences',1796728702,'{"by name":0,"lists":[],"one":0,"several":0}');
INSERT INTO "migration_report" VALUES('018:queues',1796728702,'{"resolved":[]}');
INSERT INTO "migration_report" VALUES('018:served',1796728703,'{"ghosts":[],"pairs":[]}');
INSERT INTO "migration_report" VALUES('018:stamps',1796728702,'{"by name":0,"resolved":0,"stamps":0}');
INSERT INTO "migration_report" VALUES('records',1794100000,'{"records":6,"copies":6,"tracks_merged":0,"bases_on_two_records":0,"artists":6,"shapes_moved":0,"shapes_left":0,"beats_moved":0,"beats_left":0,"tables":[],"unmatched":[{"what":"album_matches","count":1,"sample":["al-7Qm2VxRb9KfPz3LcWnTd5h"]}],"differed":[]}');
INSERT INTO "migration_report" VALUES('references',1796728702,'{"checked_by_hand":2,"confirmed":4,"counted_by_hand":4,"differed":[{"count":4,"sample":["al-11 discogs:release:2000020","al-9 musicbrainz:release:00000000-0000-4000-8000-000000000002","al-11 musicbrainz:release:abcdef00-0000-4000-8000-000000000020","al-4 discogs:release:2000003"],"what":"references: held by another record"},{"count":2,"sample":["al-6 musicbrainz:release:00000000-0000-4000-8000-000000000006","al-6 discogs:release:2000006"],"what":"references: a retired record''s"},{"count":0,"sample":[],"what":"references: taken from another record"}],"listed":10,"lists_to_read":4,"names_shared_by_several_records":[],"pages_for_requests":1,"records_found":3,"records_made_for":["8 Orbit Lane - Quiet Lanes","9 Tape Club - Nowhere Fast","11 Tape Club - After Hours"],"records_made_for_requests":3,"records_not_had":7,"requests_beside_owned_look_alikes":[],"requests_found_by_names":["7 Noor Field - Two Rooms -> Noor Field - Two Rooms","12 Paper Lantern - Tape Club - Long Player (Paper Lantern) -> Tape Club - Long Player"],"tables":[{"after":8,"before":8,"merged":0,"moved":7,"name":"record_references"},{"after":7,"before":7,"merged":0,"moved":6,"name":"links pasted"},{"after":37,"before":0,"merged":0,"moved":37,"name":"references"},{"after":10,"before":10,"merged":0,"moved":7,"name":"album_matches"},{"after":0,"before":0,"merged":0,"moved":0,"name":"files: musicbrainz"},{"after":5,"before":5,"merged":0,"moved":2,"name":"mb_releases"},{"after":5,"before":5,"merged":0,"moved":4,"name":"discogs_facts: albums"},{"after":4,"before":4,"merged":0,"moved":4,"name":"discography"},{"after":9,"before":9,"merged":0,"moved":5,"name":"bandcamp_found"},{"after":4,"before":4,"merged":0,"moved":3,"name":"confirmations"},{"after":12,"before":12,"merged":0,"moved":12,"name":"request"}],"unmatched":[{"count":0,"sample":[],"what":"record_references"},{"count":1,"sample":["al-12"],"what":"record_references: not read"},{"count":1,"sample":["al-5 https://musicbrainz.org/release/00000000-0000-4000-8000-00000000000"],"what":"links pasted: naming no reference"},{"count":1,"sample":["al-7Qm2VxRb9KfPz3LcWnTd5h"],"what":"album_matches"},{"count":1,"sample":["al-4"],"what":"album_matches: nothing found"},{"count":1,"sample":["al-8"],"what":"album_matches: not read"},{"count":1,"sample":["00000000-0000-4000-8000-000000000098"],"what":"mb_releases"},{"count":1,"sample":["00000000-0000-4000-8000-000000000007"],"what":"mb_releases: no Discogs link"},{"count":1,"sample":["00000000-0000-4000-8000-000000000097"],"what":"mb_releases: not read"},{"count":0,"sample":[],"what":"discogs_facts: albums"},{"count":1,"sample":["album:al-5"],"what":"discogs_facts: albums: nothing found"},{"count":0,"sample":[],"what":"discography"},{"count":0,"sample":[],"what":"discography: a name two ids share"},{"count":0,"sample":[],"what":"bandcamp_found"},{"count":1,"sample":["kitetheory|undated"],"what":"bandcamp_found: a miss"},{"count":1,"sample":["noorfield|signal"],"what":"bandcamp_found: no album page"},{"count":1,"sample":["paperlantern|tapeclubafterhourspaperlantern"],"what":"bandcamp_found: a request''s, its record made by the requests part"},{"count":1,"sample":["glassharbour|partialshore"],"what":"bandcamp_found: several records"},{"count":1,"sample":["al-5 bandcamp"],"what":"confirmations: no reference"},{"count":0,"sample":[],"what":"request"}],"want_covers_dropped":["7 https://example.org/covers/two-rooms.jpg","8 https://example.org/covers/quiet-lanes.jpg"]}');
INSERT INTO "migration_report" VALUES('references: the doubles of one name folded',1796728702,'{"differed":[],"folded":[],"tables":[],"unmatched":[]}');
INSERT INTO "migration_report" VALUES('requests: 0.16''s covers that fail',1796728702,'{"request_covers_dropped":["7 https://example.org/covers/two-rooms.jpg","8 https://example.org/covers/quiet-lanes.jpg"]}');
INSERT INTO "migration_report" VALUES('requests: 0.16''s word on Soulseek',1796728702,'{"cleared":4}');
INSERT INTO "migration_report" VALUES('sources'' holds',1796728702,'{"holds":[],"moved":0}');
CREATE TABLE original_years (release TEXT PRIMARY KEY, year INTEGER, at INTEGER NOT NULL) WITHOUT ROWID;
CREATE TABLE play_queue (
  user TEXT PRIMARY KEY, songs TEXT NOT NULL, current TEXT, position_ms INTEGER NOT NULL DEFAULT 0,
  changed INTEGER NOT NULL, changed_by TEXT);
CREATE TABLE play_seen (id TEXT PRIMARY KEY, at INTEGER NOT NULL) WITHOUT ROWID;
CREATE TABLE playlist (
  id TEXT PRIMARY KEY, owner TEXT NOT NULL, name TEXT NOT NULL, shared INTEGER NOT NULL DEFAULT 0,
  created INTEGER NOT NULL, changed INTEGER NOT NULL, gone INTEGER) WITHOUT ROWID;
CREATE TABLE playlist_import (one INTEGER PRIMARY KEY CHECK (one = 1), at INTEGER NOT NULL, found INTEGER NOT NULL);
CREATE TABLE playlist_item (
  playlist TEXT NOT NULL, entry TEXT NOT NULL, n INTEGER, line TEXT NOT NULL, track TEXT, added INTEGER,
  placed INTEGER NOT NULL DEFAULT 0, gone INTEGER, after TEXT, pid TEXT, PRIMARY KEY (playlist, entry)) WITHOUT ROWID;
CREATE TABLE playlist_moved (old TEXT PRIMARY KEY, id TEXT NOT NULL) WITHOUT ROWID;
CREATE TABLE playlist_op (account TEXT NOT NULL, op_id TEXT NOT NULL, at INTEGER NOT NULL, why TEXT,
  PRIMARY KEY (account, op_id)) WITHOUT ROWID;
CREATE TABLE plays (
  user TEXT NOT NULL, song TEXT NOT NULL, pid TEXT, at INTEGER NOT NULL, heard_secs REAL, length_secs REAL,
  ended TEXT NOT NULL, counted INTEGER NOT NULL, player TEXT, output TEXT, context TEXT, event TEXT, followed INTEGER NOT NULL DEFAULT 0);
CREATE TABLE preference (
  account TEXT NOT NULL, key TEXT NOT NULL, value TEXT NOT NULL, changed INTEGER NOT NULL,
  PRIMARY KEY (account, key)) WITHOUT ROWID;
CREATE TABLE record_overrides (album TEXT NOT NULL, field TEXT NOT NULL, value TEXT NOT NULL, at INTEGER NOT NULL,
  PRIMARY KEY (album, field)) WITHOUT ROWID;
CREATE TABLE record_references (album TEXT PRIMARY KEY, chosen TEXT NOT NULL) WITHOUT ROWID;
INSERT INTO "record_references" VALUES('al-1','{"counting":"musicbrainz","by_hand":false,"links":{},"confirmed":["musicbrainz"]}');
INSERT INTO "record_references" VALUES('al-10','{"counting":null,"by_hand":false,"links":{"discogs":"https://www.discogs.com/release/2000020-Kite-Theory-Ferry-Lights"},"confirmed":[]}');
INSERT INTO "record_references" VALUES('al-11','{"counting":null,"by_hand":false,"links":{"discogs":"https://www.discogs.com/release/2000020"},"confirmed":[]}');
INSERT INTO "record_references" VALUES('al-12','{"counting":"musicbrainz","by_hand":tr');
INSERT INTO "record_references" VALUES('al-2','{"counting":"discogs","by_hand":true,"links":{"discogs":"https://www.discogs.com/release/2000002-Noor-Field-Two-Rooms","musicbrainz":"https://musicbrainz.org/release/00000000-0000-4000-8000-000000000002"},"confirmed":[]}');
INSERT INTO "record_references" VALUES('al-3','{"counting":null,"by_hand":false,"links":{},"confirmed":["bandcamp"]}');
INSERT INTO "record_references" VALUES('al-5','{"counting":"acoustid","by_hand":false,"links":{"discogs":"https://www.discogs.com/master/view/1000005","musicbrainz":"https://musicbrainz.org/release/00000000-0000-4000-8000-00000000000"},"confirmed":["bandcamp"]}');
INSERT INTO "record_references" VALUES('al-6','{"counting":"musicbrainz","by_hand":true,"links":{"musicbrainz":"https://musicbrainz.org/release/00000000-0000-4000-8000-000000000006"},"confirmed":["discogs"]}');
CREATE TABLE refusals (key TEXT PRIMARY KEY, at INTEGER NOT NULL, times INTEGER NOT NULL) WITHOUT ROWID;
CREATE TABLE related_artists (artist TEXT PRIMARY KEY, at INTEGER NOT NULL, found TEXT NOT NULL) WITHOUT ROWID;
INSERT INTO "related_artists" VALUES('00000000-0000-4000-8000-000000000201',1793950000,'{"at":1793950000,"artists":[{"name":"Tape Club","mbid":"00000000-0000-4000-8000-000000000204","why":["Listened alongside"],"score":1.0},{"name":"Kite Theory","mbid":"00000000-0000-4000-8000-000000000203","why":["Worked together"],"score":0.6}]}');
CREATE TABLE release_types (key TEXT PRIMARY KEY, primary_type TEXT, secondary TEXT NOT NULL, at INTEGER NOT NULL, rule INTEGER NOT NULL DEFAULT 0) WITHOUT ROWID;
CREATE TABLE renumber_matched (album TEXT PRIMARY KEY, at INTEGER NOT NULL) WITHOUT ROWID;
CREATE TABLE request (
  id INTEGER PRIMARY KEY AUTOINCREMENT, user TEXT NOT NULL, album_key TEXT NOT NULL, artist_key TEXT NOT NULL,
  release_group TEXT, album TEXT NOT NULL, artist TEXT NOT NULL, year INTEGER, cover TEXT,
  at INTEGER NOT NULL, status TEXT NOT NULL, reason TEXT, decided_by TEXT, decided_at INTEGER, fetched TEXT, record INTEGER);
INSERT INTO "request" VALUES(1,'ann','00000000-0000-4000-8000-000000000112','glass harbour','00000000-0000-4000-8000-000000000112','Deep Water','Glass Harbour',2016,'/api/covers/release-group/00000000-0000-4000-8000-000000000112',1793950000,'approved',NULL,'ann',1793950000,'Soulseek searches for it',15);
INSERT INTO "request" VALUES(2,'bob','00000000-0000-4000-8000-000000000111','glass harbour','00000000-0000-4000-8000-000000000111','Harbour Lights','Glass Harbour',2014,'/api/covers/release-group/00000000-0000-4000-8000-000000000111',1793950100,'approved',NULL,'ann',1793960000,'Soulseek searches for it',14);
INSERT INTO "request" VALUES(3,'bob','00000000-0000-4000-8000-000000000113','kite theory','00000000-0000-4000-8000-000000000113','Paper Kites','Kite Theory',2018,'/api/covers/release-group/00000000-0000-4000-8000-000000000113',1793950200,'approved',NULL,'ann',1793960000,'Soulseek searches for it',17);
INSERT INTO "request" VALUES(4,'ann','00000000-0000-4000-8000-000000000114','noor field','00000000-0000-4000-8000-000000000114','Open Plan','Noor Field',2023,'/api/covers/release-group/00000000-0000-4000-8000-000000000114',1793950300,'approved',NULL,'ann',1793950300,'Soulseek searches for it',16);
INSERT INTO "request" VALUES(5,'ann','00000000-0000-4000-8000-000000000115','tape club','00000000-0000-4000-8000-000000000115','Lost Tapes','Tape Club',1999,NULL,1793950400,'approved',NULL,'ann',1793950400,'Soulseek searches for it',18);
INSERT INTO "request" VALUES(6,'ann','00000000-0000-4000-8000-000000000101','glass harbour','00000000-0000-4000-8000-000000000101','Tide Tables','Glass Harbour',2012,'/api/covers/release-group/00000000-0000-4000-8000-000000000101',1700000000,'approved',NULL,'ann',1700000000,'Lidarr added it and is looking for it',1);
INSERT INTO "request" VALUES(7,'bob','noorfield|tworooms','noor field',NULL,'Two Rooms','Noor Field',2019,NULL,1750000000,'delivered',NULL,'ann',1796728703,NULL,9);
INSERT INTO "request" VALUES(8,'bob','orbitlane|quietlanes','orbit lane',NULL,'Quiet Lanes','Orbit Lane',2017,NULL,1793950500,'approved',NULL,'ann',1793960000,NULL,20);
INSERT INTO "request" VALUES(9,'ann','tapeclub|nowherefast','tape club',NULL,'Nowhere Fast','Tape Club',NULL,NULL,1793950600,'cancelled',NULL,NULL,NULL,NULL,21);
INSERT INTO "request" VALUES(10,'bob','00000000-0000-4000-8000-000000000116','tape club','00000000-0000-4000-8000-000000000116','Long Player','Tape Club',2015,'/api/covers/release-group/00000000-0000-4000-8000-000000000116',1793950700,'approved',NULL,'ann',1793950700,'Soulseek searches for it',19);
INSERT INTO "request" VALUES(11,'bob','paperlantern|tapeclubafterhourspaperlantern','paper lantern',NULL,'Tape Club - After Hours (Paper Lantern)','Paper Lantern',2020,NULL,1793950800,'approved',NULL,'ann',1793950800,NULL,22);
INSERT INTO "request" VALUES(12,'ann','paperlantern|tapeclublongplayerpaperlantern','paper lantern',NULL,'Tape Club - Long Player (Paper Lantern)','Paper Lantern',2015,NULL,1793950900,'approved',NULL,'ann',1793950900,NULL,19);
CREATE TABLE rg_covers (rg TEXT PRIMARY KEY, url TEXT, at INTEGER NOT NULL) WITHOUT ROWID;
CREATE TABLE scrobble_queue (
  id INTEGER PRIMARY KEY, user TEXT NOT NULL, target TEXT NOT NULL, song TEXT NOT NULL, at INTEGER NOT NULL,
  tries INTEGER NOT NULL DEFAULT 0, next INTEGER NOT NULL DEFAULT 0, why TEXT, named TEXT);
CREATE TABLE scrobble_seen (
  user TEXT NOT NULL, id TEXT NOT NULL, at INTEGER NOT NULL, PRIMARY KEY (user, id)) WITHOUT ROWID;
CREATE TABLE scrobble_target (
  user TEXT NOT NULL, target TEXT NOT NULL, name TEXT NOT NULL, secret TEXT NOT NULL, broken TEXT, at INTEGER NOT NULL, off INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY (user, target)) WITHOUT ROWID;
CREATE TABLE track_words (track TEXT NOT NULL, kind TEXT NOT NULL, words TEXT NOT NULL, at INTEGER NOT NULL,
  PRIMARY KEY (track, kind)) WITHOUT ROWID;
CREATE TABLE user_settings (user TEXT PRIMARY KEY, version INTEGER NOT NULL, settings TEXT NOT NULL, at INTEGER NOT NULL);
CREATE TABLE visual_limits (
  user TEXT PRIMARY KEY, version INTEGER NOT NULL, limits TEXT NOT NULL, at INTEGER NOT NULL);
CREATE TABLE visual_rating (
  user TEXT NOT NULL, at INTEGER NOT NULL, a TEXT NOT NULL, b TEXT NOT NULL, choice TEXT NOT NULL, track TEXT,
  context TEXT);
CREATE TABLE visual_snapshot (
  user TEXT NOT NULL, id TEXT NOT NULL, name TEXT NOT NULL, settings TEXT NOT NULL, created INTEGER NOT NULL, picture TEXT,
  PRIMARY KEY (user, id));
CREATE TABLE visual_thumb (user TEXT NOT NULL, at INTEGER NOT NULL, thumb TEXT NOT NULL, body TEXT NOT NULL);
CREATE TABLE words (
  subject TEXT NOT NULL, source TEXT NOT NULL, word TEXT NOT NULL, kind TEXT NOT NULL, weight REAL NOT NULL, at INTEGER NOT NULL,
  PRIMARY KEY (subject, source, word)) WITHOUT ROWID;
CREATE TABLE words_asked (subject TEXT NOT NULL, source TEXT NOT NULL, at INTEGER NOT NULL, ok INTEGER NOT NULL,
  PRIMARY KEY (subject, source)) WITHOUT ROWID;
CREATE TABLE work_titles (song TEXT PRIMARY KEY, work TEXT NOT NULL, title TEXT NOT NULL) WITHOUT ROWID;
CREATE INDEX annotation_starred ON annotation (user, kind, starred, starred_at);
CREATE INDEX annotation_played ON annotation (user, kind, play_date);
CREATE INDEX annotation_plays ON annotation (user, kind, play_count);
CREATE INDEX annotation_pid ON annotation (pid);
CREATE INDEX album_review_by_base ON album_review (base);
CREATE INDEX imported_pid ON imported (pid);
CREATE INDEX bookmark_pid ON bookmark (pid);
CREATE INDEX plays_by_user ON plays (user, at);
CREATE UNIQUE INDEX plays_by_event ON plays (event) WHERE event IS NOT NULL;
CREATE INDEX scrobble_queue_due ON scrobble_queue (next, at);
CREATE INDEX request_status ON request (status, at);
CREATE INDEX album_tags_by_tag ON album_tags (tag, album);
CREATE INDEX play_seen_at ON play_seen (at);
CREATE INDEX kept_answer_at ON kept_answer (at);
CREATE INDEX playlist_op_at ON playlist_op (at);
CREATE UNIQUE INDEX change_log_one ON change_log (account, kind, item, seen_by);
CREATE UNIQUE INDEX playlist_named ON playlist (owner, name) WHERE gone IS NULL;
CREATE INDEX playlist_item_gone ON playlist_item (gone);
CREATE INDEX scrobble_seen_at ON scrobble_seen (at);
CREATE INDEX annotation_own_played ON annotation (user, kind, own_date);
CREATE INDEX request_record ON request (record);
CREATE UNIQUE INDEX request_open_once ON request (user, record) WHERE record IS NOT NULL AND status IN ('pending', 'approved');
CREATE TRIGGER record_logged_record_overrides_insert AFTER INSERT ON record_overrides WHEN (NEW.album GLOB 'al-[0-9]*' AND NOT substr(NEW.album, 4) GLOB '*[^0-9]*') BEGIN DELETE FROM change_log WHERE account = '' AND kind = 'record' AND item = NEW.album AND seen_by = '';
         INSERT INTO change_log (account, kind, item, op, at, shared) VALUES ('', 'record', NEW.album, 'changed', CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER), 1); END;
CREATE TRIGGER record_logged_record_overrides_delete AFTER DELETE ON record_overrides WHEN (OLD.album GLOB 'al-[0-9]*' AND NOT substr(OLD.album, 4) GLOB '*[^0-9]*') BEGIN DELETE FROM change_log WHERE account = '' AND kind = 'record' AND item = OLD.album AND seen_by = '';
         INSERT INTO change_log (account, kind, item, op, at, shared) VALUES ('', 'record', OLD.album, 'changed', CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER), 1); END;
CREATE TRIGGER record_logged_record_overrides_update AFTER UPDATE ON record_overrides WHEN (NEW.album GLOB 'al-[0-9]*' AND NOT substr(NEW.album, 4) GLOB '*[^0-9]*') AND (OLD.field IS NOT NEW.field OR OLD.value IS NOT NEW.value) BEGIN DELETE FROM change_log WHERE account = '' AND kind = 'record' AND item = NEW.album AND seen_by = '';
         INSERT INTO change_log (account, kind, item, op, at, shared) VALUES ('', 'record', NEW.album, 'changed', CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER), 1); END;
CREATE TRIGGER record_logged_album_review_insert AFTER INSERT ON album_review WHEN (NEW.album GLOB 'al-[0-9]*' AND NOT substr(NEW.album, 4) GLOB '*[^0-9]*') BEGIN DELETE FROM change_log WHERE account = '' AND kind = 'record' AND item = NEW.album AND seen_by = '';
         INSERT INTO change_log (account, kind, item, op, at, shared) VALUES ('', 'record', NEW.album, 'changed', CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER), 1); END;
CREATE TRIGGER record_logged_album_review_delete AFTER DELETE ON album_review WHEN (OLD.album GLOB 'al-[0-9]*' AND NOT substr(OLD.album, 4) GLOB '*[^0-9]*') BEGIN DELETE FROM change_log WHERE account = '' AND kind = 'record' AND item = OLD.album AND seen_by = '';
         INSERT INTO change_log (account, kind, item, op, at, shared) VALUES ('', 'record', OLD.album, 'changed', CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER), 1); END;
CREATE TRIGGER record_logged_album_review_update AFTER UPDATE ON album_review WHEN (NEW.album GLOB 'al-[0-9]*' AND NOT substr(NEW.album, 4) GLOB '*[^0-9]*') AND (OLD.folder IS NOT NEW.folder OR OLD.state IS NOT NEW.state OR OLD.undo IS NOT NEW.undo) BEGIN DELETE FROM change_log WHERE account = '' AND kind = 'record' AND item = NEW.album AND seen_by = '';
         INSERT INTO change_log (account, kind, item, op, at, shared) VALUES ('', 'record', NEW.album, 'changed', CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER), 1); END;
CREATE TRIGGER record_logged_intake_heard_insert AFTER INSERT ON intake_heard WHEN (NEW.album GLOB 'al-[0-9]*' AND NOT substr(NEW.album, 4) GLOB '*[^0-9]*') BEGIN DELETE FROM change_log WHERE account = '' AND kind = 'record' AND item = NEW.album AND seen_by = '';
         INSERT INTO change_log (account, kind, item, op, at, shared) VALUES ('', 'record', NEW.album, 'changed', CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER), 1); END;
CREATE TRIGGER record_logged_intake_heard_delete AFTER DELETE ON intake_heard WHEN (OLD.album GLOB 'al-[0-9]*' AND NOT substr(OLD.album, 4) GLOB '*[^0-9]*') BEGIN DELETE FROM change_log WHERE account = '' AND kind = 'record' AND item = OLD.album AND seen_by = '';
         INSERT INTO change_log (account, kind, item, op, at, shared) VALUES ('', 'record', OLD.album, 'changed', CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER), 1); END;
CREATE TRIGGER record_logged_intake_heard_update AFTER UPDATE ON intake_heard WHEN (NEW.album GLOB 'al-[0-9]*' AND NOT substr(NEW.album, 4) GLOB '*[^0-9]*') AND (OLD.folder IS NOT NEW.folder OR OLD.heard IS NOT NEW.heard) BEGIN DELETE FROM change_log WHERE account = '' AND kind = 'record' AND item = NEW.album AND seen_by = '';
         INSERT INTO change_log (account, kind, item, op, at, shared) VALUES ('', 'record', NEW.album, 'changed', CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER), 1); END;
DELETE FROM "sqlite_sequence";
INSERT INTO "sqlite_sequence" VALUES('request',12);
INSERT INTO "sqlite_sequence" VALUES('change_log',28);
