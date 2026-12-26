-- A catalogue as 0.18.12 leaves it (FX18, written down as 0093 keeps no binaries in git): FX01's (`tests/fixtures/0.16`)
-- started once on the 0.18.12 image, offline with no music source, so its first start ran 0.17's step and 0.18's parts as
-- production's did, then dumped whole (sqlite3's iterdump, BEGIN and COMMIT left out: `data_0_18` wraps it). Every 0.17 and
-- 0.18 mark is set: 0.20 opens it as an upgrade (SRV-9). Its rows are FX01's made-up ones, as the steps left them.
CREATE TABLE album_moved (
  old TEXT NOT NULL, form TEXT NOT NULL, record INTEGER NOT NULL, folder INTEGER, rank INTEGER NOT NULL,
  PRIMARY KEY (old, form, record)) WITHOUT ROWID;
CREATE TABLE analysis (
  folder INTEGER NOT NULL, rel TEXT NOT NULL, size INTEGER NOT NULL, mtime INTEGER NOT NULL, version INTEGER NOT NULL,
  duration_secs REAL, loudness_lufs REAL, track_gain_db REAL, track_peak REAL, bpm REAL, bpm_confidence REAL,
  waveform BLOB, blocks TEXT, analysed_at INTEGER NOT NULL, complete INTEGER, four REAL,
  PRIMARY KEY (folder, rel)) WITHOUT ROWID;
CREATE TABLE analysis_band_wave (
  folder INTEGER NOT NULL, rel TEXT NOT NULL, form INTEGER NOT NULL, band_wave BLOB NOT NULL,
  PRIMARY KEY (folder, rel));
CREATE TABLE analysis_failed (
  folder INTEGER NOT NULL, rel TEXT NOT NULL, work TEXT NOT NULL, size INTEGER NOT NULL, mtime INTEGER NOT NULL, version INTEGER NOT NULL,
  PRIMARY KEY (folder, rel, work)) WITHOUT ROWID;
CREATE TABLE analysis_shape (
  folder INTEGER NOT NULL, rel TEXT NOT NULL, waveform BLOB, blocks BLOB, beats BLOB, bands BLOB, beats_by INTEGER, band_wave BLOB, spectrum BLOB,
  PRIMARY KEY (folder, rel));
CREATE TABLE artist_joins (change INTEGER PRIMARY KEY, data TEXT NOT NULL);
CREATE TABLE artist_list_ids (
  artist INTEGER NOT NULL, source TEXT NOT NULL, kind TEXT NOT NULL, value TEXT NOT NULL, how TEXT NOT NULL, at INTEGER NOT NULL,
  PRIMARY KEY (artist, source, kind, value)) WITHOUT ROWID;
CREATE TABLE artist_list_reads (artist INTEGER NOT NULL, source TEXT NOT NULL, at INTEGER NOT NULL, PRIMARY KEY (artist, source)) WITHOUT ROWID;
INSERT INTO "artist_list_reads" VALUES(1,'musicbrainz',1793900000);
INSERT INTO "artist_list_reads" VALUES(2,'musicbrainz',1793900000);
INSERT INTO "artist_list_reads" VALUES(3,'musicbrainz',1780000000);
INSERT INTO "artist_list_reads" VALUES(4,'musicbrainz',1793950000);
CREATE TABLE artist_master_rows (
  artist INTEGER NOT NULL, master INTEGER NOT NULL, title TEXT NOT NULL, year INTEGER, cover TEXT, at INTEGER NOT NULL, tried INTEGER,
  PRIMARY KEY (artist, master)) WITHOUT ROWID;
CREATE TABLE artist_moved (old TEXT PRIMARY KEY, id INTEGER NOT NULL) WITHOUT ROWID;
CREATE TABLE artist_numbers (artist INTEGER PRIMARY KEY, key TEXT NOT NULL, number INTEGER NOT NULL);
INSERT INTO "artist_numbers" VALUES(1,'glass harbour',1);
INSERT INTO "artist_numbers" VALUES(2,'noor field',1);
INSERT INTO "artist_numbers" VALUES(3,'kite theory',1);
INSERT INTO "artist_numbers" VALUES(4,'tape club',1);
INSERT INTO "artist_numbers" VALUES(5,'orbit lane',1);
CREATE TABLE artist_numbers_given (key TEXT NOT NULL, number INTEGER NOT NULL, artist INTEGER NOT NULL, PRIMARY KEY (key, number)) WITHOUT ROWID;
INSERT INTO "artist_numbers_given" VALUES('glass harbour',1,1);
INSERT INTO "artist_numbers_given" VALUES('kite theory',1,3);
INSERT INTO "artist_numbers_given" VALUES('noor field',1,2);
INSERT INTO "artist_numbers_given" VALUES('orbit lane',1,5);
INSERT INTO "artist_numbers_given" VALUES('tape club',1,4);
CREATE TABLE artist_owed (n INTEGER PRIMARY KEY AUTOINCREMENT, artist INTEGER NOT NULL);
CREATE TABLE artist_relations (
  artist INTEGER NOT NULL, kind TEXT NOT NULL, ref TEXT NOT NULL, name TEXT NOT NULL, past INTEGER NOT NULL DEFAULT 0,
  source TEXT NOT NULL, at INTEGER NOT NULL, namesake INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY (artist, kind, ref, source)) WITHOUT ROWID;
CREATE TABLE artist_rows (
  artist INTEGER NOT NULL, source TEXT NOT NULL, ref_kind TEXT NOT NULL, ref_value TEXT NOT NULL,
  title TEXT NOT NULL, year INTEGER, kind TEXT, released TEXT, genres TEXT, cover TEXT, also TEXT NOT NULL DEFAULT '', at INTEGER NOT NULL,
  PRIMARY KEY (artist, source, ref_kind, ref_value)) WITHOUT ROWID;
INSERT INTO "artist_rows" VALUES(1,'musicbrainz','release-group','00000000-0000-4000-8000-000000000106','Partial Shore',2011,'album','2011',NULL,NULL,'',1793900000);
CREATE TABLE artist_said (
  artist INTEGER NOT NULL, source TEXT NOT NULL, name TEXT, at INTEGER NOT NULL, read_at INTEGER NOT NULL, who TEXT, change INTEGER,
  PRIMARY KEY (artist, source)) WITHOUT ROWID;
CREATE TABLE artists (
  id INTEGER PRIMARY KEY AUTOINCREMENT, born INTEGER NOT NULL, name TEXT NOT NULL, sort TEXT, key TEXT NOT NULL, merged_into INTEGER);
INSERT INTO "artists" VALUES(1,1793900000,'Glass Harbour',NULL,'glass harbour',NULL);
INSERT INTO "artists" VALUES(2,1793900000,'Noor Field',NULL,'noor field',NULL);
INSERT INTO "artists" VALUES(3,1780000000,'Kite Theory',NULL,'kite theory',NULL);
INSERT INTO "artists" VALUES(4,1793950000,'Tape Club',NULL,'tape club',NULL);
INSERT INTO "artists" VALUES(5,1793950500,'Orbit Lane',NULL,'orbit lane',NULL);
CREATE TABLE artists_bare (artist INTEGER PRIMARY KEY, since INTEGER NOT NULL) WITHOUT ROWID;
CREATE TABLE audiomuse (
  track INTEGER PRIMARY KEY, energy REAL, key TEXT, style TEXT, moods TEXT, embedding BLOB);
CREATE TABLE beat_this (
  folder INTEGER NOT NULL, rel TEXT NOT NULL, size INTEGER NOT NULL, mtime INTEGER NOT NULL,
  beats BLOB NOT NULL, downbeats BLOB NOT NULL, at INTEGER NOT NULL, meter INTEGER, meter_sure REAL,
  PRIMARY KEY (folder, rel)) WITHOUT ROWID;
CREATE TABLE changed_files (seq INTEGER PRIMARY KEY AUTOINCREMENT, folder INTEGER NOT NULL, rel TEXT NOT NULL);
CREATE TABLE cover_candidates (
  record INTEGER NOT NULL, bytes BLOB NOT NULL, mime TEXT NOT NULL, source TEXT NOT NULL, who TEXT, at INTEGER NOT NULL, how TEXT NOT NULL,
  PRIMARY KEY (record, at, source)) WITHOUT ROWID;
CREATE TABLE cover_files (
  folder INTEGER NOT NULL, rel TEXT NOT NULL, size INTEGER NOT NULL, mtime INTEGER NOT NULL,
  PRIMARY KEY (folder, rel)) WITHOUT ROWID;
CREATE TABLE credit_hands (change INTEGER PRIMARY KEY, data TEXT NOT NULL);
CREATE TABLE credits (
  record INTEGER NOT NULL, source TEXT NOT NULL, ref TEXT NOT NULL DEFAULT '', n INTEGER NOT NULL,
  track TEXT, tracks_said TEXT, person TEXT, name TEXT NOT NULL, credited_as TEXT, word TEXT NOT NULL, attributes TEXT,
  phrase TEXT, guess INTEGER NOT NULL DEFAULT 0, at INTEGER NOT NULL,
  PRIMARY KEY (record, source, ref, n)) WITHOUT ROWID;
INSERT INTO "credits" VALUES(1,'discogs','release:2000001',0,NULL,NULL,NULL,'Glass Harbour',NULL,'Written-By',NULL,NULL,0,1796728703);
INSERT INTO "credits" VALUES(1,'discogs','release:2000001',1,'1-1,1-2,1-3,1-4,1-5,1-6','1 to 6',NULL,'Pressing Plant Mastering',NULL,'Mastered By',NULL,NULL,0,1796728703);
CREATE TABLE discogs_master_types (master INTEGER PRIMARY KEY, kind TEXT, at INTEGER NOT NULL);
CREATE TABLE discogs_masters (release INTEGER PRIMARY KEY, master INTEGER NOT NULL, at INTEGER NOT NULL);
CREATE TABLE edition_links (record INTEGER PRIMARY KEY, of INTEGER NOT NULL, how TEXT NOT NULL, at INTEGER NOT NULL);
CREATE TABLE expected (
  folder INTEGER NOT NULL, dir TEXT NOT NULL, record INTEGER NOT NULL, at INTEGER NOT NULL,
  PRIMARY KEY (folder, dir)) WITHOUT ROWID;
CREATE TABLE facts (
  record INTEGER NOT NULL, fact TEXT NOT NULL, source TEXT NOT NULL, ref TEXT NOT NULL DEFAULT '', value TEXT, at INTEGER NOT NULL,
  PRIMARY KEY (record, fact, source, ref)) WITHOUT ROWID;
INSERT INTO "facts" VALUES(1,'credits','discogs','release:2000001','2',1796728703);
INSERT INTO "facts" VALUES(1,'year','discogs','release:2000001','2012',1793900000);
INSERT INTO "facts" VALUES(1,'year','musicbrainz','release:00000000-0000-4000-8000-000000000001','2012',1793900000);
INSERT INTO "facts" VALUES(2,'year','discogs','release:2000002','2019',1793900000);
INSERT INTO "facts" VALUES(3,'year','musicbrainz','release:00000000-0000-4000-8000-000000000003','2020',1793900000);
INSERT INTO "facts" VALUES(4,'year','discogs','','2020',1793900000);
INSERT INTO "facts" VALUES(4,'year','musicbrainz','',NULL,1793900000);
INSERT INTO "facts" VALUES(5,'year','discogs','master:1000005',NULL,1793900000);
INSERT INTO "facts" VALUES(6,'year','discogs','master:1000006','2011',1780000000);
INSERT INTO "facts" VALUES(7,'year','musicbrainz','release:00000000-0000-4000-8000-000000000007','2021',1794300000);
INSERT INTO "facts" VALUES(8,'year','musicbrainz','',NULL,1794600050);
INSERT INTO "facts" VALUES(9,'year','musicbrainz','release:00000000-0000-4000-8000-000000000002','2019',1794600200);
INSERT INTO "facts" VALUES(10,'year','musicbrainz','release:ABCDEF00-0000-4000-8000-000000000020','2016',1794700050);
INSERT INTO "facts" VALUES(11,'year','musicbrainz','release:abcdef00-0000-4000-8000-000000000020','2016',1794700150);
INSERT INTO "facts" VALUES(12,'year','musicbrainz','release:00000000-0000-4000-8000-000000000030','2018',1794800050);
INSERT INTO "facts" VALUES(14,'read','schedule','',NULL,1796728763);
CREATE TABLE files (
  folder INTEGER NOT NULL, rel TEXT NOT NULL, size INTEGER NOT NULL, mtime INTEGER NOT NULL,
  state INTEGER NOT NULL DEFAULT 0, format TEXT, bitrate INTEGER, duration_ms INTEGER, error TEXT, issue TEXT, issue_detail TEXT, track INTEGER, gone_at INTEGER, trashed TEXT, bits INTEGER, rate INTEGER, came INTEGER, shared INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY (folder, rel)) WITHOUT ROWID;
INSERT INTO "files" VALUES(-1,'Glass Harbour/Partial Shore (2011)/01 Sandbar.flac',26000000,1794600000,1,'FLAC',900,201000,NULL,NULL,NULL,35,NULL,NULL,16,44100,1794600000,0);
INSERT INTO "files" VALUES(-1,'Glass Harbour/Partial Shore (2011)/02 Groyne.flac',26000001,1794600000,1,'FLAC',900,202000,NULL,NULL,NULL,36,NULL,NULL,16,44100,1794600000,0);
INSERT INTO "files" VALUES(-1,'Glass Harbour/Partial Shore (2011)/05 Breakwater.flac',26000002,1794600000,1,'FLAC',900,203000,NULL,NULL,NULL,37,NULL,NULL,16,44100,1794600000,0);
INSERT INTO "files" VALUES(-1,'Glass Harbour/Tide Tables (2012)/01 Slack Water.flac',24000000,1760000000,1,'FLAC',900,180000,NULL,NULL,NULL,1,NULL,NULL,16,44100,1760000000,0);
INSERT INTO "files" VALUES(-1,'Glass Harbour/Tide Tables (2012)/02 Neap.flac',24001000,1760000000,1,'FLAC',900,187000,NULL,NULL,NULL,2,NULL,NULL,16,44100,1760000000,0);
INSERT INTO "files" VALUES(-1,'Glass Harbour/Tide Tables (2012)/03 Spring Tide.flac',24002000,1760000000,1,'FLAC',900,194000,NULL,NULL,NULL,3,NULL,NULL,16,44100,1760000000,0);
INSERT INTO "files" VALUES(-1,'Glass Harbour/Tide Tables (2012)/04 Ebb.flac',24003000,1760000000,1,'FLAC',900,201000,NULL,NULL,NULL,4,NULL,NULL,16,44100,1760000000,0);
INSERT INTO "files" VALUES(-1,'Glass Harbour/Tide Tables (2012)/05 Flood.flac',24004000,1760000000,1,'FLAC',900,208000,NULL,NULL,NULL,5,NULL,NULL,16,44100,1760000000,0);
INSERT INTO "files" VALUES(-1,'Glass Harbour/Tide Tables (2012)/06 Low Water.flac',24005000,1760000000,1,'FLAC',900,215000,NULL,NULL,NULL,6,NULL,NULL,16,44100,1760000000,0);
INSERT INTO "files" VALUES(-1,'Kite Theory/Night Walks EP (2020)/01 Lamplight.mp3',24000000,1760000000,1,'MP3',320,180000,NULL,NULL,NULL,13,NULL,NULL,NULL,44100,1760000000,0);
INSERT INTO "files" VALUES(-1,'Kite Theory/Night Walks EP (2020)/02 Crossing.mp3',24001000,1760000000,1,'MP3',320,187000,NULL,NULL,NULL,14,NULL,NULL,NULL,44100,1760000000,0);
INSERT INTO "files" VALUES(-1,'Kite Theory/Night Walks EP (2020)/03 Home.mp3',24002000,1760000000,1,'MP3',320,194000,NULL,NULL,NULL,15,NULL,NULL,NULL,44100,1760000000,0);
INSERT INTO "files" VALUES(-1,'Kite Theory/Undated (no year)/01 Morning.flac',24000000,1760000000,1,'FLAC',900,180000,NULL,NULL,NULL,16,NULL,NULL,16,44100,1760000000,0);
INSERT INTO "files" VALUES(-1,'Noor Field/Signal (2021)/01 Signal.flac',24000000,1760000000,1,'FLAC',900,180000,NULL,NULL,NULL,28,NULL,NULL,16,44100,1760000000,0);
INSERT INTO "files" VALUES(-1,'Noor Field/Two Rooms (2019)/1-01 Hall.flac',24000000,1760000000,1,'FLAC',900,180000,NULL,NULL,NULL,7,NULL,NULL,16,44100,1760000000,0);
INSERT INTO "files" VALUES(-1,'Noor Field/Two Rooms (2019)/1-02 Stair.flac',24001000,1760000000,1,'FLAC',900,187000,NULL,NULL,NULL,8,NULL,NULL,16,44100,1760000000,0);
INSERT INTO "files" VALUES(-1,'Noor Field/Two Rooms (2019)/1-03 Door.flac',24002000,1760000000,1,'FLAC',900,194000,NULL,NULL,NULL,9,NULL,NULL,16,44100,1760000000,0);
INSERT INTO "files" VALUES(-1,'Noor Field/Two Rooms (2019)/2-01 Window.flac',24003000,1760000000,1,'FLAC',900,201000,NULL,NULL,NULL,10,NULL,NULL,16,44100,1760000000,0);
INSERT INTO "files" VALUES(-1,'Noor Field/Two Rooms (2019)/2-02 Floor.flac',24004000,1760000000,1,'FLAC',900,208000,NULL,NULL,NULL,11,NULL,NULL,16,44100,1760000000,0);
INSERT INTO "files" VALUES(-1,'Noor Field/Two Rooms (2019)/2-03 Roof.flac',24005000,1760000000,1,'FLAC',900,215000,NULL,NULL,NULL,12,NULL,NULL,16,44100,1760000000,0);
CREATE TABLE folders (id INTEGER PRIMARY KEY, path TEXT NOT NULL, home INTEGER, was TEXT);
INSERT INTO "folders" VALUES(-1,'/music',0,NULL);
CREATE TABLE forgotten (subject TEXT PRIMARY KEY, at INTEGER NOT NULL) WITHOUT ROWID;
INSERT INTO "forgotten" VALUES('al-13',1796728703);
CREATE TABLE handovers (
  folder INTEGER NOT NULL, rel TEXT NOT NULL, track INTEGER NOT NULL, at INTEGER NOT NULL, replaces TEXT,
  PRIMARY KEY (folder, rel)) WITHOUT ROWID;
CREATE TABLE index_floor (one INTEGER PRIMARY KEY CHECK (one = 1), rev INTEGER NOT NULL);
CREATE TABLE index_log (rev INTEGER PRIMARY KEY AUTOINCREMENT, kind TEXT NOT NULL, item INTEGER NOT NULL);
INSERT INTO "index_log" VALUES(1,'track',35);
INSERT INTO "index_log" VALUES(2,'track',36);
INSERT INTO "index_log" VALUES(3,'track',37);
INSERT INTO "index_log" VALUES(4,'track',1);
INSERT INTO "index_log" VALUES(5,'track',2);
INSERT INTO "index_log" VALUES(6,'track',3);
INSERT INTO "index_log" VALUES(7,'track',4);
INSERT INTO "index_log" VALUES(8,'track',5);
INSERT INTO "index_log" VALUES(9,'track',6);
INSERT INTO "index_log" VALUES(10,'track',13);
INSERT INTO "index_log" VALUES(11,'track',14);
INSERT INTO "index_log" VALUES(12,'track',15);
INSERT INTO "index_log" VALUES(13,'track',16);
INSERT INTO "index_log" VALUES(14,'track',28);
INSERT INTO "index_log" VALUES(15,'track',7);
INSERT INTO "index_log" VALUES(16,'track',8);
INSERT INTO "index_log" VALUES(17,'track',9);
INSERT INTO "index_log" VALUES(18,'track',10);
INSERT INTO "index_log" VALUES(19,'track',11);
INSERT INTO "index_log" VALUES(20,'track',12);
INSERT INTO "index_log" VALUES(22,'library',0);
INSERT INTO "index_log" VALUES(24,'record',5);
INSERT INTO "index_log" VALUES(25,'track',20);
CREATE TABLE index_prints (
  kind TEXT NOT NULL, item INTEGER NOT NULL, print INTEGER NOT NULL, PRIMARY KEY (kind, item)) WITHOUT ROWID;
CREATE TABLE joined_by_names (record INTEGER PRIMARY KEY, artist INTEGER NOT NULL, refs TEXT NOT NULL);
CREATE TABLE label_joins (change INTEGER PRIMARY KEY, data TEXT NOT NULL);
CREATE TABLE label_numbers (label INTEGER PRIMARY KEY, key TEXT NOT NULL, number INTEGER NOT NULL);
INSERT INTO "label_numbers" VALUES(1,'paper lantern',1);
CREATE TABLE label_numbers_given (key TEXT NOT NULL, number INTEGER NOT NULL, label INTEGER NOT NULL, PRIMARY KEY (key, number)) WITHOUT ROWID;
INSERT INTO "label_numbers_given" VALUES('paper lantern',1,1);
CREATE TABLE label_owed (n INTEGER PRIMARY KEY AUTOINCREMENT, label INTEGER NOT NULL);
CREATE TABLE label_reads (label INTEGER NOT NULL, source TEXT NOT NULL, at INTEGER NOT NULL, next INTEGER, PRIMARY KEY (label, source)) WITHOUT ROWID;
CREATE TABLE label_rows (
  label INTEGER NOT NULL, source TEXT NOT NULL, ref_kind TEXT NOT NULL, ref_value TEXT NOT NULL,
  title TEXT NOT NULL, artist TEXT NOT NULL DEFAULT '', year INTEGER, catno TEXT NOT NULL DEFAULT '', kind TEXT, cover TEXT, at INTEGER NOT NULL,
  also TEXT NOT NULL DEFAULT '',
  PRIMARY KEY (label, source, ref_kind, ref_value)) WITHOUT ROWID;
CREATE TABLE label_said (
  label INTEGER NOT NULL, source TEXT NOT NULL, kind TEXT NOT NULL, value TEXT NOT NULL, by TEXT NOT NULL, at INTEGER NOT NULL,
  PRIMARY KEY (label, source, kind, value)) WITHOUT ROWID;
CREATE TABLE labels (id INTEGER PRIMARY KEY AUTOINCREMENT, born INTEGER NOT NULL, name TEXT NOT NULL, key TEXT NOT NULL, merged_into INTEGER);
INSERT INTO "labels" VALUES(1,1793950800,'Paper Lantern','paper lantern',NULL);
CREATE TABLE labels_bare (label INTEGER PRIMARY KEY, since INTEGER NOT NULL);
CREATE TABLE list_reread (artist INTEGER NOT NULL, source TEXT NOT NULL, at INTEGER NOT NULL, PRIMARY KEY (artist, source)) WITHOUT ROWID;
CREATE TABLE lists_to_read (record INTEGER PRIMARY KEY, release TEXT NOT NULL, at INTEGER NOT NULL, tries INTEGER NOT NULL DEFAULT 0);
INSERT INTO "lists_to_read" VALUES(1,'00000000-0000-4000-8000-000000000001',1793900000,0);
INSERT INTO "lists_to_read" VALUES(7,'00000000-0000-4000-8000-000000000007',1794300000,0);
INSERT INTO "lists_to_read" VALUES(10,'abcdef00-0000-4000-8000-000000000020',1794700050,0);
INSERT INTO "lists_to_read" VALUES(12,'00000000-0000-4000-8000-000000000030',1794800050,0);
CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
INSERT INTO "meta" VALUES('first_records','{"records":6,"copies":6,"tracks_merged":0,"bases_on_two_records":0,"artists":6,"shapes_moved":0,"shapes_left":0,"beats_moved":0,"beats_left":0}');
INSERT INTO "meta" VALUES('came','filled');
INSERT INTO "meta" VALUES('tags','named');
INSERT INTO "meta" VALUES('018:signals','{"carried":0,"left":0,"dropped":0,"bytes":0}');
INSERT INTO "meta" VALUES('018:compacted','0');
INSERT INTO "meta" VALUES('analysis_shape','apart');
INSERT INTO "meta" VALUES('reader','11');
INSERT INTO "meta" VALUES('generation','1796728702588655375');
INSERT INTO "meta" VALUES('parked:-1','1796728702');
INSERT INTO "meta" VALUES('folder_top','0');
INSERT INTO "meta" VALUES('017:hand','{"differed":[{"count":1,"sample":["al-11 discogs:release:2000020"],"what":"references: held by another record"},{"count":1,"sample":["al-6 musicbrainz:release:00000000-0000-4000-8000-000000000006"],"what":"references: a retired record''s"},{"count":0,"sample":[],"what":"references: taken from another record"}],"tables":[{"after":8,"before":8,"merged":0,"moved":7,"name":"record_references"},{"after":7,"before":7,"merged":0,"moved":6,"name":"links pasted"},{"after":4,"before":0,"merged":0,"moved":4,"name":"references"}],"unmatched":[{"count":0,"sample":[],"what":"record_references"},{"count":1,"sample":["al-12"],"what":"record_references: not read"},{"count":1,"sample":["al-5 https://musicbrainz.org/release/00000000-0000-4000-8000-00000000000"],"what":"links pasted: naming no reference"}]}');
INSERT INTO "meta" VALUES('017:certain','{"differed":[{"count":2,"sample":["al-9 musicbrainz:release:00000000-0000-4000-8000-000000000002","al-11 musicbrainz:release:abcdef00-0000-4000-8000-000000000020"],"what":"references: held by another record"},{"count":0,"sample":[],"what":"references: a retired record''s"},{"count":0,"sample":[],"what":"references: taken from another record"}],"lists_to_read":4,"tables":[{"after":10,"before":10,"merged":0,"moved":7,"name":"album_matches"},{"after":14,"before":4,"merged":0,"moved":10,"name":"references"}],"unmatched":[{"count":1,"sample":["al-7Qm2VxRb9KfPz3LcWnTd5h"],"what":"album_matches"},{"count":1,"sample":["al-4"],"what":"album_matches: nothing found"},{"count":1,"sample":["al-8"],"what":"album_matches: not read"}]}');
INSERT INTO "meta" VALUES('017:files','{"differed":[{"count":0,"sample":[],"what":"references: held by another record"},{"count":0,"sample":[],"what":"references: a retired record''s"},{"count":0,"sample":[],"what":"references: taken from another record"}],"tables":[{"after":0,"before":0,"merged":0,"moved":0,"name":"files: musicbrainz"},{"after":14,"before":14,"merged":0,"moved":0,"name":"references"}],"unmatched":[]}');
INSERT INTO "meta" VALUES('017:likely','{"differed":[{"count":0,"sample":[],"what":"references: held by another record"},{"count":0,"sample":[],"what":"references: a retired record''s"},{"count":0,"sample":[],"what":"references: taken from another record"}],"tables":[{"after":16,"before":14,"merged":0,"moved":2,"name":"references"}],"unmatched":[]}');
INSERT INTO "meta" VALUES('017:links','{"differed":[{"count":0,"sample":[],"what":"references: held by another record"},{"count":0,"sample":[],"what":"references: a retired record''s"},{"count":0,"sample":[],"what":"references: taken from another record"}],"tables":[{"after":5,"before":5,"merged":0,"moved":2,"name":"mb_releases"},{"after":19,"before":16,"merged":0,"moved":3,"name":"references"}],"unmatched":[{"count":1,"sample":["00000000-0000-4000-8000-000000000098"],"what":"mb_releases"},{"count":1,"sample":["00000000-0000-4000-8000-000000000007"],"what":"mb_releases: no Discogs link"},{"count":1,"sample":["00000000-0000-4000-8000-000000000097"],"what":"mb_releases: not read"}]}');
INSERT INTO "meta" VALUES('017:discogs','{"differed":[{"count":1,"sample":["al-4 discogs:release:2000003"],"what":"references: held by another record"},{"count":1,"sample":["al-6 discogs:release:2000006"],"what":"references: a retired record''s"},{"count":0,"sample":[],"what":"references: taken from another record"}],"tables":[{"after":5,"before":5,"merged":0,"moved":4,"name":"discogs_facts: albums"},{"after":20,"before":19,"merged":0,"moved":1,"name":"references"}],"unmatched":[{"count":0,"sample":[],"what":"discogs_facts: albums"},{"count":1,"sample":["album:al-5"],"what":"discogs_facts: albums: nothing found"}]}');
INSERT INTO "meta" VALUES('017:discography','{"differed":[{"count":0,"sample":[],"what":"references: held by another record"},{"count":0,"sample":[],"what":"references: a retired record''s"},{"count":0,"sample":[],"what":"references: taken from another record"}],"listed":10,"records_found":3,"records_not_had":7,"tables":[{"after":4,"before":4,"merged":0,"moved":4,"name":"discography"},{"after":31,"before":20,"merged":0,"moved":11,"name":"references"}],"unmatched":[{"count":0,"sample":[],"what":"discography"},{"count":0,"sample":[],"what":"discography: a name two ids share"}]}');
INSERT INTO "meta" VALUES('017:pages','{"differed":[{"count":0,"sample":[],"what":"references: held by another record"},{"count":0,"sample":[],"what":"references: a retired record''s"},{"count":0,"sample":[],"what":"references: taken from another record"}],"tables":[{"after":9,"before":9,"merged":0,"moved":5,"name":"bandcamp_found"},{"after":36,"before":31,"merged":0,"moved":5,"name":"references"}],"unmatched":[{"count":0,"sample":[],"what":"bandcamp_found"},{"count":1,"sample":["kitetheory|undated"],"what":"bandcamp_found: a miss"},{"count":1,"sample":["noorfield|signal"],"what":"bandcamp_found: no album page"},{"count":1,"sample":["paperlantern|tapeclubafterhourspaperlantern"],"what":"bandcamp_found: a request''s, its record made by the requests part"},{"count":1,"sample":["glassharbour|partialshore"],"what":"bandcamp_found: several records"}]}');
INSERT INTO "meta" VALUES('017:chosen','{"checked_by_hand":2,"confirmed":4,"counted_by_hand":4,"differed":[{"count":0,"sample":[],"what":"references: held by another record"},{"count":0,"sample":[],"what":"references: a retired record''s"},{"count":0,"sample":[],"what":"references: taken from another record"}],"tables":[{"after":4,"before":4,"merged":0,"moved":3,"name":"confirmations"},{"after":36,"before":36,"merged":0,"moved":0,"name":"references"}],"unmatched":[{"count":1,"sample":["al-5 bandcamp"],"what":"confirmations: no reference"}]}');
INSERT INTO "meta" VALUES('requests_017','{"1":15,"2":14,"3":17,"4":16,"5":18,"6":1,"7":9,"8":20,"9":21,"10":19,"11":22,"12":19}');
INSERT INTO "meta" VALUES('017:requests','{"differed":[{"count":0,"sample":[],"what":"references: held by another record"},{"count":0,"sample":[],"what":"references: a retired record''s"},{"count":0,"sample":[],"what":"references: taken from another record"}],"names_shared_by_several_records":[],"pages_for_requests":1,"records_made_for":["8 Orbit Lane - Quiet Lanes","9 Tape Club - Nowhere Fast","11 Tape Club - After Hours"],"records_made_for_requests":3,"requests_beside_owned_look_alikes":[],"requests_found_by_names":["7 Noor Field - Two Rooms -> Noor Field - Two Rooms","12 Paper Lantern - Tape Club - Long Player (Paper Lantern) -> Tape Club - Long Player"],"tables":[{"after":12,"before":12,"merged":0,"moved":12,"name":"request"},{"after":37,"before":36,"merged":0,"moved":1,"name":"references"}],"unmatched":[{"count":0,"sample":[],"what":"request"}],"want_covers_dropped":["7 https://example.org/covers/two-rooms.jpg","8 https://example.org/covers/quiet-lanes.jpg"]}');
INSERT INTO "meta" VALUES('017:band_wave','{"band_waves":0}');
INSERT INTO "meta" VALUES('017:credits','{"records":0}');
INSERT INTO "meta" VALUES('017:fold','{"folded":[]}');
INSERT INTO "meta" VALUES('018:facts','{"counts":{"album_matches read":9,"discogs: asked, none, with no reference":1,"discogs_facts read":5,"lists read":0,"relabelled asked":0,"years written: discogs":5,"years written: musicbrainz":9},"listed":{"a carried match''s release: stays a guess, re-judged by the pairing":["al-3 00000000-0000-4000-8000-000000000003"],"picks by hand: a source that keeps no list of it, no pick made":["al-1 musicbrainz","al-2 discogs","al-5 acoustid","al-6 musicbrainz"]}}');
INSERT INTO "meta" VALUES('018:wm','{"counts":{"merged":0,"placements seeded from expectations":0},"listed":{}}');
INSERT INTO "meta" VALUES('018:fold','{"folded":[]}');
INSERT INTO "meta" VALUES('018:covers','{"counts":{},"listed":{}}');
INSERT INTO "meta" VALUES('018:names','{"counts":{"renamed":0,"round":0},"listed":{}}');
INSERT INTO "meta" VALUES('018:rows','{"counts":{"carried as rows":1,"kept as records":12,"list reads carried":4,"listing records read":13,"rows written":1},"listed":{"a request or the user data names it":["al-1","al-3","al-9","al-14","al-15","al-16","al-17","al-18","al-19","al-20","al-21","al-22"],"carried":["al-13 -> ar-1 (1 rows)"]}}');
INSERT INTO "meta" VALUES('018:credits','{"counts":{"Discogs credits counted by MusicBrainz''s link":2},"listed":{}}');
INSERT INTO "meta" VALUES('018:round','0');
CREATE TABLE placements (
  folder INTEGER NOT NULL, path TEXT NOT NULL, record INTEGER NOT NULL, track INTEGER, disc INTEGER, number INTEGER,
  size INTEGER, mtime INTEGER, at INTEGER NOT NULL, heard TEXT,
  PRIMARY KEY (folder, path)) WITHOUT ROWID;
CREATE TABLE record_artists (
  record INTEGER NOT NULL, artist INTEGER NOT NULL, position INTEGER NOT NULL DEFAULT 0, how TEXT NOT NULL DEFAULT 'files',
  phrase TEXT, spelled TEXT, spelled_key TEXT, files INTEGER, folder INTEGER, rank INTEGER, by_id INTEGER,
  PRIMARY KEY (record, artist)) WITHOUT ROWID;
INSERT INTO "record_artists" VALUES(1,1,0,'listing',NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "record_artists" VALUES(3,3,0,'listing',NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "record_artists" VALUES(9,2,0,'listing',NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "record_artists" VALUES(14,1,0,'listing',NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "record_artists" VALUES(15,1,0,'listing',NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "record_artists" VALUES(16,2,0,'listing',NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "record_artists" VALUES(17,3,0,'listing',NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "record_artists" VALUES(18,4,0,'listing',NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "record_artists" VALUES(19,4,0,'listing',NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "record_artists" VALUES(20,5,0,'listing',NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "record_artists" VALUES(21,4,0,'listing',NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "record_artists" VALUES(22,4,0,'listing',NULL,NULL,NULL,NULL,NULL,NULL,NULL);
CREATE TABLE record_covers (
  record INTEGER PRIMARY KEY, bytes BLOB NOT NULL, mime TEXT NOT NULL, source TEXT NOT NULL, who TEXT, at INTEGER NOT NULL,
  how TEXT NOT NULL, run INTEGER, change INTEGER);
CREATE TABLE record_credit_extra (
  record INTEGER NOT NULL, n INTEGER NOT NULL, after INTEGER NOT NULL, role TEXT NOT NULL, artist INTEGER, name TEXT NOT NULL,
  ref TEXT, phrase TEXT, PRIMARY KEY (record, n)) WITHOUT ROWID;
CREATE TABLE record_credit_files (
  record INTEGER NOT NULL, position INTEGER NOT NULL, artist INTEGER NOT NULL, phrase TEXT, spelled TEXT, spelled_key TEXT,
  by_id INTEGER NOT NULL DEFAULT 0, PRIMARY KEY (record, position)) WITHOUT ROWID;
CREATE TABLE record_credit_hand (
  record INTEGER NOT NULL, position INTEGER NOT NULL, artist INTEGER NOT NULL, phrase TEXT, replaces TEXT NOT NULL,
  change INTEGER, at INTEGER NOT NULL, PRIMARY KEY (record, position)) WITHOUT ROWID;
CREATE TABLE record_labels (
  record INTEGER NOT NULL, label INTEGER NOT NULL, catno TEXT NOT NULL DEFAULT '', how TEXT NOT NULL DEFAULT 'files',
  PRIMARY KEY (record, label, catno)) WITHOUT ROWID;
INSERT INTO "record_labels" VALUES(19,1,'','listing');
INSERT INTO "record_labels" VALUES(22,1,'','listing');
CREATE TABLE record_owed (n INTEGER PRIMARY KEY AUTOINCREMENT, record INTEGER NOT NULL);
INSERT INTO "record_owed" VALUES(147,14);
CREATE TABLE records (
  id INTEGER PRIMARY KEY AUTOINCREMENT, born INTEGER NOT NULL, retired_at INTEGER,
  title TEXT, artist TEXT, year INTEGER, kind TEXT, counting TEXT, counting_ref TEXT, credit_by TEXT, released TEXT, genres TEXT, cover TEXT, counted_by_hand INTEGER NOT NULL DEFAULT 0, checked_by_hand INTEGER NOT NULL DEFAULT 0, merged_into INTEGER, named_rank INTEGER, seen_at INTEGER, opened_at INTEGER, names TEXT, typed TEXT, was_folders TEXT, was_gone INTEGER);
INSERT INTO "records" VALUES(1,1760000000,NULL,'Tide Tables','Glass Harbour',2012,NULL,NULL,NULL,NULL,NULL,NULL,NULL,0,0,NULL,NULL,NULL,NULL,'glassharbour|tidetables',NULL,NULL,NULL);
INSERT INTO "records" VALUES(2,1760000100,NULL,'Two Rooms','Noor Field',2019,NULL,NULL,NULL,NULL,NULL,NULL,NULL,0,1,NULL,NULL,NULL,NULL,'noorfield|tworooms',NULL,NULL,NULL);
INSERT INTO "records" VALUES(3,1760000200,NULL,'Night Walks EP','Kite Theory',2020,NULL,NULL,NULL,NULL,NULL,NULL,NULL,0,0,NULL,NULL,NULL,NULL,'kitetheory|nightwalksep',NULL,NULL,NULL);
INSERT INTO "records" VALUES(4,1760000300,NULL,'Undated','Kite Theory',NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,0,0,NULL,NULL,NULL,NULL,'kitetheory|undated',NULL,NULL,NULL);
INSERT INTO "records" VALUES(5,1760000400,NULL,'Late Train OST','Various Artists',2005,NULL,NULL,NULL,NULL,NULL,NULL,NULL,0,0,NULL,NULL,NULL,NULL,'variousartists|latetrainost',NULL,NULL,NULL);
INSERT INTO "records" VALUES(6,1760000500,1794500000,'Partial Shore','Glass Harbour',2011,NULL,NULL,NULL,NULL,NULL,NULL,NULL,0,1,NULL,NULL,NULL,NULL,'glassharbour|partialshore',NULL,NULL,NULL);
INSERT INTO "records" VALUES(7,1794200000,NULL,'Signal','Noor Field',2021,NULL,NULL,NULL,NULL,NULL,NULL,NULL,0,0,NULL,NULL,NULL,NULL,'noorfield|signal',NULL,NULL,NULL);
INSERT INTO "records" VALUES(8,1794600000,NULL,'Partial Shore','Glass Harbour',2011,NULL,NULL,NULL,NULL,NULL,NULL,NULL,0,0,NULL,NULL,NULL,NULL,'glassharbour|partialshore',NULL,NULL,NULL);
INSERT INTO "records" VALUES(9,1794600100,NULL,'Two Rooms','Noor Field',2019,NULL,NULL,NULL,NULL,NULL,NULL,NULL,0,0,NULL,NULL,NULL,NULL,'noorfield|tworooms',NULL,NULL,NULL);
INSERT INTO "records" VALUES(10,1794700000,NULL,'Ferry Lights','Kite Theory',2016,NULL,NULL,NULL,NULL,NULL,NULL,NULL,0,0,NULL,NULL,NULL,NULL,'kitetheory|ferrylights',NULL,NULL,NULL);
INSERT INTO "records" VALUES(11,1794700100,NULL,'Ferry Lights','Kite Theory',2016,NULL,NULL,NULL,NULL,NULL,NULL,NULL,0,0,NULL,NULL,NULL,NULL,'kitetheory|ferrylights',NULL,NULL,NULL);
INSERT INTO "records" VALUES(12,1794800000,NULL,'Undertow','Orbit Lane',2018,NULL,NULL,NULL,NULL,NULL,NULL,NULL,0,0,NULL,NULL,NULL,NULL,'orbitlane|undertow',NULL,NULL,NULL);
INSERT INTO "records" VALUES(14,1793900000,NULL,'Harbour Lights','Glass Harbour',2014,'ep',NULL,NULL,NULL,'2014-06','ambient',NULL,0,0,NULL,NULL,NULL,NULL,'glassharbour|harbourlights',NULL,NULL,NULL);
INSERT INTO "records" VALUES(15,1793900000,NULL,'Deep Water','Glass Harbour',2016,'album',NULL,NULL,NULL,'2016-09-30','ambient',NULL,0,0,NULL,NULL,NULL,NULL,'glassharbour|deepwater',NULL,NULL,NULL);
INSERT INTO "records" VALUES(16,1793900000,NULL,'Open Plan','Noor Field',2023,'album',NULL,NULL,NULL,'2023-02-03','electronicminimal',NULL,0,0,NULL,NULL,NULL,NULL,'noorfield|openplan',NULL,NULL,NULL);
INSERT INTO "records" VALUES(17,1780000000,NULL,'Paper Kites','Kite Theory',2018,'album',NULL,NULL,NULL,NULL,NULL,NULL,0,0,NULL,NULL,NULL,NULL,'kitetheory|paperkites',NULL,NULL,NULL);
INSERT INTO "records" VALUES(18,1793950000,NULL,'Lost Tapes','Tape Club',1999,'album',NULL,NULL,NULL,'1999',NULL,NULL,0,0,NULL,NULL,NULL,NULL,'tapeclub|losttapes',NULL,NULL,NULL);
INSERT INTO "records" VALUES(19,1793950000,NULL,'Long Player','Tape Club',2015,'album',NULL,NULL,NULL,'2015-05-01','rock',NULL,0,0,NULL,NULL,NULL,NULL,'tapeclub|longplayer',NULL,NULL,NULL);
INSERT INTO "records" VALUES(20,1793950500,NULL,'Quiet Lanes','Orbit Lane',2017,NULL,NULL,NULL,NULL,NULL,NULL,NULL,0,0,NULL,NULL,1793950500,NULL,'orbitlane|quietlanes',NULL,NULL,NULL);
INSERT INTO "records" VALUES(21,1793950600,NULL,'Nowhere Fast','Tape Club',NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,0,0,NULL,NULL,1793950600,NULL,'tapeclub|nowherefast',NULL,NULL,NULL);
INSERT INTO "records" VALUES(22,1793950800,NULL,'After Hours','Tape Club',2020,NULL,NULL,NULL,NULL,NULL,NULL,NULL,0,0,NULL,NULL,1793950800,NULL,'tapeclub|afterhours',NULL,NULL,NULL);
CREATE TABLE reference_tracks (
  record INTEGER NOT NULL, source TEXT NOT NULL, kind TEXT NOT NULL DEFAULT '', value TEXT NOT NULL DEFAULT '',
  tracks TEXT NOT NULL, at INTEGER NOT NULL,
  PRIMARY KEY (record, source, kind, value)) WITHOUT ROWID;
CREATE TABLE "references" (
  subject TEXT NOT NULL, source TEXT NOT NULL, kind TEXT NOT NULL, value TEXT NOT NULL, at INTEGER NOT NULL, how TEXT NOT NULL,
  confirmed INTEGER NOT NULL DEFAULT 0, read_at INTEGER,
  PRIMARY KEY (source, kind, value, subject)) WITHOUT ROWID;
INSERT INTO "references" VALUES('al-14','bandcamp','album','https://glassharbour.bandcamp.com/album/harbour-lights',1793950000,'search',0,NULL);
INSERT INTO "references" VALUES('al-1','bandcamp','album','https://glassharbour.bandcamp.com/album/tide-tables',1793900000,'search',0,NULL);
INSERT INTO "references" VALUES('al-3','bandcamp','album','https://kitetheory.bandcamp.com/album/night-walks',1793900000,'search',1,NULL);
INSERT INTO "references" VALUES('al-12','bandcamp','album','https://orbitlane.bandcamp.com/album/undertow',1794800100,'search',0,NULL);
INSERT INTO "references" VALUES('al-22','bandcamp','album','https://paperlantern.bandcamp.com/album/after-hours',1793950800,'search',0,NULL);
INSERT INTO "references" VALUES('al-19','bandcamp','album','https://paperlantern.bandcamp.com/album/tape-club-long-player-paper-lantern',1793950900,'search',0,NULL);
INSERT INTO "references" VALUES('al-1','discogs','master','1000001',1793900000,'link',0,NULL);
INSERT INTO "references" VALUES('al-5','discogs','master','1000005',1796728702,'hand',0,NULL);
INSERT INTO "references" VALUES('al-6','discogs','master','1000006',1780000000,'search',1,NULL);
INSERT INTO "references" VALUES('al-1','discogs','release','2000001',1793900000,'link',0,NULL);
INSERT INTO "references" VALUES('al-2','discogs','release','2000002',1796728702,'hand',0,NULL);
INSERT INTO "references" VALUES('al-3','discogs','release','2000003',1793900000,'link',0,NULL);
INSERT INTO "references" VALUES('al-10','discogs','release','2000020',1796728702,'hand',0,NULL);
INSERT INTO "references" VALUES('ar-1','musicbrainz','artist','00000000-0000-4000-8000-000000000201',1793900000,'search',0,NULL);
INSERT INTO "references" VALUES('ar-2','musicbrainz','artist','00000000-0000-4000-8000-000000000202',1793900000,'search',0,NULL);
INSERT INTO "references" VALUES('ar-3','musicbrainz','artist','00000000-0000-4000-8000-000000000203',1780000000,'link',0,NULL);
INSERT INTO "references" VALUES('ar-4','musicbrainz','artist','00000000-0000-4000-8000-000000000204',1793950000,'link',0,NULL);
INSERT INTO "references" VALUES('al-1','musicbrainz','release','00000000-0000-4000-8000-000000000001',1793900000,'search',1,NULL);
INSERT INTO "references" VALUES('al-2','musicbrainz','release','00000000-0000-4000-8000-000000000002',1796728702,'hand',0,NULL);
INSERT INTO "references" VALUES('al-3','musicbrainz','release','00000000-0000-4000-8000-000000000003',1793900000,'search',0,NULL);
INSERT INTO "references" VALUES('al-7','musicbrainz','release','00000000-0000-4000-8000-000000000007',1794300000,'search',0,NULL);
INSERT INTO "references" VALUES('al-12','musicbrainz','release','00000000-0000-4000-8000-000000000030',1794800050,'search',0,NULL);
INSERT INTO "references" VALUES('al-10','musicbrainz','release','abcdef00-0000-4000-8000-000000000020',1794700050,'search',0,NULL);
INSERT INTO "references" VALUES('al-1','musicbrainz','release-group','00000000-0000-4000-8000-000000000101',1793900000,'link',1,NULL);
INSERT INTO "references" VALUES('al-9','musicbrainz','release-group','00000000-0000-4000-8000-000000000102',1794600200,'link',0,NULL);
INSERT INTO "references" VALUES('al-3','musicbrainz','release-group','00000000-0000-4000-8000-000000000103',1793900000,'link',0,NULL);
INSERT INTO "references" VALUES('al-7','musicbrainz','release-group','00000000-0000-4000-8000-000000000107',1794300000,'search',0,NULL);
INSERT INTO "references" VALUES('al-14','musicbrainz','release-group','00000000-0000-4000-8000-000000000111',1793900000,'link',0,NULL);
INSERT INTO "references" VALUES('al-15','musicbrainz','release-group','00000000-0000-4000-8000-000000000112',1793900000,'link',0,NULL);
INSERT INTO "references" VALUES('al-17','musicbrainz','release-group','00000000-0000-4000-8000-000000000113',1780000000,'link',0,NULL);
INSERT INTO "references" VALUES('al-16','musicbrainz','release-group','00000000-0000-4000-8000-000000000114',1793900000,'link',0,NULL);
INSERT INTO "references" VALUES('al-18','musicbrainz','release-group','00000000-0000-4000-8000-000000000115',1793950000,'link',0,NULL);
INSERT INTO "references" VALUES('al-19','musicbrainz','release-group','00000000-0000-4000-8000-000000000116',1793950000,'link',0,NULL);
INSERT INTO "references" VALUES('al-10','musicbrainz','release-group','abcdef00-0000-4000-8000-000000000120',1794700050,'search',0,NULL);
INSERT INTO "references" VALUES('al-11','musicbrainz','release-group','abcdef00-0000-4000-8000-000000000120',1794700150,'search',0,NULL);
INSERT INTO "references" VALUES('al-12','musicbrainz','release-group','abcdef00-0000-4000-8000-000000000130',1794800050,'search',0,NULL);
CREATE TABLE shared_name_records (names TEXT PRIMARY KEY, record INTEGER NOT NULL) WITHOUT ROWID;
CREATE TABLE source_ids (
  source TEXT NOT NULL, track_id TEXT NOT NULL, library TEXT NOT NULL, folder INTEGER NOT NULL, rel TEXT NOT NULL,
  seen INTEGER NOT NULL, PRIMARY KEY (source, track_id)) WITHOUT ROWID;
CREATE TABLE tags (
  folder INTEGER NOT NULL, rel TEXT NOT NULL, n INTEGER NOT NULL, raw TEXT NOT NULL, name TEXT, value TEXT NOT NULL,
  PRIMARY KEY (folder, rel, n)) WITHOUT ROWID;
INSERT INTO "tags" VALUES(-1,'Glass Harbour/Partial Shore (2011)/01 Sandbar.flac',0,'MUSICBRAINZ_ALBUMID','musicbrainz_albumid','00000000-0000-4000-8000-000000000060');
INSERT INTO "tags" VALUES(-1,'Glass Harbour/Partial Shore (2011)/01 Sandbar.flac',10,'ALBUM','album','Partial Shore');
INSERT INTO "tags" VALUES(-1,'Glass Harbour/Partial Shore (2011)/01 Sandbar.flac',11,'ALBUMARTIST','albumartist','Glass Harbour');
INSERT INTO "tags" VALUES(-1,'Glass Harbour/Partial Shore (2011)/02 Groyne.flac',0,'MUSICBRAINZ_ALBUMID','musicbrainz_albumid','00000000-0000-4000-8000-000000000006');
INSERT INTO "tags" VALUES(-1,'Glass Harbour/Partial Shore (2011)/02 Groyne.flac',10,'ALBUM','album','Partial Shore');
INSERT INTO "tags" VALUES(-1,'Glass Harbour/Partial Shore (2011)/02 Groyne.flac',11,'ALBUMARTIST','albumartist','Glass Harbour');
INSERT INTO "tags" VALUES(-1,'Glass Harbour/Partial Shore (2011)/05 Breakwater.flac',0,'MUSICBRAINZ_ALBUMID','musicbrainz_albumid','00000000-0000-4000-8000-000000000006');
INSERT INTO "tags" VALUES(-1,'Glass Harbour/Partial Shore (2011)/05 Breakwater.flac',10,'ALBUM','album','Partial Shore');
INSERT INTO "tags" VALUES(-1,'Glass Harbour/Partial Shore (2011)/05 Breakwater.flac',11,'ALBUMARTIST','albumartist','Glass Harbour');
INSERT INTO "tags" VALUES(-1,'Glass Harbour/Tide Tables (2012)/01 Slack Water.flac',0,'MUSICBRAINZ_ALBUMID','musicbrainz_albumid','00000000-0000-4000-8000-000000000001');
INSERT INTO "tags" VALUES(-1,'Glass Harbour/Tide Tables (2012)/01 Slack Water.flac',1,'MUSICBRAINZ_RELEASEGROUPID','musicbrainz_releasegroupid','00000000-0000-4000-8000-000000000101');
INSERT INTO "tags" VALUES(-1,'Glass Harbour/Tide Tables (2012)/01 Slack Water.flac',2,'ALBUMARTIST','albumartist','Glass Harbour');
INSERT INTO "tags" VALUES(-1,'Glass Harbour/Tide Tables (2012)/01 Slack Water.flac',3,'MUSICBRAINZ_ALBUMARTISTID','musicbrainz_albumartistid','00000000-0000-4000-8000-000000000201');
INSERT INTO "tags" VALUES(-1,'Glass Harbour/Tide Tables (2012)/01 Slack Water.flac',10,'ALBUM','album','Tide Tables');
INSERT INTO "tags" VALUES(-1,'Glass Harbour/Tide Tables (2012)/02 Neap.flac',0,'MUSICBRAINZ_ALBUMID','musicbrainz_albumid','00000000-0000-4000-8000-000000000001');
INSERT INTO "tags" VALUES(-1,'Glass Harbour/Tide Tables (2012)/02 Neap.flac',1,'MUSICBRAINZ_RELEASEGROUPID','musicbrainz_releasegroupid','00000000-0000-4000-8000-000000000101');
INSERT INTO "tags" VALUES(-1,'Glass Harbour/Tide Tables (2012)/02 Neap.flac',2,'ALBUMARTIST','albumartist','Glass Harbour');
INSERT INTO "tags" VALUES(-1,'Glass Harbour/Tide Tables (2012)/02 Neap.flac',3,'MUSICBRAINZ_ALBUMARTISTID','musicbrainz_albumartistid','00000000-0000-4000-8000-000000000201');
INSERT INTO "tags" VALUES(-1,'Glass Harbour/Tide Tables (2012)/02 Neap.flac',10,'ALBUM','album','Tide Tables');
INSERT INTO "tags" VALUES(-1,'Glass Harbour/Tide Tables (2012)/03 Spring Tide.flac',0,'MUSICBRAINZ_ALBUMID','musicbrainz_albumid','00000000-0000-4000-8000-000000000001');
INSERT INTO "tags" VALUES(-1,'Glass Harbour/Tide Tables (2012)/03 Spring Tide.flac',1,'MUSICBRAINZ_RELEASEGROUPID','musicbrainz_releasegroupid','00000000-0000-4000-8000-000000000101');
INSERT INTO "tags" VALUES(-1,'Glass Harbour/Tide Tables (2012)/03 Spring Tide.flac',2,'ALBUMARTIST','albumartist','Glass Harbour');
INSERT INTO "tags" VALUES(-1,'Glass Harbour/Tide Tables (2012)/03 Spring Tide.flac',3,'MUSICBRAINZ_ALBUMARTISTID','musicbrainz_albumartistid','00000000-0000-4000-8000-000000000201');
INSERT INTO "tags" VALUES(-1,'Glass Harbour/Tide Tables (2012)/03 Spring Tide.flac',10,'ALBUM','album','Tide Tables');
INSERT INTO "tags" VALUES(-1,'Glass Harbour/Tide Tables (2012)/04 Ebb.flac',0,'MUSICBRAINZ_ALBUMID','musicbrainz_albumid','00000000-0000-4000-8000-000000000001');
INSERT INTO "tags" VALUES(-1,'Glass Harbour/Tide Tables (2012)/04 Ebb.flac',1,'MUSICBRAINZ_RELEASEGROUPID','musicbrainz_releasegroupid','00000000-0000-4000-8000-000000000101');
INSERT INTO "tags" VALUES(-1,'Glass Harbour/Tide Tables (2012)/04 Ebb.flac',2,'ALBUMARTIST','albumartist','Glass Harbour');
INSERT INTO "tags" VALUES(-1,'Glass Harbour/Tide Tables (2012)/04 Ebb.flac',3,'MUSICBRAINZ_ALBUMARTISTID','musicbrainz_albumartistid','00000000-0000-4000-8000-000000000201');
INSERT INTO "tags" VALUES(-1,'Glass Harbour/Tide Tables (2012)/04 Ebb.flac',10,'ALBUM','album','Tide Tables');
INSERT INTO "tags" VALUES(-1,'Glass Harbour/Tide Tables (2012)/05 Flood.flac',0,'MUSICBRAINZ_ALBUMID','musicbrainz_albumid','00000000-0000-4000-8000-000000000001');
INSERT INTO "tags" VALUES(-1,'Glass Harbour/Tide Tables (2012)/05 Flood.flac',1,'MUSICBRAINZ_RELEASEGROUPID','musicbrainz_releasegroupid','00000000-0000-4000-8000-000000000101');
INSERT INTO "tags" VALUES(-1,'Glass Harbour/Tide Tables (2012)/05 Flood.flac',2,'ALBUMARTIST','albumartist','Glass Harbour');
INSERT INTO "tags" VALUES(-1,'Glass Harbour/Tide Tables (2012)/05 Flood.flac',3,'MUSICBRAINZ_ALBUMARTISTID','musicbrainz_albumartistid','00000000-0000-4000-8000-000000000201');
INSERT INTO "tags" VALUES(-1,'Glass Harbour/Tide Tables (2012)/05 Flood.flac',10,'ALBUM','album','Tide Tables');
INSERT INTO "tags" VALUES(-1,'Glass Harbour/Tide Tables (2012)/06 Low Water.flac',0,'MUSICBRAINZ_ALBUMID','musicbrainz_albumid','00000000-0000-4000-8000-000000000001');
INSERT INTO "tags" VALUES(-1,'Glass Harbour/Tide Tables (2012)/06 Low Water.flac',1,'MUSICBRAINZ_RELEASEGROUPID','musicbrainz_releasegroupid','00000000-0000-4000-8000-000000000101');
INSERT INTO "tags" VALUES(-1,'Glass Harbour/Tide Tables (2012)/06 Low Water.flac',2,'ALBUMARTIST','albumartist','Glass Harbour');
INSERT INTO "tags" VALUES(-1,'Glass Harbour/Tide Tables (2012)/06 Low Water.flac',3,'MUSICBRAINZ_ALBUMARTISTID','musicbrainz_albumartistid','00000000-0000-4000-8000-000000000201');
INSERT INTO "tags" VALUES(-1,'Glass Harbour/Tide Tables (2012)/06 Low Water.flac',10,'ALBUM','album','Tide Tables');
INSERT INTO "tags" VALUES(-1,'Kite Theory/Night Walks EP (2020)/01 Lamplight.mp3',0,'MUSICBRAINZ_ALBUMID','musicbrainz_albumid','00000000-0000-4000-8000-000000000003');
INSERT INTO "tags" VALUES(-1,'Kite Theory/Night Walks EP (2020)/01 Lamplight.mp3',1,'MUSICBRAINZ_RELEASEGROUPID','musicbrainz_releasegroupid','00000000-0000-4000-8000-000000000103');
INSERT INTO "tags" VALUES(-1,'Kite Theory/Night Walks EP (2020)/01 Lamplight.mp3',10,'ALBUM','album','Night Walks EP');
INSERT INTO "tags" VALUES(-1,'Kite Theory/Night Walks EP (2020)/01 Lamplight.mp3',11,'ALBUMARTIST','albumartist','Kite Theory');
INSERT INTO "tags" VALUES(-1,'Kite Theory/Night Walks EP (2020)/02 Crossing.mp3',0,'MUSICBRAINZ_ALBUMID','musicbrainz_albumid','00000000-0000-4000-8000-000000000003');
INSERT INTO "tags" VALUES(-1,'Kite Theory/Night Walks EP (2020)/02 Crossing.mp3',1,'MUSICBRAINZ_RELEASEGROUPID','musicbrainz_releasegroupid','00000000-0000-4000-8000-000000000103');
INSERT INTO "tags" VALUES(-1,'Kite Theory/Night Walks EP (2020)/02 Crossing.mp3',10,'ALBUM','album','Night Walks EP');
INSERT INTO "tags" VALUES(-1,'Kite Theory/Night Walks EP (2020)/02 Crossing.mp3',11,'ALBUMARTIST','albumartist','Kite Theory');
INSERT INTO "tags" VALUES(-1,'Kite Theory/Night Walks EP (2020)/03 Home.mp3',0,'MUSICBRAINZ_ALBUMID','musicbrainz_albumid','00000000-0000-4000-8000-000000000003');
INSERT INTO "tags" VALUES(-1,'Kite Theory/Night Walks EP (2020)/03 Home.mp3',1,'MUSICBRAINZ_RELEASEGROUPID','musicbrainz_releasegroupid','00000000-0000-4000-8000-000000000103');
INSERT INTO "tags" VALUES(-1,'Kite Theory/Night Walks EP (2020)/03 Home.mp3',10,'ALBUM','album','Night Walks EP');
INSERT INTO "tags" VALUES(-1,'Kite Theory/Night Walks EP (2020)/03 Home.mp3',11,'ALBUMARTIST','albumartist','Kite Theory');
INSERT INTO "tags" VALUES(-1,'Kite Theory/Undated (no year)/01 Morning.flac',0,'MUSICBRAINZ_ALBUMID','musicbrainz_albumid','00000000-0000-4000-8000-000000000001');
INSERT INTO "tags" VALUES(-1,'Kite Theory/Undated (no year)/01 Morning.flac',10,'ALBUM','album','Undated');
INSERT INTO "tags" VALUES(-1,'Kite Theory/Undated (no year)/01 Morning.flac',11,'ALBUMARTIST','albumartist','Kite Theory');
INSERT INTO "tags" VALUES(-1,'Noor Field/Signal (2021)/01 Signal.flac',0,'MUSICBRAINZ_ALBUMID','musicbrainz_albumid','00000000-0000-4000-8000-000000000007');
INSERT INTO "tags" VALUES(-1,'Noor Field/Signal (2021)/01 Signal.flac',1,'MUSICBRAINZ_RELEASEGROUPID','musicbrainz_releasegroupid','00000000-0000-4000-8000-000000000107');
INSERT INTO "tags" VALUES(-1,'Noor Field/Signal (2021)/01 Signal.flac',10,'ALBUM','album','Signal');
INSERT INTO "tags" VALUES(-1,'Noor Field/Signal (2021)/01 Signal.flac',11,'ALBUMARTIST','albumartist','Noor Field');
INSERT INTO "tags" VALUES(-1,'Noor Field/Two Rooms (2019)/1-01 Hall.flac',0,'MUSICBRAINZ_ALBUMID','musicbrainz_albumid','00000000-0000-4000-8000-000000000002');
INSERT INTO "tags" VALUES(-1,'Noor Field/Two Rooms (2019)/1-01 Hall.flac',1,'MUSICBRAINZ_RELEASEGROUPID','musicbrainz_releasegroupid','00000000-0000-4000-8000-000000000102');
INSERT INTO "tags" VALUES(-1,'Noor Field/Two Rooms (2019)/1-01 Hall.flac',10,'ALBUM','album','Two Rooms');
INSERT INTO "tags" VALUES(-1,'Noor Field/Two Rooms (2019)/1-01 Hall.flac',11,'ALBUMARTIST','albumartist','Noor Field');
INSERT INTO "tags" VALUES(-1,'Noor Field/Two Rooms (2019)/1-02 Stair.flac',0,'MUSICBRAINZ_ALBUMID','musicbrainz_albumid','00000000-0000-4000-8000-000000000002');
INSERT INTO "tags" VALUES(-1,'Noor Field/Two Rooms (2019)/1-02 Stair.flac',1,'MUSICBRAINZ_RELEASEGROUPID','musicbrainz_releasegroupid','00000000-0000-4000-8000-000000000102');
INSERT INTO "tags" VALUES(-1,'Noor Field/Two Rooms (2019)/1-02 Stair.flac',10,'ALBUM','album','Two Rooms');
INSERT INTO "tags" VALUES(-1,'Noor Field/Two Rooms (2019)/1-02 Stair.flac',11,'ALBUMARTIST','albumartist','Noor Field');
INSERT INTO "tags" VALUES(-1,'Noor Field/Two Rooms (2019)/1-03 Door.flac',0,'MUSICBRAINZ_ALBUMID','musicbrainz_albumid','00000000-0000-4000-8000-000000000002');
INSERT INTO "tags" VALUES(-1,'Noor Field/Two Rooms (2019)/1-03 Door.flac',1,'MUSICBRAINZ_RELEASEGROUPID','musicbrainz_releasegroupid','00000000-0000-4000-8000-000000000102');
INSERT INTO "tags" VALUES(-1,'Noor Field/Two Rooms (2019)/1-03 Door.flac',10,'ALBUM','album','Two Rooms');
INSERT INTO "tags" VALUES(-1,'Noor Field/Two Rooms (2019)/1-03 Door.flac',11,'ALBUMARTIST','albumartist','Noor Field');
INSERT INTO "tags" VALUES(-1,'Noor Field/Two Rooms (2019)/2-01 Window.flac',0,'MUSICBRAINZ_ALBUMID','musicbrainz_albumid','00000000-0000-4000-8000-000000000002');
INSERT INTO "tags" VALUES(-1,'Noor Field/Two Rooms (2019)/2-01 Window.flac',1,'MUSICBRAINZ_RELEASEGROUPID','musicbrainz_releasegroupid','00000000-0000-4000-8000-000000000102');
INSERT INTO "tags" VALUES(-1,'Noor Field/Two Rooms (2019)/2-01 Window.flac',10,'ALBUM','album','Two Rooms');
INSERT INTO "tags" VALUES(-1,'Noor Field/Two Rooms (2019)/2-01 Window.flac',11,'ALBUMARTIST','albumartist','Noor Field');
INSERT INTO "tags" VALUES(-1,'Noor Field/Two Rooms (2019)/2-02 Floor.flac',0,'MUSICBRAINZ_ALBUMID','musicbrainz_albumid','00000000-0000-4000-8000-000000000002');
INSERT INTO "tags" VALUES(-1,'Noor Field/Two Rooms (2019)/2-02 Floor.flac',1,'MUSICBRAINZ_RELEASEGROUPID','musicbrainz_releasegroupid','00000000-0000-4000-8000-000000000102');
INSERT INTO "tags" VALUES(-1,'Noor Field/Two Rooms (2019)/2-02 Floor.flac',10,'ALBUM','album','Two Rooms');
INSERT INTO "tags" VALUES(-1,'Noor Field/Two Rooms (2019)/2-02 Floor.flac',11,'ALBUMARTIST','albumartist','Noor Field');
INSERT INTO "tags" VALUES(-1,'Noor Field/Two Rooms (2019)/2-03 Roof.flac',0,'MUSICBRAINZ_ALBUMID','musicbrainz_albumid','00000000-0000-4000-8000-000000000002');
INSERT INTO "tags" VALUES(-1,'Noor Field/Two Rooms (2019)/2-03 Roof.flac',1,'MUSICBRAINZ_RELEASEGROUPID','musicbrainz_releasegroupid','00000000-0000-4000-8000-000000000102');
INSERT INTO "tags" VALUES(-1,'Noor Field/Two Rooms (2019)/2-03 Roof.flac',10,'ALBUM','album','Two Rooms');
INSERT INTO "tags" VALUES(-1,'Noor Field/Two Rooms (2019)/2-03 Roof.flac',11,'ALBUMARTIST','albumartist','Noor Field');
CREATE TABLE tags_due (folder INTEGER NOT NULL, rel TEXT NOT NULL, PRIMARY KEY (folder, rel)) WITHOUT ROWID;
CREATE TABLE track_moved (old INTEGER PRIMARY KEY, id INTEGER NOT NULL, followed INTEGER NOT NULL DEFAULT 0);
CREATE TABLE tracks (id INTEGER PRIMARY KEY AUTOINCREMENT, born INTEGER NOT NULL, retired_at INTEGER, record INTEGER, disc INTEGER, number INTEGER, back INTEGER, was_rel TEXT, was_ms INTEGER, was_title TEXT, was_artist TEXT, was_album TEXT, was_recording TEXT, was_folder INTEGER, was_gone INTEGER);
INSERT INTO "tracks" VALUES(1,1760000000,NULL,1,1,1,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "tracks" VALUES(2,1760000000,NULL,1,1,2,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "tracks" VALUES(3,1760000000,NULL,1,1,3,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "tracks" VALUES(4,1760000000,NULL,1,1,4,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "tracks" VALUES(5,1760000000,NULL,1,1,5,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "tracks" VALUES(6,1760000000,NULL,1,1,6,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "tracks" VALUES(7,1760000100,NULL,2,1,1,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "tracks" VALUES(8,1760000100,NULL,2,1,2,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "tracks" VALUES(9,1760000100,NULL,2,1,3,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "tracks" VALUES(10,1760000100,NULL,2,2,1,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "tracks" VALUES(11,1760000100,NULL,2,2,2,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "tracks" VALUES(12,1760000100,NULL,2,2,3,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "tracks" VALUES(13,1760000200,NULL,3,1,1,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "tracks" VALUES(14,1760000200,NULL,3,1,2,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "tracks" VALUES(15,1760000200,NULL,3,1,3,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "tracks" VALUES(16,1760000300,NULL,4,1,1,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "tracks" VALUES(17,1760000300,NULL,4,1,2,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "tracks" VALUES(18,1760000300,NULL,4,1,3,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "tracks" VALUES(19,1760000300,NULL,4,1,4,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "tracks" VALUES(20,1760000400,1796728702,5,1,1,NULL,'Various Artists/Late Train OST (2005)/01 Platform.flac',200000,NULL,NULL,'Late Train OST',NULL,-1,1794000000);
INSERT INTO "tracks" VALUES(21,1760000400,NULL,5,1,2,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "tracks" VALUES(22,1760000400,NULL,5,1,3,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "tracks" VALUES(23,1760000400,NULL,5,1,4,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "tracks" VALUES(24,1760000400,NULL,5,1,5,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "tracks" VALUES(25,1760000500,1794500000,6,1,1,NULL,'Glass Harbour/Partial Shore (2011)/01 Sandbar.flac',201000,'Sandbar','Glass Harbour','Partial Shore',NULL,NULL,NULL);
INSERT INTO "tracks" VALUES(26,1760000500,1794500000,6,1,2,NULL,'Glass Harbour/Partial Shore (2011)/02 Groyne.flac',187000,'Groyne','Glass Harbour','Partial Shore',NULL,NULL,NULL);
INSERT INTO "tracks" VALUES(27,1760000500,1794500000,6,1,5,NULL,'Glass Harbour/Partial Shore (2011)/05 Breakwater.flac',243000,'Breakwater','Glass Harbour','Partial Shore',NULL,NULL,NULL);
INSERT INTO "tracks" VALUES(28,1794200000,NULL,7,1,1,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "tracks" VALUES(29,1794600100,NULL,9,1,1,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "tracks" VALUES(30,1794600100,NULL,9,1,2,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "tracks" VALUES(31,1794600100,NULL,9,1,3,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "tracks" VALUES(32,1794600100,NULL,9,2,1,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "tracks" VALUES(33,1794600100,NULL,9,2,2,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "tracks" VALUES(34,1794600100,NULL,9,2,3,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "tracks" VALUES(35,1794600000,NULL,8,1,1,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "tracks" VALUES(36,1794600000,NULL,8,1,2,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "tracks" VALUES(37,1794600000,NULL,8,1,5,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "tracks" VALUES(38,1794700000,NULL,10,1,1,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "tracks" VALUES(39,1794700000,NULL,10,1,2,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "tracks" VALUES(40,1794700100,NULL,11,1,1,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "tracks" VALUES(41,1794700100,NULL,11,1,2,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "tracks" VALUES(42,1794800000,NULL,12,1,1,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "tracks" VALUES(43,1794800000,NULL,12,1,2,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "tracks" VALUES(44,1794800000,NULL,12,1,3,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL);
CREATE INDEX source_ids_by_file ON source_ids (folder, rel);
CREATE INDEX artists_by_key ON artists (key);
CREATE UNIQUE INDEX album_moved_one_record ON album_moved (old) WHERE form = 'id';
CREATE INDEX files_by_track ON files (track);
CREATE INDEX tracks_by_record ON tracks (record);
CREATE UNIQUE INDEX index_log_one ON index_log (kind, item);
CREATE INDEX analysis_band_wave_form ON analysis_band_wave (folder, rel, form);
CREATE INDEX references_of ON "references" (subject);
CREATE UNIQUE INDEX references_one ON "references" (source, kind, value) WHERE kind IN ('release', 'album', 'artist', 'label');
CREATE INDEX labels_by_key ON labels (key);
CREATE INDEX record_artists_by_artist ON record_artists (artist, record);
CREATE INDEX record_credit_hand_by_artist ON record_credit_hand (artist);
CREATE INDEX record_labels_by_label ON record_labels (label, record);
CREATE INDEX placements_record ON placements (record);
CREATE INDEX discogs_masters_by_master ON discogs_masters (master);
CREATE INDEX records_by_names ON records (names);
CREATE UNIQUE INDEX artist_numbers_once ON artist_numbers (key, number);
CREATE INDEX artist_relations_by_ref ON artist_relations (ref, kind);
CREATE UNIQUE INDEX artist_owed_one ON artist_owed (artist);
CREATE INDEX artist_rows_by_ref ON artist_rows (source, ref_kind, ref_value);
CREATE INDEX artist_list_ids_by_value ON artist_list_ids (source, kind, value);
CREATE INDEX label_rows_by_ref ON label_rows (source, ref_kind, ref_value);
CREATE UNIQUE INDEX label_numbers_once ON label_numbers (key, number);
CREATE UNIQUE INDEX label_owed_one ON label_owed (label);
CREATE TRIGGER records_names_unfolded AFTER UPDATE OF artist, title ON records WHEN OLD.artist IS NOT NEW.artist OR OLD.title IS NOT NEW.title
BEGIN UPDATE records SET names = NULL WHERE id = NEW.id; END;
CREATE TRIGGER artist_owed_artists_insert AFTER INSERT ON artists BEGIN DELETE FROM artist_owed WHERE artist IN (SELECT item FROM (SELECT NEW.id AS item));
         INSERT INTO artist_owed (artist) SELECT DISTINCT item FROM (SELECT NEW.id AS item) WHERE item IS NOT NULL; END;
CREATE TRIGGER artist_owed_artists_delete AFTER DELETE ON artists BEGIN DELETE FROM artist_owed WHERE artist IN (SELECT item FROM (SELECT OLD.id AS item));
         INSERT INTO artist_owed (artist) SELECT DISTINCT item FROM (SELECT OLD.id AS item) WHERE item IS NOT NULL; END;
CREATE TRIGGER artist_owed_artists_update AFTER UPDATE ON artists WHEN OLD.name IS NOT NEW.name OR OLD.key IS NOT NEW.key OR OLD.merged_into IS NOT NEW.merged_into BEGIN DELETE FROM artist_owed WHERE artist IN (SELECT item FROM (SELECT NEW.id AS item));
         INSERT INTO artist_owed (artist) SELECT DISTINCT item FROM (SELECT NEW.id AS item) WHERE item IS NOT NULL; END;
CREATE TRIGGER artist_owed_numbers_update AFTER UPDATE ON artist_numbers WHEN OLD.key IS NOT NEW.key OR OLD.number IS NOT NEW.number BEGIN DELETE FROM artist_owed WHERE artist IN (SELECT item FROM (SELECT NEW.artist AS item));
         INSERT INTO artist_owed (artist) SELECT DISTINCT item FROM (SELECT NEW.artist AS item) WHERE item IS NOT NULL; END;
CREATE TRIGGER artist_owed_said_insert AFTER INSERT ON artist_said BEGIN DELETE FROM artist_owed WHERE artist IN (SELECT item FROM (SELECT NEW.artist AS item));
         INSERT INTO artist_owed (artist) SELECT DISTINCT item FROM (SELECT NEW.artist AS item) WHERE item IS NOT NULL; END;
CREATE TRIGGER artist_owed_said_delete AFTER DELETE ON artist_said BEGIN DELETE FROM artist_owed WHERE artist IN (SELECT item FROM (SELECT OLD.artist AS item));
         INSERT INTO artist_owed (artist) SELECT DISTINCT item FROM (SELECT OLD.artist AS item) WHERE item IS NOT NULL; END;
CREATE TRIGGER artist_owed_said_update AFTER UPDATE ON artist_said WHEN OLD.name IS NOT NEW.name OR OLD.at IS NOT NEW.at BEGIN DELETE FROM artist_owed WHERE artist IN (SELECT item FROM (SELECT NEW.artist AS item));
         INSERT INTO artist_owed (artist) SELECT DISTINCT item FROM (SELECT NEW.artist AS item) WHERE item IS NOT NULL; END;
CREATE TRIGGER artist_owed_credits_insert AFTER INSERT ON record_artists BEGIN DELETE FROM artist_owed WHERE artist IN (SELECT item FROM (SELECT NEW.artist AS item));
         INSERT INTO artist_owed (artist) SELECT DISTINCT item FROM (SELECT NEW.artist AS item) WHERE item IS NOT NULL; END;
CREATE TRIGGER artist_owed_credits_delete AFTER DELETE ON record_artists BEGIN DELETE FROM artist_owed WHERE artist IN (SELECT item FROM (SELECT OLD.artist AS item));
         INSERT INTO artist_owed (artist) SELECT DISTINCT item FROM (SELECT OLD.artist AS item) WHERE item IS NOT NULL; END;
CREATE TRIGGER artist_owed_credits_update AFTER UPDATE ON record_artists WHEN OLD.artist IS NOT NEW.artist OR OLD.record IS NOT NEW.record OR OLD.position IS NOT NEW.position BEGIN DELETE FROM artist_owed WHERE artist IN (SELECT item FROM (SELECT OLD.artist AS item));
         INSERT INTO artist_owed (artist) SELECT DISTINCT item FROM (SELECT OLD.artist AS item) WHERE item IS NOT NULL; DELETE FROM artist_owed WHERE artist IN (SELECT item FROM (SELECT NEW.artist AS item));
         INSERT INTO artist_owed (artist) SELECT DISTINCT item FROM (SELECT NEW.artist AS item) WHERE item IS NOT NULL; END;
CREATE TRIGGER artist_owed_references_insert AFTER INSERT ON "references" BEGIN DELETE FROM artist_owed WHERE artist IN (SELECT item FROM (SELECT CAST(substr(NEW.subject, 4) AS INTEGER) AS item WHERE NEW.subject GLOB 'ar-[0-9]*' AND NOT substr(NEW.subject, 4) GLOB '*[^0-9]*'));
         INSERT INTO artist_owed (artist) SELECT DISTINCT item FROM (SELECT CAST(substr(NEW.subject, 4) AS INTEGER) AS item WHERE NEW.subject GLOB 'ar-[0-9]*' AND NOT substr(NEW.subject, 4) GLOB '*[^0-9]*') WHERE item IS NOT NULL; END;
CREATE TRIGGER artist_owed_references_delete AFTER DELETE ON "references" BEGIN DELETE FROM artist_owed WHERE artist IN (SELECT item FROM (SELECT CAST(substr(OLD.subject, 4) AS INTEGER) AS item WHERE OLD.subject GLOB 'ar-[0-9]*' AND NOT substr(OLD.subject, 4) GLOB '*[^0-9]*'));
         INSERT INTO artist_owed (artist) SELECT DISTINCT item FROM (SELECT CAST(substr(OLD.subject, 4) AS INTEGER) AS item WHERE OLD.subject GLOB 'ar-[0-9]*' AND NOT substr(OLD.subject, 4) GLOB '*[^0-9]*') WHERE item IS NOT NULL; END;
CREATE TRIGGER artist_owed_references_update AFTER UPDATE ON "references" WHEN OLD.subject IS NOT NEW.subject OR OLD.value IS NOT NEW.value OR OLD.how IS NOT NEW.how BEGIN DELETE FROM artist_owed WHERE artist IN (SELECT item FROM (SELECT CAST(substr(OLD.subject, 4) AS INTEGER) AS item WHERE OLD.subject GLOB 'ar-[0-9]*' AND NOT substr(OLD.subject, 4) GLOB '*[^0-9]*'));
         INSERT INTO artist_owed (artist) SELECT DISTINCT item FROM (SELECT CAST(substr(OLD.subject, 4) AS INTEGER) AS item WHERE OLD.subject GLOB 'ar-[0-9]*' AND NOT substr(OLD.subject, 4) GLOB '*[^0-9]*') WHERE item IS NOT NULL; DELETE FROM artist_owed WHERE artist IN (SELECT item FROM (SELECT CAST(substr(NEW.subject, 4) AS INTEGER) AS item WHERE NEW.subject GLOB 'ar-[0-9]*' AND NOT substr(NEW.subject, 4) GLOB '*[^0-9]*'));
         INSERT INTO artist_owed (artist) SELECT DISTINCT item FROM (SELECT CAST(substr(NEW.subject, 4) AS INTEGER) AS item WHERE NEW.subject GLOB 'ar-[0-9]*' AND NOT substr(NEW.subject, 4) GLOB '*[^0-9]*') WHERE item IS NOT NULL; END;
CREATE TRIGGER artist_owed_relations_insert AFTER INSERT ON artist_relations BEGIN DELETE FROM artist_owed WHERE artist IN (SELECT item FROM (SELECT NEW.artist AS item));
         INSERT INTO artist_owed (artist) SELECT DISTINCT item FROM (SELECT NEW.artist AS item) WHERE item IS NOT NULL; END;
CREATE TRIGGER artist_owed_relations_delete AFTER DELETE ON artist_relations BEGIN DELETE FROM artist_owed WHERE artist IN (SELECT item FROM (SELECT OLD.artist AS item));
         INSERT INTO artist_owed (artist) SELECT DISTINCT item FROM (SELECT OLD.artist AS item) WHERE item IS NOT NULL; END;
CREATE TRIGGER artist_owed_relations_update AFTER UPDATE ON artist_relations WHEN OLD.artist IS NOT NEW.artist OR OLD.ref IS NOT NEW.ref OR OLD.name IS NOT NEW.name OR OLD.past IS NOT NEW.past BEGIN DELETE FROM artist_owed WHERE artist IN (SELECT item FROM (SELECT OLD.artist AS item));
         INSERT INTO artist_owed (artist) SELECT DISTINCT item FROM (SELECT OLD.artist AS item) WHERE item IS NOT NULL; DELETE FROM artist_owed WHERE artist IN (SELECT item FROM (SELECT NEW.artist AS item));
         INSERT INTO artist_owed (artist) SELECT DISTINCT item FROM (SELECT NEW.artist AS item) WHERE item IS NOT NULL; END;
CREATE TRIGGER artist_owed_rows_insert AFTER INSERT ON artist_rows BEGIN DELETE FROM artist_owed WHERE artist = NEW.artist; INSERT INTO artist_owed (artist) VALUES (NEW.artist); END;
CREATE TRIGGER artist_owed_rows_delete AFTER DELETE ON artist_rows BEGIN DELETE FROM artist_owed WHERE artist = OLD.artist; INSERT INTO artist_owed (artist) VALUES (OLD.artist); END;
CREATE TRIGGER label_owed_labels_insert AFTER INSERT ON labels BEGIN DELETE FROM label_owed WHERE label IN (SELECT item FROM (SELECT NEW.id AS item));
         INSERT INTO label_owed (label) SELECT DISTINCT item FROM (SELECT NEW.id AS item) WHERE item IS NOT NULL; END;
CREATE TRIGGER label_owed_labels_delete AFTER DELETE ON labels BEGIN DELETE FROM label_owed WHERE label IN (SELECT item FROM (SELECT OLD.id AS item));
         INSERT INTO label_owed (label) SELECT DISTINCT item FROM (SELECT OLD.id AS item) WHERE item IS NOT NULL; END;
CREATE TRIGGER label_owed_labels_update AFTER UPDATE ON labels WHEN OLD.name IS NOT NEW.name OR OLD.key IS NOT NEW.key OR OLD.merged_into IS NOT NEW.merged_into BEGIN DELETE FROM label_owed WHERE label IN (SELECT item FROM (SELECT NEW.id AS item));
         INSERT INTO label_owed (label) SELECT DISTINCT item FROM (SELECT NEW.id AS item) WHERE item IS NOT NULL; END;
CREATE TRIGGER label_owed_numbers_update AFTER UPDATE ON label_numbers WHEN OLD.key IS NOT NEW.key OR OLD.number IS NOT NEW.number BEGIN DELETE FROM label_owed WHERE label IN (SELECT item FROM (SELECT NEW.label AS item));
         INSERT INTO label_owed (label) SELECT DISTINCT item FROM (SELECT NEW.label AS item) WHERE item IS NOT NULL; END;
CREATE TRIGGER label_owed_ties_insert AFTER INSERT ON record_labels BEGIN DELETE FROM label_owed WHERE label IN (SELECT item FROM (SELECT NEW.label AS item));
         INSERT INTO label_owed (label) SELECT DISTINCT item FROM (SELECT NEW.label AS item) WHERE item IS NOT NULL; DELETE FROM labels_bare WHERE label = NEW.label; END;
CREATE TRIGGER label_owed_ties_delete AFTER DELETE ON record_labels BEGIN DELETE FROM label_owed WHERE label IN (SELECT item FROM (SELECT OLD.label AS item));
         INSERT INTO label_owed (label) SELECT DISTINCT item FROM (SELECT OLD.label AS item) WHERE item IS NOT NULL; INSERT OR REPLACE INTO labels_bare (label, since) SELECT OLD.label, CAST(strftime('%s', 'now') AS INTEGER)
                 WHERE NOT EXISTS (SELECT 1 FROM record_labels WHERE label = OLD.label); END;
CREATE TRIGGER label_owed_ties_update AFTER UPDATE ON record_labels WHEN OLD.label IS NOT NEW.label OR OLD.record IS NOT NEW.record OR OLD.catno IS NOT NEW.catno BEGIN DELETE FROM label_owed WHERE label IN (SELECT item FROM (SELECT OLD.label AS item));
         INSERT INTO label_owed (label) SELECT DISTINCT item FROM (SELECT OLD.label AS item) WHERE item IS NOT NULL; DELETE FROM label_owed WHERE label IN (SELECT item FROM (SELECT NEW.label AS item));
         INSERT INTO label_owed (label) SELECT DISTINCT item FROM (SELECT NEW.label AS item) WHERE item IS NOT NULL; INSERT OR REPLACE INTO labels_bare (label, since) SELECT OLD.label, CAST(strftime('%s', 'now') AS INTEGER)
                 WHERE NOT EXISTS (SELECT 1 FROM record_labels WHERE label = OLD.label); DELETE FROM labels_bare WHERE label = NEW.label; END;
CREATE TRIGGER label_owed_rows_insert AFTER INSERT ON label_rows BEGIN DELETE FROM label_owed WHERE label IN (SELECT item FROM (SELECT NEW.label AS item));
         INSERT INTO label_owed (label) SELECT DISTINCT item FROM (SELECT NEW.label AS item) WHERE item IS NOT NULL; END;
CREATE TRIGGER label_owed_rows_delete AFTER DELETE ON label_rows BEGIN DELETE FROM label_owed WHERE label IN (SELECT item FROM (SELECT OLD.label AS item));
         INSERT INTO label_owed (label) SELECT DISTINCT item FROM (SELECT OLD.label AS item) WHERE item IS NOT NULL; END;
CREATE TRIGGER label_owed_reads_insert AFTER INSERT ON label_reads BEGIN DELETE FROM label_owed WHERE label IN (SELECT item FROM (SELECT NEW.label AS item));
         INSERT INTO label_owed (label) SELECT DISTINCT item FROM (SELECT NEW.label AS item) WHERE item IS NOT NULL; END;
CREATE TRIGGER label_owed_reads_delete AFTER DELETE ON label_reads BEGIN DELETE FROM label_owed WHERE label IN (SELECT item FROM (SELECT OLD.label AS item));
         INSERT INTO label_owed (label) SELECT DISTINCT item FROM (SELECT OLD.label AS item) WHERE item IS NOT NULL; END;
CREATE TRIGGER label_owed_reads_update AFTER UPDATE ON label_reads WHEN OLD.at IS NOT NEW.at OR OLD.next IS NOT NEW.next BEGIN DELETE FROM label_owed WHERE label IN (SELECT item FROM (SELECT NEW.label AS item));
         INSERT INTO label_owed (label) SELECT DISTINCT item FROM (SELECT NEW.label AS item) WHERE item IS NOT NULL; END;
CREATE TRIGGER label_owed_said_insert AFTER INSERT ON label_said BEGIN DELETE FROM label_owed WHERE label IN (SELECT item FROM (SELECT NEW.label AS item));
         INSERT INTO label_owed (label) SELECT DISTINCT item FROM (SELECT NEW.label AS item) WHERE item IS NOT NULL; END;
CREATE TRIGGER label_owed_references_insert AFTER INSERT ON "references" BEGIN DELETE FROM label_owed WHERE label IN (SELECT item FROM (SELECT CAST(substr(NEW.subject, 4) AS INTEGER) AS item WHERE NEW.subject GLOB 'la-[0-9]*' AND NOT substr(NEW.subject, 4) GLOB '*[^0-9]*'));
         INSERT INTO label_owed (label) SELECT DISTINCT item FROM (SELECT CAST(substr(NEW.subject, 4) AS INTEGER) AS item WHERE NEW.subject GLOB 'la-[0-9]*' AND NOT substr(NEW.subject, 4) GLOB '*[^0-9]*') WHERE item IS NOT NULL; END;
CREATE TRIGGER label_owed_references_delete AFTER DELETE ON "references" BEGIN DELETE FROM label_owed WHERE label IN (SELECT item FROM (SELECT CAST(substr(OLD.subject, 4) AS INTEGER) AS item WHERE OLD.subject GLOB 'la-[0-9]*' AND NOT substr(OLD.subject, 4) GLOB '*[^0-9]*'));
         INSERT INTO label_owed (label) SELECT DISTINCT item FROM (SELECT CAST(substr(OLD.subject, 4) AS INTEGER) AS item WHERE OLD.subject GLOB 'la-[0-9]*' AND NOT substr(OLD.subject, 4) GLOB '*[^0-9]*') WHERE item IS NOT NULL; END;
CREATE TRIGGER label_owed_references_update AFTER UPDATE ON "references" WHEN OLD.subject IS NOT NEW.subject OR OLD.value IS NOT NEW.value OR OLD.how IS NOT NEW.how BEGIN DELETE FROM label_owed WHERE label IN (SELECT item FROM (SELECT CAST(substr(OLD.subject, 4) AS INTEGER) AS item WHERE OLD.subject GLOB 'la-[0-9]*' AND NOT substr(OLD.subject, 4) GLOB '*[^0-9]*'));
         INSERT INTO label_owed (label) SELECT DISTINCT item FROM (SELECT CAST(substr(OLD.subject, 4) AS INTEGER) AS item WHERE OLD.subject GLOB 'la-[0-9]*' AND NOT substr(OLD.subject, 4) GLOB '*[^0-9]*') WHERE item IS NOT NULL; DELETE FROM label_owed WHERE label IN (SELECT item FROM (SELECT CAST(substr(NEW.subject, 4) AS INTEGER) AS item WHERE NEW.subject GLOB 'la-[0-9]*' AND NOT substr(NEW.subject, 4) GLOB '*[^0-9]*'));
         INSERT INTO label_owed (label) SELECT DISTINCT item FROM (SELECT CAST(substr(NEW.subject, 4) AS INTEGER) AS item WHERE NEW.subject GLOB 'la-[0-9]*' AND NOT substr(NEW.subject, 4) GLOB '*[^0-9]*') WHERE item IS NOT NULL; END;
CREATE TRIGGER index_files_insert AFTER INSERT ON files BEGIN DELETE FROM index_log WHERE kind = 'track' AND item IN (SELECT item FROM (SELECT NEW.track AS item));
         INSERT INTO index_log (kind, item) SELECT DISTINCT 'track', item FROM (SELECT NEW.track AS item) WHERE item IS NOT NULL; END;
CREATE TRIGGER index_files_delete AFTER DELETE ON files BEGIN DELETE FROM index_log WHERE kind = 'track' AND item IN (SELECT item FROM (SELECT OLD.track AS item));
         INSERT INTO index_log (kind, item) SELECT DISTINCT 'track', item FROM (SELECT OLD.track AS item) WHERE item IS NOT NULL; END;
CREATE TRIGGER index_files_update AFTER UPDATE ON files WHEN OLD.folder IS NOT NEW.folder OR OLD.rel IS NOT NEW.rel OR OLD.track IS NOT NEW.track OR OLD.state IS NOT NEW.state OR OLD.format IS NOT NEW.format OR OLD.bitrate IS NOT NEW.bitrate OR OLD.duration_ms IS NOT NEW.duration_ms OR OLD.gone_at IS NOT NEW.gone_at OR OLD.trashed IS NOT NEW.trashed OR OLD.bits IS NOT NEW.bits OR OLD.rate IS NOT NEW.rate OR OLD.came IS NOT NEW.came OR OLD.size IS NOT NEW.size BEGIN DELETE FROM index_log WHERE kind = 'track' AND item IN (SELECT item FROM (SELECT OLD.track AS item UNION SELECT NEW.track));
         INSERT INTO index_log (kind, item) SELECT DISTINCT 'track', item FROM (SELECT OLD.track AS item UNION SELECT NEW.track) WHERE item IS NOT NULL; END;
CREATE TRIGGER index_tags_insert AFTER INSERT ON tags BEGIN DELETE FROM index_log WHERE kind = 'track' AND item IN (SELECT item FROM (SELECT track AS item FROM files WHERE folder = NEW.folder AND rel = NEW.rel));
         INSERT INTO index_log (kind, item) SELECT DISTINCT 'track', item FROM (SELECT track AS item FROM files WHERE folder = NEW.folder AND rel = NEW.rel) WHERE item IS NOT NULL; END;
CREATE TRIGGER index_tags_delete AFTER DELETE ON tags BEGIN DELETE FROM index_log WHERE kind = 'track' AND item IN (SELECT item FROM (SELECT track AS item FROM files WHERE folder = OLD.folder AND rel = OLD.rel));
         INSERT INTO index_log (kind, item) SELECT DISTINCT 'track', item FROM (SELECT track AS item FROM files WHERE folder = OLD.folder AND rel = OLD.rel) WHERE item IS NOT NULL; END;
CREATE TRIGGER index_tags_update AFTER UPDATE ON tags WHEN OLD.name IS NOT NEW.name OR OLD.value IS NOT NEW.value BEGIN DELETE FROM index_log WHERE kind = 'track' AND item IN (SELECT item FROM (SELECT track AS item FROM files WHERE folder = NEW.folder AND rel = NEW.rel));
         INSERT INTO index_log (kind, item) SELECT DISTINCT 'track', item FROM (SELECT track AS item FROM files WHERE folder = NEW.folder AND rel = NEW.rel) WHERE item IS NOT NULL; END;
CREATE TRIGGER index_tracks_update AFTER UPDATE ON tracks WHEN OLD.born IS NOT NEW.born OR OLD.record IS NOT NEW.record OR OLD.disc IS NOT NEW.disc OR OLD.number IS NOT NEW.number OR OLD.retired_at IS NOT NEW.retired_at BEGIN DELETE FROM index_log WHERE kind = 'track' AND item IN (SELECT item FROM (SELECT NEW.id AS item));
         INSERT INTO index_log (kind, item) SELECT DISTINCT 'track', item FROM (SELECT NEW.id AS item) WHERE item IS NOT NULL; DELETE FROM index_log WHERE kind = 'record' AND item IN (SELECT item FROM (SELECT OLD.record AS item UNION SELECT NEW.record));
         INSERT INTO index_log (kind, item) SELECT DISTINCT 'record', item FROM (SELECT OLD.record AS item UNION SELECT NEW.record) WHERE item IS NOT NULL; END;
CREATE TRIGGER index_records_insert AFTER INSERT ON records WHEN EXISTS (SELECT 1 FROM tracks WHERE record = NEW.id) BEGIN DELETE FROM index_log WHERE kind = 'record' AND item IN (SELECT item FROM (SELECT NEW.id AS item));
         INSERT INTO index_log (kind, item) SELECT DISTINCT 'record', item FROM (SELECT NEW.id AS item) WHERE item IS NOT NULL; END;
CREATE TRIGGER index_records_update AFTER UPDATE ON records WHEN (OLD.retired_at IS NOT NEW.retired_at OR OLD.title IS NOT NEW.title OR OLD.artist IS NOT NEW.artist OR OLD.year IS NOT NEW.year OR OLD.kind IS NOT NEW.kind) AND EXISTS (SELECT 1 FROM tracks WHERE record = NEW.id) BEGIN DELETE FROM index_log WHERE kind = 'record' AND item IN (SELECT item FROM (SELECT NEW.id AS item));
         INSERT INTO index_log (kind, item) SELECT DISTINCT 'record', item FROM (SELECT NEW.id AS item) WHERE item IS NOT NULL; END;
CREATE TRIGGER index_artists_insert AFTER INSERT ON artists WHEN EXISTS (SELECT 1 FROM record_artists ra JOIN tracks t ON t.record = ra.record WHERE ra.artist = NEW.id) BEGIN DELETE FROM index_log WHERE kind = 'artist' AND item IN (SELECT item FROM (SELECT NEW.id AS item));
         INSERT INTO index_log (kind, item) SELECT DISTINCT 'artist', item FROM (SELECT NEW.id AS item) WHERE item IS NOT NULL; END;
CREATE TRIGGER index_artists_update AFTER UPDATE ON artists WHEN (OLD.name IS NOT NEW.name OR OLD.sort IS NOT NEW.sort OR OLD.key IS NOT NEW.key) AND EXISTS (SELECT 1 FROM record_artists ra JOIN tracks t ON t.record = ra.record WHERE ra.artist = NEW.id) BEGIN DELETE FROM index_log WHERE kind = 'artist' AND item IN (SELECT item FROM (SELECT NEW.id AS item));
         INSERT INTO index_log (kind, item) SELECT DISTINCT 'artist', item FROM (SELECT NEW.id AS item) WHERE item IS NOT NULL; END;
CREATE TRIGGER index_analysis_insert AFTER INSERT ON analysis BEGIN DELETE FROM index_log WHERE kind = 'track' AND item IN (SELECT item FROM (SELECT track AS item FROM files WHERE folder = NEW.folder AND rel = NEW.rel));
         INSERT INTO index_log (kind, item) SELECT DISTINCT 'track', item FROM (SELECT track AS item FROM files WHERE folder = NEW.folder AND rel = NEW.rel) WHERE item IS NOT NULL; END;
CREATE TRIGGER index_analysis_delete AFTER DELETE ON analysis BEGIN DELETE FROM index_log WHERE kind = 'track' AND item IN (SELECT item FROM (SELECT track AS item FROM files WHERE folder = OLD.folder AND rel = OLD.rel));
         INSERT INTO index_log (kind, item) SELECT DISTINCT 'track', item FROM (SELECT track AS item FROM files WHERE folder = OLD.folder AND rel = OLD.rel) WHERE item IS NOT NULL; END;
CREATE TRIGGER index_analysis_update AFTER UPDATE ON analysis WHEN OLD.bpm IS NOT NEW.bpm OR OLD.four IS NOT NEW.four OR OLD.complete IS NOT NEW.complete OR OLD.size IS NOT NEW.size OR OLD.mtime IS NOT NEW.mtime BEGIN DELETE FROM index_log WHERE kind = 'track' AND item IN (SELECT item FROM (SELECT track AS item FROM files WHERE folder = NEW.folder AND rel = NEW.rel));
         INSERT INTO index_log (kind, item) SELECT DISTINCT 'track', item FROM (SELECT track AS item FROM files WHERE folder = NEW.folder AND rel = NEW.rel) WHERE item IS NOT NULL; END;
CREATE TRIGGER index_beats_insert AFTER INSERT ON beat_this BEGIN DELETE FROM index_log WHERE kind = 'track' AND item IN (SELECT item FROM (SELECT track AS item FROM files WHERE folder = NEW.folder AND rel = NEW.rel));
         INSERT INTO index_log (kind, item) SELECT DISTINCT 'track', item FROM (SELECT track AS item FROM files WHERE folder = NEW.folder AND rel = NEW.rel) WHERE item IS NOT NULL; END;
CREATE TRIGGER index_beats_delete AFTER DELETE ON beat_this BEGIN DELETE FROM index_log WHERE kind = 'track' AND item IN (SELECT item FROM (SELECT track AS item FROM files WHERE folder = OLD.folder AND rel = OLD.rel));
         INSERT INTO index_log (kind, item) SELECT DISTINCT 'track', item FROM (SELECT track AS item FROM files WHERE folder = OLD.folder AND rel = OLD.rel) WHERE item IS NOT NULL; END;
CREATE TRIGGER index_beats_update AFTER UPDATE ON beat_this WHEN OLD.meter IS NOT NEW.meter OR OLD.size IS NOT NEW.size OR OLD.mtime IS NOT NEW.mtime BEGIN DELETE FROM index_log WHERE kind = 'track' AND item IN (SELECT item FROM (SELECT track AS item FROM files WHERE folder = NEW.folder AND rel = NEW.rel));
         INSERT INTO index_log (kind, item) SELECT DISTINCT 'track', item FROM (SELECT track AS item FROM files WHERE folder = NEW.folder AND rel = NEW.rel) WHERE item IS NOT NULL; END;
CREATE TRIGGER index_muse_insert AFTER INSERT ON audiomuse BEGIN DELETE FROM index_log WHERE kind = 'track' AND item IN (SELECT item FROM (SELECT NEW.track AS item));
         INSERT INTO index_log (kind, item) SELECT DISTINCT 'track', item FROM (SELECT NEW.track AS item) WHERE item IS NOT NULL; DELETE FROM index_log WHERE kind = 'sound' AND item IN (SELECT item FROM (SELECT NEW.track AS item));
         INSERT INTO index_log (kind, item) SELECT DISTINCT 'sound', item FROM (SELECT NEW.track AS item) WHERE item IS NOT NULL; END;
CREATE TRIGGER index_muse_delete AFTER DELETE ON audiomuse BEGIN DELETE FROM index_log WHERE kind = 'track' AND item IN (SELECT item FROM (SELECT OLD.track AS item));
         INSERT INTO index_log (kind, item) SELECT DISTINCT 'track', item FROM (SELECT OLD.track AS item) WHERE item IS NOT NULL; DELETE FROM index_log WHERE kind = 'sound' AND item IN (SELECT item FROM (SELECT OLD.track AS item));
         INSERT INTO index_log (kind, item) SELECT DISTINCT 'sound', item FROM (SELECT OLD.track AS item) WHERE item IS NOT NULL; END;
CREATE TRIGGER index_muse_update AFTER UPDATE ON audiomuse WHEN OLD.track IS NOT NEW.track OR OLD.energy IS NOT NEW.energy OR OLD.key IS NOT NEW.key OR OLD.style IS NOT NEW.style OR OLD.moods IS NOT NEW.moods OR OLD.embedding IS NOT NEW.embedding BEGIN DELETE FROM index_log WHERE kind = 'track' AND item IN (SELECT item FROM (SELECT OLD.track AS item UNION SELECT NEW.track));
         INSERT INTO index_log (kind, item) SELECT DISTINCT 'track', item FROM (SELECT OLD.track AS item UNION SELECT NEW.track) WHERE item IS NOT NULL; DELETE FROM index_log WHERE kind = 'sound' AND item IN (SELECT item FROM (SELECT OLD.track AS item UNION SELECT NEW.track));
         INSERT INTO index_log (kind, item) SELECT DISTINCT 'sound', item FROM (SELECT OLD.track AS item UNION SELECT NEW.track) WHERE item IS NOT NULL; END;
CREATE TRIGGER index_folders_insert AFTER INSERT ON folders BEGIN DELETE FROM index_log WHERE kind = 'library' AND item IN (SELECT item FROM (SELECT NEW.id AS item WHERE NEW.id >= 0));
         INSERT INTO index_log (kind, item) SELECT DISTINCT 'library', item FROM (SELECT NEW.id AS item WHERE NEW.id >= 0) WHERE item IS NOT NULL; END;
CREATE TRIGGER index_folders_delete AFTER DELETE ON folders BEGIN DELETE FROM index_log WHERE kind = 'library' AND item IN (SELECT item FROM (SELECT OLD.id AS item WHERE OLD.id >= 0));
         INSERT INTO index_log (kind, item) SELECT DISTINCT 'library', item FROM (SELECT OLD.id AS item WHERE OLD.id >= 0) WHERE item IS NOT NULL; END;
CREATE TRIGGER index_folders_update AFTER UPDATE ON folders WHEN OLD.id IS NOT NEW.id OR OLD.path IS NOT NEW.path BEGIN DELETE FROM index_log WHERE kind = 'library' AND item IN (SELECT item FROM (SELECT OLD.id AS item WHERE OLD.id >= 0));
         INSERT INTO index_log (kind, item) SELECT DISTINCT 'library', item FROM (SELECT OLD.id AS item WHERE OLD.id >= 0) WHERE item IS NOT NULL; DELETE FROM index_log WHERE kind = 'library' AND item IN (SELECT item FROM (SELECT NEW.id AS item WHERE NEW.id >= 0));
         INSERT INTO index_log (kind, item) SELECT DISTINCT 'library', item FROM (SELECT NEW.id AS item WHERE NEW.id >= 0) WHERE item IS NOT NULL; END;
CREATE INDEX credits_by_person ON credits (source, person) WHERE person IS NOT NULL;
CREATE UNIQUE INDEX record_owed_one ON record_owed (record);
CREATE TRIGGER owed_records_insert AFTER INSERT ON records BEGIN DELETE FROM record_owed WHERE record IN (SELECT item FROM (SELECT NEW.id AS item));
         INSERT INTO record_owed (record) SELECT DISTINCT item FROM (SELECT NEW.id AS item) WHERE item IS NOT NULL; END;
CREATE TRIGGER owed_records_delete AFTER DELETE ON records BEGIN DELETE FROM record_owed WHERE record IN (SELECT item FROM (SELECT OLD.id AS item));
         INSERT INTO record_owed (record) SELECT DISTINCT item FROM (SELECT OLD.id AS item) WHERE item IS NOT NULL; END;
CREATE TRIGGER owed_records_update AFTER UPDATE ON records WHEN OLD.title IS NOT NEW.title OR OLD.artist IS NOT NEW.artist OR OLD.year IS NOT NEW.year OR OLD.kind IS NOT NEW.kind OR OLD.released IS NOT NEW.released OR OLD.genres IS NOT NEW.genres OR OLD.cover IS NOT NEW.cover OR OLD.counting IS NOT NEW.counting OR OLD.counting_ref IS NOT NEW.counting_ref OR OLD.counted_by_hand IS NOT NEW.counted_by_hand OR OLD.checked_by_hand IS NOT NEW.checked_by_hand OR OLD.merged_into IS NOT NEW.merged_into OR OLD.retired_at IS NOT NEW.retired_at BEGIN DELETE FROM record_owed WHERE record IN (SELECT item FROM (SELECT NEW.id AS item));
         INSERT INTO record_owed (record) SELECT DISTINCT item FROM (SELECT NEW.id AS item) WHERE item IS NOT NULL; END;
CREATE TRIGGER owed_tracks_insert AFTER INSERT ON tracks BEGIN DELETE FROM record_owed WHERE record IN (SELECT item FROM (SELECT NEW.record AS item));
         INSERT INTO record_owed (record) SELECT DISTINCT item FROM (SELECT NEW.record AS item) WHERE item IS NOT NULL; END;
CREATE TRIGGER owed_tracks_delete AFTER DELETE ON tracks BEGIN DELETE FROM record_owed WHERE record IN (SELECT item FROM (SELECT OLD.record AS item));
         INSERT INTO record_owed (record) SELECT DISTINCT item FROM (SELECT OLD.record AS item) WHERE item IS NOT NULL; END;
CREATE TRIGGER owed_tracks_update AFTER UPDATE ON tracks WHEN OLD.record IS NOT NEW.record OR OLD.disc IS NOT NEW.disc OR OLD.number IS NOT NEW.number OR OLD.retired_at IS NOT NEW.retired_at BEGIN DELETE FROM record_owed WHERE record IN (SELECT item FROM (SELECT OLD.record AS item UNION SELECT NEW.record));
         INSERT INTO record_owed (record) SELECT DISTINCT item FROM (SELECT OLD.record AS item UNION SELECT NEW.record) WHERE item IS NOT NULL; END;
CREATE TRIGGER owed_files_insert AFTER INSERT ON files BEGIN DELETE FROM record_owed WHERE record IN (SELECT item FROM (SELECT record AS item FROM tracks WHERE id = NEW.track));
         INSERT INTO record_owed (record) SELECT DISTINCT item FROM (SELECT record AS item FROM tracks WHERE id = NEW.track) WHERE item IS NOT NULL; END;
CREATE TRIGGER owed_files_delete AFTER DELETE ON files BEGIN DELETE FROM record_owed WHERE record IN (SELECT item FROM (SELECT record AS item FROM tracks WHERE id = OLD.track));
         INSERT INTO record_owed (record) SELECT DISTINCT item FROM (SELECT record AS item FROM tracks WHERE id = OLD.track) WHERE item IS NOT NULL; END;
CREATE TRIGGER owed_files_update AFTER UPDATE ON files WHEN OLD.folder IS NOT NEW.folder OR OLD.rel IS NOT NEW.rel OR OLD.track IS NOT NEW.track OR OLD.format IS NOT NEW.format OR OLD.bitrate IS NOT NEW.bitrate OR OLD.duration_ms IS NOT NEW.duration_ms OR OLD.gone_at IS NOT NEW.gone_at OR OLD.trashed IS NOT NEW.trashed OR OLD.size IS NOT NEW.size BEGIN DELETE FROM record_owed WHERE record IN (SELECT item FROM (SELECT record AS item FROM tracks WHERE id = OLD.track));
         INSERT INTO record_owed (record) SELECT DISTINCT item FROM (SELECT record AS item FROM tracks WHERE id = OLD.track) WHERE item IS NOT NULL; DELETE FROM record_owed WHERE record IN (SELECT item FROM (SELECT record AS item FROM tracks WHERE id = NEW.track));
         INSERT INTO record_owed (record) SELECT DISTINCT item FROM (SELECT record AS item FROM tracks WHERE id = NEW.track) WHERE item IS NOT NULL; END;
CREATE TRIGGER owed_tags_insert AFTER INSERT ON tags BEGIN DELETE FROM record_owed WHERE record IN (SELECT item FROM (SELECT t.record AS item FROM files f JOIN tracks t ON t.id = f.track WHERE f.folder = NEW.folder AND f.rel = NEW.rel));
         INSERT INTO record_owed (record) SELECT DISTINCT item FROM (SELECT t.record AS item FROM files f JOIN tracks t ON t.id = f.track WHERE f.folder = NEW.folder AND f.rel = NEW.rel) WHERE item IS NOT NULL; END;
CREATE TRIGGER owed_tags_delete AFTER DELETE ON tags BEGIN DELETE FROM record_owed WHERE record IN (SELECT item FROM (SELECT t.record AS item FROM files f JOIN tracks t ON t.id = f.track WHERE f.folder = OLD.folder AND f.rel = OLD.rel));
         INSERT INTO record_owed (record) SELECT DISTINCT item FROM (SELECT t.record AS item FROM files f JOIN tracks t ON t.id = f.track WHERE f.folder = OLD.folder AND f.rel = OLD.rel) WHERE item IS NOT NULL; END;
CREATE TRIGGER owed_tags_update AFTER UPDATE ON tags WHEN OLD.name IS NOT NEW.name OR OLD.value IS NOT NEW.value BEGIN DELETE FROM record_owed WHERE record IN (SELECT item FROM (SELECT t.record AS item FROM files f JOIN tracks t ON t.id = f.track WHERE f.folder = NEW.folder AND f.rel = NEW.rel));
         INSERT INTO record_owed (record) SELECT DISTINCT item FROM (SELECT t.record AS item FROM files f JOIN tracks t ON t.id = f.track WHERE f.folder = NEW.folder AND f.rel = NEW.rel) WHERE item IS NOT NULL; END;
CREATE TRIGGER owed_references_insert AFTER INSERT ON "references" BEGIN DELETE FROM record_owed WHERE record IN (SELECT item FROM (SELECT CAST(substr(NEW.subject, 4) AS INTEGER) AS item WHERE NEW.subject GLOB 'al-[0-9]*' AND NOT substr(NEW.subject, 4) GLOB '*[^0-9]*'));
         INSERT INTO record_owed (record) SELECT DISTINCT item FROM (SELECT CAST(substr(NEW.subject, 4) AS INTEGER) AS item WHERE NEW.subject GLOB 'al-[0-9]*' AND NOT substr(NEW.subject, 4) GLOB '*[^0-9]*') WHERE item IS NOT NULL; DELETE FROM record_owed WHERE record IN (SELECT item FROM (SELECT record AS item FROM credits WHERE source = NEW.source AND person = NEW.value AND NEW.kind = 'artist' AND NEW.subject GLOB 'ar-[0-9]*'));
         INSERT INTO record_owed (record) SELECT DISTINCT item FROM (SELECT record AS item FROM credits WHERE source = NEW.source AND person = NEW.value AND NEW.kind = 'artist' AND NEW.subject GLOB 'ar-[0-9]*') WHERE item IS NOT NULL; END;
CREATE TRIGGER owed_references_delete AFTER DELETE ON "references" BEGIN DELETE FROM record_owed WHERE record IN (SELECT item FROM (SELECT CAST(substr(OLD.subject, 4) AS INTEGER) AS item WHERE OLD.subject GLOB 'al-[0-9]*' AND NOT substr(OLD.subject, 4) GLOB '*[^0-9]*'));
         INSERT INTO record_owed (record) SELECT DISTINCT item FROM (SELECT CAST(substr(OLD.subject, 4) AS INTEGER) AS item WHERE OLD.subject GLOB 'al-[0-9]*' AND NOT substr(OLD.subject, 4) GLOB '*[^0-9]*') WHERE item IS NOT NULL; DELETE FROM record_owed WHERE record IN (SELECT item FROM (SELECT record AS item FROM credits WHERE source = OLD.source AND person = OLD.value AND OLD.kind = 'artist' AND OLD.subject GLOB 'ar-[0-9]*'));
         INSERT INTO record_owed (record) SELECT DISTINCT item FROM (SELECT record AS item FROM credits WHERE source = OLD.source AND person = OLD.value AND OLD.kind = 'artist' AND OLD.subject GLOB 'ar-[0-9]*') WHERE item IS NOT NULL; END;
CREATE TRIGGER owed_references_update AFTER UPDATE ON "references" WHEN OLD.subject IS NOT NEW.subject OR OLD.value IS NOT NEW.value OR OLD.how IS NOT NEW.how OR OLD.confirmed IS NOT NEW.confirmed BEGIN DELETE FROM record_owed WHERE record IN (SELECT item FROM (SELECT CAST(substr(OLD.subject, 4) AS INTEGER) AS item WHERE OLD.subject GLOB 'al-[0-9]*' AND NOT substr(OLD.subject, 4) GLOB '*[^0-9]*'));
         INSERT INTO record_owed (record) SELECT DISTINCT item FROM (SELECT CAST(substr(OLD.subject, 4) AS INTEGER) AS item WHERE OLD.subject GLOB 'al-[0-9]*' AND NOT substr(OLD.subject, 4) GLOB '*[^0-9]*') WHERE item IS NOT NULL; DELETE FROM record_owed WHERE record IN (SELECT item FROM (SELECT CAST(substr(NEW.subject, 4) AS INTEGER) AS item WHERE NEW.subject GLOB 'al-[0-9]*' AND NOT substr(NEW.subject, 4) GLOB '*[^0-9]*'));
         INSERT INTO record_owed (record) SELECT DISTINCT item FROM (SELECT CAST(substr(NEW.subject, 4) AS INTEGER) AS item WHERE NEW.subject GLOB 'al-[0-9]*' AND NOT substr(NEW.subject, 4) GLOB '*[^0-9]*') WHERE item IS NOT NULL; DELETE FROM record_owed WHERE record IN (SELECT item FROM (SELECT record AS item FROM credits WHERE source = OLD.source AND person = OLD.value AND OLD.kind = 'artist' AND OLD.subject GLOB 'ar-[0-9]*'));
         INSERT INTO record_owed (record) SELECT DISTINCT item FROM (SELECT record AS item FROM credits WHERE source = OLD.source AND person = OLD.value AND OLD.kind = 'artist' AND OLD.subject GLOB 'ar-[0-9]*') WHERE item IS NOT NULL; DELETE FROM record_owed WHERE record IN (SELECT item FROM (SELECT record AS item FROM credits WHERE source = NEW.source AND person = NEW.value AND NEW.kind = 'artist' AND NEW.subject GLOB 'ar-[0-9]*'));
         INSERT INTO record_owed (record) SELECT DISTINCT item FROM (SELECT record AS item FROM credits WHERE source = NEW.source AND person = NEW.value AND NEW.kind = 'artist' AND NEW.subject GLOB 'ar-[0-9]*') WHERE item IS NOT NULL; END;
CREATE TRIGGER owed_reference_tracks_insert AFTER INSERT ON reference_tracks BEGIN DELETE FROM record_owed WHERE record IN (SELECT item FROM (SELECT NEW.record AS item));
         INSERT INTO record_owed (record) SELECT DISTINCT item FROM (SELECT NEW.record AS item) WHERE item IS NOT NULL; END;
CREATE TRIGGER owed_reference_tracks_delete AFTER DELETE ON reference_tracks BEGIN DELETE FROM record_owed WHERE record IN (SELECT item FROM (SELECT OLD.record AS item));
         INSERT INTO record_owed (record) SELECT DISTINCT item FROM (SELECT OLD.record AS item) WHERE item IS NOT NULL; END;
CREATE TRIGGER owed_reference_tracks_update AFTER UPDATE ON reference_tracks WHEN OLD.source IS NOT NEW.source OR OLD.kind IS NOT NEW.kind OR OLD.value IS NOT NEW.value OR OLD.tracks IS NOT NEW.tracks OR OLD.record IS NOT NEW.record BEGIN DELETE FROM record_owed WHERE record IN (SELECT item FROM (SELECT OLD.record AS item UNION SELECT NEW.record));
         INSERT INTO record_owed (record) SELECT DISTINCT item FROM (SELECT OLD.record AS item UNION SELECT NEW.record) WHERE item IS NOT NULL; END;
CREATE TRIGGER owed_record_artists_insert AFTER INSERT ON record_artists BEGIN DELETE FROM record_owed WHERE record IN (SELECT item FROM (SELECT NEW.record AS item));
         INSERT INTO record_owed (record) SELECT DISTINCT item FROM (SELECT NEW.record AS item) WHERE item IS NOT NULL; END;
CREATE TRIGGER owed_record_artists_delete AFTER DELETE ON record_artists BEGIN DELETE FROM record_owed WHERE record IN (SELECT item FROM (SELECT OLD.record AS item));
         INSERT INTO record_owed (record) SELECT DISTINCT item FROM (SELECT OLD.record AS item) WHERE item IS NOT NULL; END;
CREATE TRIGGER owed_record_artists_update AFTER UPDATE ON record_artists WHEN OLD.artist IS NOT NEW.artist OR OLD.position IS NOT NEW.position OR OLD.how IS NOT NEW.how OR OLD.phrase IS NOT NEW.phrase OR OLD.record IS NOT NEW.record BEGIN DELETE FROM record_owed WHERE record IN (SELECT item FROM (SELECT OLD.record AS item UNION SELECT NEW.record));
         INSERT INTO record_owed (record) SELECT DISTINCT item FROM (SELECT OLD.record AS item UNION SELECT NEW.record) WHERE item IS NOT NULL; END;
CREATE TRIGGER owed_record_credit_extra_insert AFTER INSERT ON record_credit_extra BEGIN DELETE FROM record_owed WHERE record IN (SELECT item FROM (SELECT NEW.record AS item));
         INSERT INTO record_owed (record) SELECT DISTINCT item FROM (SELECT NEW.record AS item) WHERE item IS NOT NULL; END;
CREATE TRIGGER owed_record_credit_extra_delete AFTER DELETE ON record_credit_extra BEGIN DELETE FROM record_owed WHERE record IN (SELECT item FROM (SELECT OLD.record AS item));
         INSERT INTO record_owed (record) SELECT DISTINCT item FROM (SELECT OLD.record AS item) WHERE item IS NOT NULL; END;
CREATE TRIGGER owed_record_credit_extra_update AFTER UPDATE ON record_credit_extra WHEN OLD.n IS NOT NEW.n OR OLD.after IS NOT NEW.after OR OLD.role IS NOT NEW.role OR OLD.artist IS NOT NEW.artist OR OLD.name IS NOT NEW.name OR OLD.ref IS NOT NEW.ref OR OLD.phrase IS NOT NEW.phrase OR OLD.record IS NOT NEW.record BEGIN DELETE FROM record_owed WHERE record IN (SELECT item FROM (SELECT OLD.record AS item UNION SELECT NEW.record));
         INSERT INTO record_owed (record) SELECT DISTINCT item FROM (SELECT OLD.record AS item UNION SELECT NEW.record) WHERE item IS NOT NULL; END;
CREATE TRIGGER owed_record_labels_insert AFTER INSERT ON record_labels BEGIN DELETE FROM record_owed WHERE record IN (SELECT item FROM (SELECT NEW.record AS item));
         INSERT INTO record_owed (record) SELECT DISTINCT item FROM (SELECT NEW.record AS item) WHERE item IS NOT NULL; END;
CREATE TRIGGER owed_record_labels_delete AFTER DELETE ON record_labels BEGIN DELETE FROM record_owed WHERE record IN (SELECT item FROM (SELECT OLD.record AS item));
         INSERT INTO record_owed (record) SELECT DISTINCT item FROM (SELECT OLD.record AS item) WHERE item IS NOT NULL; END;
CREATE TRIGGER owed_record_labels_update AFTER UPDATE ON record_labels WHEN OLD.label IS NOT NEW.label OR OLD.catno IS NOT NEW.catno OR OLD.how IS NOT NEW.how OR OLD.record IS NOT NEW.record BEGIN DELETE FROM record_owed WHERE record IN (SELECT item FROM (SELECT OLD.record AS item UNION SELECT NEW.record));
         INSERT INTO record_owed (record) SELECT DISTINCT item FROM (SELECT OLD.record AS item UNION SELECT NEW.record) WHERE item IS NOT NULL; END;
CREATE TRIGGER owed_facts_insert AFTER INSERT ON facts BEGIN DELETE FROM record_owed WHERE record IN (SELECT item FROM (SELECT NEW.record AS item));
         INSERT INTO record_owed (record) SELECT DISTINCT item FROM (SELECT NEW.record AS item) WHERE item IS NOT NULL; END;
CREATE TRIGGER owed_facts_delete AFTER DELETE ON facts BEGIN DELETE FROM record_owed WHERE record IN (SELECT item FROM (SELECT OLD.record AS item));
         INSERT INTO record_owed (record) SELECT DISTINCT item FROM (SELECT OLD.record AS item) WHERE item IS NOT NULL; END;
CREATE TRIGGER owed_facts_update AFTER UPDATE ON facts WHEN OLD.fact IS NOT NEW.fact OR OLD.source IS NOT NEW.source OR OLD.ref IS NOT NEW.ref OR OLD.value IS NOT NEW.value OR OLD.record IS NOT NEW.record BEGIN DELETE FROM record_owed WHERE record IN (SELECT item FROM (SELECT OLD.record AS item UNION SELECT NEW.record));
         INSERT INTO record_owed (record) SELECT DISTINCT item FROM (SELECT OLD.record AS item UNION SELECT NEW.record) WHERE item IS NOT NULL; END;
CREATE TRIGGER owed_credits_insert AFTER INSERT ON credits BEGIN DELETE FROM record_owed WHERE record IN (SELECT item FROM (SELECT NEW.record AS item));
         INSERT INTO record_owed (record) SELECT DISTINCT item FROM (SELECT NEW.record AS item) WHERE item IS NOT NULL; END;
CREATE TRIGGER owed_credits_delete AFTER DELETE ON credits BEGIN DELETE FROM record_owed WHERE record IN (SELECT item FROM (SELECT OLD.record AS item));
         INSERT INTO record_owed (record) SELECT DISTINCT item FROM (SELECT OLD.record AS item) WHERE item IS NOT NULL; END;
CREATE TRIGGER owed_credits_update AFTER UPDATE ON credits WHEN OLD.source IS NOT NEW.source OR OLD.ref IS NOT NEW.ref OR OLD.n IS NOT NEW.n OR OLD.track IS NOT NEW.track OR OLD.tracks_said IS NOT NEW.tracks_said OR OLD.person IS NOT NEW.person OR OLD.name IS NOT NEW.name OR OLD.credited_as IS NOT NEW.credited_as OR OLD.word IS NOT NEW.word OR OLD.attributes IS NOT NEW.attributes OR OLD.phrase IS NOT NEW.phrase OR OLD.guess IS NOT NEW.guess OR OLD.record IS NOT NEW.record BEGIN DELETE FROM record_owed WHERE record IN (SELECT item FROM (SELECT OLD.record AS item UNION SELECT NEW.record));
         INSERT INTO record_owed (record) SELECT DISTINCT item FROM (SELECT OLD.record AS item UNION SELECT NEW.record) WHERE item IS NOT NULL; END;
CREATE UNIQUE INDEX changed_files_one ON changed_files (folder, rel);
CREATE TRIGGER changed_files_insert AFTER INSERT ON files BEGIN DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT NEW.folder AS folder, NEW.rel AS rel));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT NEW.folder AS folder, NEW.rel AS rel) WHERE rel IS NOT NULL; DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT folder, rel FROM files WHERE track = NEW.track));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT folder, rel FROM files WHERE track = NEW.track) WHERE rel IS NOT NULL; END;
CREATE TRIGGER changed_files_delete AFTER DELETE ON files BEGIN DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT OLD.folder AS folder, OLD.rel AS rel));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT OLD.folder AS folder, OLD.rel AS rel) WHERE rel IS NOT NULL; DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT folder, rel FROM files WHERE track = OLD.track));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT folder, rel FROM files WHERE track = OLD.track) WHERE rel IS NOT NULL; END;
CREATE TRIGGER changed_files_update AFTER UPDATE ON files WHEN OLD.folder IS NOT NEW.folder OR OLD.rel IS NOT NEW.rel OR OLD.track IS NOT NEW.track OR OLD.state IS NOT NEW.state OR OLD.format IS NOT NEW.format OR OLD.bitrate IS NOT NEW.bitrate OR OLD.duration_ms IS NOT NEW.duration_ms OR OLD.gone_at IS NOT NEW.gone_at OR OLD.trashed IS NOT NEW.trashed OR OLD.bits IS NOT NEW.bits OR OLD.rate IS NOT NEW.rate OR OLD.came IS NOT NEW.came OR OLD.size IS NOT NEW.size OR OLD.mtime IS NOT NEW.mtime BEGIN DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT OLD.folder AS folder, OLD.rel AS rel));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT OLD.folder AS folder, OLD.rel AS rel) WHERE rel IS NOT NULL; DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT NEW.folder AS folder, NEW.rel AS rel));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT NEW.folder AS folder, NEW.rel AS rel) WHERE rel IS NOT NULL; DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT folder, rel FROM files WHERE track = OLD.track));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT folder, rel FROM files WHERE track = OLD.track) WHERE rel IS NOT NULL; DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT folder, rel FROM files WHERE track = NEW.track));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT folder, rel FROM files WHERE track = NEW.track) WHERE rel IS NOT NULL; END;
CREATE TRIGGER changed_tags_insert AFTER INSERT ON tags BEGIN DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT NEW.folder AS folder, NEW.rel AS rel));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT NEW.folder AS folder, NEW.rel AS rel) WHERE rel IS NOT NULL; END;
CREATE TRIGGER changed_tags_delete AFTER DELETE ON tags BEGIN DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT OLD.folder AS folder, OLD.rel AS rel));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT OLD.folder AS folder, OLD.rel AS rel) WHERE rel IS NOT NULL; END;
CREATE TRIGGER changed_tags_update AFTER UPDATE ON tags WHEN OLD.name IS NOT NEW.name OR OLD.value IS NOT NEW.value BEGIN DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT NEW.folder AS folder, NEW.rel AS rel));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT NEW.folder AS folder, NEW.rel AS rel) WHERE rel IS NOT NULL; END;
CREATE TRIGGER changed_tracks_update AFTER UPDATE ON tracks WHEN OLD.born IS NOT NEW.born OR OLD.record IS NOT NEW.record OR OLD.disc IS NOT NEW.disc OR OLD.number IS NOT NEW.number OR OLD.retired_at IS NOT NEW.retired_at BEGIN DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT folder, rel FROM files WHERE track = NEW.id));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT folder, rel FROM files WHERE track = NEW.id) WHERE rel IS NOT NULL; END;
CREATE TRIGGER changed_tracks_delete AFTER DELETE ON tracks BEGIN DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT folder, rel FROM files WHERE track = OLD.id));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT folder, rel FROM files WHERE track = OLD.id) WHERE rel IS NOT NULL; END;
CREATE TRIGGER changed_analysis_insert AFTER INSERT ON analysis BEGIN DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT NEW.folder AS folder, NEW.rel AS rel));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT NEW.folder AS folder, NEW.rel AS rel) WHERE rel IS NOT NULL; END;
CREATE TRIGGER changed_analysis_delete AFTER DELETE ON analysis BEGIN DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT OLD.folder AS folder, OLD.rel AS rel));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT OLD.folder AS folder, OLD.rel AS rel) WHERE rel IS NOT NULL; END;
CREATE TRIGGER changed_analysis_update AFTER UPDATE ON analysis WHEN OLD.track_gain_db IS NOT NEW.track_gain_db OR OLD.track_peak IS NOT NEW.track_peak OR OLD.bpm IS NOT NEW.bpm OR OLD.duration_secs IS NOT NEW.duration_secs OR OLD.complete IS NOT NEW.complete OR OLD.size IS NOT NEW.size OR OLD.mtime IS NOT NEW.mtime BEGIN DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT NEW.folder AS folder, NEW.rel AS rel));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT NEW.folder AS folder, NEW.rel AS rel) WHERE rel IS NOT NULL; END;
CREATE TRIGGER changed_shape_insert AFTER INSERT ON analysis_shape BEGIN DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT NEW.folder AS folder, NEW.rel AS rel));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT NEW.folder AS folder, NEW.rel AS rel) WHERE rel IS NOT NULL; END;
CREATE TRIGGER changed_shape_delete AFTER DELETE ON analysis_shape BEGIN DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT OLD.folder AS folder, OLD.rel AS rel));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT OLD.folder AS folder, OLD.rel AS rel) WHERE rel IS NOT NULL; END;
CREATE TRIGGER changed_shape_update AFTER UPDATE ON analysis_shape WHEN OLD.blocks IS NOT NEW.blocks BEGIN DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT NEW.folder AS folder, NEW.rel AS rel));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT NEW.folder AS folder, NEW.rel AS rel) WHERE rel IS NOT NULL; END;
CREATE TRIGGER changed_placements_insert AFTER INSERT ON placements BEGIN DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT folder, rel FROM files WHERE folder = NEW.folder AND (rel = NEW.path OR substr(rel, 1, length(NEW.path) + 1) = NEW.path || '/')));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT folder, rel FROM files WHERE folder = NEW.folder AND (rel = NEW.path OR substr(rel, 1, length(NEW.path) + 1) = NEW.path || '/')) WHERE rel IS NOT NULL; END;
CREATE TRIGGER changed_placements_delete AFTER DELETE ON placements BEGIN DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT folder, rel FROM files WHERE folder = OLD.folder AND (rel = OLD.path OR substr(rel, 1, length(OLD.path) + 1) = OLD.path || '/')));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT folder, rel FROM files WHERE folder = OLD.folder AND (rel = OLD.path OR substr(rel, 1, length(OLD.path) + 1) = OLD.path || '/')) WHERE rel IS NOT NULL; END;
CREATE TRIGGER changed_placements_update AFTER UPDATE ON placements WHEN OLD.folder IS NOT NEW.folder OR OLD.path IS NOT NEW.path OR OLD.track IS NOT NEW.track OR OLD.disc IS NOT NEW.disc OR OLD.number IS NOT NEW.number OR OLD.size IS NOT NEW.size OR OLD.mtime IS NOT NEW.mtime BEGIN DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT folder, rel FROM files WHERE folder = OLD.folder AND (rel = OLD.path OR substr(rel, 1, length(OLD.path) + 1) = OLD.path || '/')));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT folder, rel FROM files WHERE folder = OLD.folder AND (rel = OLD.path OR substr(rel, 1, length(OLD.path) + 1) = OLD.path || '/')) WHERE rel IS NOT NULL; DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT folder, rel FROM files WHERE folder = NEW.folder AND (rel = NEW.path OR substr(rel, 1, length(NEW.path) + 1) = NEW.path || '/')));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT folder, rel FROM files WHERE folder = NEW.folder AND (rel = NEW.path OR substr(rel, 1, length(NEW.path) + 1) = NEW.path || '/')) WHERE rel IS NOT NULL; END;
CREATE TRIGGER changed_credits_insert AFTER INSERT ON credits WHEN 1 BEGIN DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = NEW.record)));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = NEW.record)) WHERE rel IS NOT NULL; END;
CREATE TRIGGER changed_credits_delete AFTER DELETE ON credits WHEN 1 BEGIN DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = OLD.record)));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = OLD.record)) WHERE rel IS NOT NULL; END;
CREATE TRIGGER changed_credits_update AFTER UPDATE ON credits WHEN (1) OR (1) BEGIN DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = OLD.record)));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = OLD.record)) WHERE rel IS NOT NULL; DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = NEW.record)));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = NEW.record)) WHERE rel IS NOT NULL; END;
CREATE TRIGGER changed_facts_insert AFTER INSERT ON facts WHEN 1 BEGIN DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = NEW.record)));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = NEW.record)) WHERE rel IS NOT NULL; END;
CREATE TRIGGER changed_facts_delete AFTER DELETE ON facts WHEN 1 BEGIN DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = OLD.record)));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = OLD.record)) WHERE rel IS NOT NULL; END;
CREATE TRIGGER changed_facts_update AFTER UPDATE ON facts WHEN (1) OR (1) BEGIN DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = OLD.record)));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = OLD.record)) WHERE rel IS NOT NULL; DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = NEW.record)));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = NEW.record)) WHERE rel IS NOT NULL; END;
CREATE TRIGGER changed_credit_hand_insert AFTER INSERT ON record_credit_hand WHEN 1 BEGIN DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = NEW.record)));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = NEW.record)) WHERE rel IS NOT NULL; END;
CREATE TRIGGER changed_credit_hand_delete AFTER DELETE ON record_credit_hand WHEN 1 BEGIN DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = OLD.record)));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = OLD.record)) WHERE rel IS NOT NULL; END;
CREATE TRIGGER changed_credit_hand_update AFTER UPDATE ON record_credit_hand WHEN (1) OR (1) BEGIN DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = OLD.record)));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = OLD.record)) WHERE rel IS NOT NULL; DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = NEW.record)));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = NEW.record)) WHERE rel IS NOT NULL; END;
CREATE TRIGGER changed_credit_extra_insert AFTER INSERT ON record_credit_extra WHEN 1 BEGIN DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = NEW.record)));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = NEW.record)) WHERE rel IS NOT NULL; END;
CREATE TRIGGER changed_credit_extra_delete AFTER DELETE ON record_credit_extra WHEN 1 BEGIN DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = OLD.record)));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = OLD.record)) WHERE rel IS NOT NULL; END;
CREATE TRIGGER changed_credit_extra_update AFTER UPDATE ON record_credit_extra WHEN (1) OR (1) BEGIN DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = OLD.record)));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = OLD.record)) WHERE rel IS NOT NULL; DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = NEW.record)));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = NEW.record)) WHERE rel IS NOT NULL; END;
CREATE TRIGGER changed_reference_tracks_insert AFTER INSERT ON reference_tracks WHEN 1 BEGIN DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = NEW.record)));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = NEW.record)) WHERE rel IS NOT NULL; END;
CREATE TRIGGER changed_reference_tracks_delete AFTER DELETE ON reference_tracks WHEN 1 BEGIN DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = OLD.record)));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = OLD.record)) WHERE rel IS NOT NULL; END;
CREATE TRIGGER changed_reference_tracks_update AFTER UPDATE ON reference_tracks WHEN (1) OR (1) BEGIN DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = OLD.record)));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = OLD.record)) WHERE rel IS NOT NULL; DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = NEW.record)));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = NEW.record)) WHERE rel IS NOT NULL; END;
CREATE TRIGGER changed_record_artists_insert AFTER INSERT ON record_artists WHEN NEW.how IS NOT 'files' BEGIN DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = NEW.record)));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = NEW.record)) WHERE rel IS NOT NULL; END;
CREATE TRIGGER changed_record_artists_delete AFTER DELETE ON record_artists WHEN OLD.how IS NOT 'files' BEGIN DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = OLD.record)));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = OLD.record)) WHERE rel IS NOT NULL; END;
CREATE TRIGGER changed_record_artists_update AFTER UPDATE ON record_artists WHEN (OLD.how IS NOT 'files') OR (NEW.how IS NOT 'files') BEGIN DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = OLD.record)));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = OLD.record)) WHERE rel IS NOT NULL; DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = NEW.record)));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = NEW.record)) WHERE rel IS NOT NULL; END;
CREATE TRIGGER changed_record_labels_insert AFTER INSERT ON record_labels WHEN NEW.how IS NOT 'files' BEGIN DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = NEW.record)));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = NEW.record)) WHERE rel IS NOT NULL; END;
CREATE TRIGGER changed_record_labels_delete AFTER DELETE ON record_labels WHEN OLD.how IS NOT 'files' BEGIN DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = OLD.record)));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = OLD.record)) WHERE rel IS NOT NULL; END;
CREATE TRIGGER changed_record_labels_update AFTER UPDATE ON record_labels WHEN (OLD.how IS NOT 'files') OR (NEW.how IS NOT 'files') BEGIN DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = OLD.record)));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = OLD.record)) WHERE rel IS NOT NULL; DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = NEW.record)));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = NEW.record)) WHERE rel IS NOT NULL; END;
CREATE TRIGGER changed_references_insert AFTER INSERT ON "references" WHEN NEW.subject LIKE 'al-%' BEGIN DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = CAST(substr(NEW.subject, 4) AS INTEGER))));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = CAST(substr(NEW.subject, 4) AS INTEGER))) WHERE rel IS NOT NULL; END;
CREATE TRIGGER changed_references_delete AFTER DELETE ON "references" WHEN OLD.subject LIKE 'al-%' BEGIN DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = CAST(substr(OLD.subject, 4) AS INTEGER))));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = CAST(substr(OLD.subject, 4) AS INTEGER))) WHERE rel IS NOT NULL; END;
CREATE TRIGGER changed_references_update AFTER UPDATE ON "references" WHEN OLD.subject LIKE 'al-%' OR NEW.subject LIKE 'al-%' BEGIN DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = CAST(substr(OLD.subject, 4) AS INTEGER))));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = CAST(substr(OLD.subject, 4) AS INTEGER))) WHERE rel IS NOT NULL; DELETE FROM changed_files WHERE (folder, rel) IN (SELECT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = CAST(substr(NEW.subject, 4) AS INTEGER))));
         INSERT INTO changed_files (folder, rel) SELECT DISTINCT folder, rel FROM (SELECT folder, rel FROM files WHERE track IN (SELECT id FROM tracks WHERE record = CAST(substr(NEW.subject, 4) AS INTEGER))) WHERE rel IS NOT NULL; END;
DELETE FROM "sqlite_sequence";
INSERT INTO "sqlite_sequence" VALUES('records',22);
INSERT INTO "sqlite_sequence" VALUES('tracks',44);
INSERT INTO "sqlite_sequence" VALUES('index_log',25);
INSERT INTO "sqlite_sequence" VALUES('record_owed',147);
INSERT INTO "sqlite_sequence" VALUES('changed_files',249);
INSERT INTO "sqlite_sequence" VALUES('artist_owed',24);
INSERT INTO "sqlite_sequence" VALUES('label_owed',3);
INSERT INTO "sqlite_sequence" VALUES('artists',5);
INSERT INTO "sqlite_sequence" VALUES('labels',1);
