//! SCENARIOS-ST1.3: health and the light routes never wait on a store lock. Health's handler, read as source, and what it calls on
//! its way (the room's kept state): they name no store and build no view. What health reads was read at the start (the instance id)
//! or kept in memory by the last read of the disks (whether the server is short of space).

/// What a store read on health's path would name.
const NOT_ON_HEALTHS_PATH: [&str; 12] =
    ["playlists", "catalogue", ".library", ".db(", "journal", "sync_state", "reader(", ".read(", ".write(", "meta(", "spawn_blocking", "Floor {"];

/// The source of the one function `head` opens, wherever its file stands (`code::functions`: a move changes its file, never
/// it), its comments left out.
fn body(head: &str) -> String {
    let found = cratarr_test_utils::code::functions(concat!(env!("CARGO_MANIFEST_DIR"), "/.."), head).unwrap();
    assert_eq!(found.len(), 1, "{head}: {:?}", found.iter().map(|(f, _)| f).collect::<Vec<_>>());
    found[0].1.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n")
}

fn reads_no_store(what: &str, code: &str) {
    for word in NOT_ON_HEALTHS_PATH {
        assert!(!code.contains(word), "{what} names `{word}`:\n{code}");
    }
}

#[test]
fn health_reads_no_store() {
    let health = body("fn health(ctx: Ctx)");
    // Of the catalogue, whether the facts are built, which it keeps in memory.
    let facts = "s.catalogue().facts_ready()";
    assert!(health.contains(facts), "{health}");
    let health = health.replace(facts, "");
    reads_no_store("health", &health);
    let ready = body("fn facts_ready(&self) -> bool");
    reads_no_store("Catalogue::facts_ready", &ready);
    assert_eq!(health.matches("userdata").count(), 1, "of the store, what it keeps in memory alone (`the_rooms_path_reads_no_store`):\n{health}");
    assert!(health.contains("sessions.instance_id()"), "the instance id, read at the start:\n{health}");
    assert!(health.contains("s.userdata.short_kept()"), "whether it is short of space, as kept:\n{health}");
    assert!(!health.contains("\"playlists\""), "no count of playlists in its answer:\n{health}");
}

/// The room's path from health: what the user data keeps in memory.
#[test]
fn the_rooms_path_reads_no_store() {
    let kept = body("fn short_kept(&self) -> bool");
    reads_no_store("UserData::short_kept", &kept);
    assert!(kept.contains(".load("), "a load of what was kept:\n{kept}");
    let id = body("fn instance_id(&self)");
    reads_no_store("Sessions::instance_id", &id);
}
