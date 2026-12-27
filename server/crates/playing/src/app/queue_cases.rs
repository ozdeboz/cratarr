//! Cratarr's own queue over the table every player is held to (shared/queue-commands.json, whose `about` says how it reads): what a
//! command asked for makes of it, and what the player is then told.
use serde_json::{Map, Value, json};

use super::queue::Queue;
use cratarr_base::app::playon_base::{Command, QueueTrack};

pub fn table() -> Value {
    serde_json::from_str(include_str!("../../../../../shared/queue-commands.json")).unwrap()
}

/// A command's name on the wire where it changes a queue; none where it does not. Every command is named here, so a new one does not
/// build until it is, and one on a queue fails until it has a case.
fn on_a_queue(c: &Command) -> Option<&'static str> {
    use Command::*;
    match c {
        Play { .. } => Some("play"),
        Add { .. } => Some("add"),
        Move { .. } => Some("move"),
        Upcoming { .. } => Some("upcoming"),
        Clear { .. } => Some("clear"),
        Remove { .. } => Some("remove"),
        Jump { .. } => Some("jump"),
        Stop { .. } => Some("stop"),
        // One by chance, one the undo of another: the rules' own vectors hold them (shuffle_order, restore_order).
        Shuffle { .. } | Restore { .. } => None,
        Repeat { .. } | Radio { .. } | Autoplay { .. } | SkipFavourites { .. } | Sleep { .. } | Pause | Resume | Toggle { .. } | Next | Previous => None,
        Wind { .. } | Direction { .. } | Level { .. } | Seek { .. } | Volume { .. } | Duck | Unduck | Announce { .. } | Notice { .. } => None,
        Handover { .. } | Queue { .. } | QueueRename { .. } | QueueDelete { .. } | Sample { .. } | Join { .. } | Leave | Group { .. } => None,
    }
}

/// `"a b"` as tracks, each of its letter: an entry with a mark is not known yet, so it is given none.
pub fn tracks(letters: &str) -> Vec<QueueTrack> {
    letters.split_whitespace().map(|l| QueueTrack { source: "cratarr".into(), id: l.into(), name: l.into(), entry: l.into(), ..QueueTrack::default() }).collect()
}

/// A queue as the table writes it: each track's entry, a new entry of a track as its letter and a mark.
pub fn letters(queue: &[QueueTrack]) -> String {
    queue.iter().map(|t| if t.entry == t.id { t.id.clone() } else { format!("{}'", t.id) }).collect::<Vec<_>>().join(" ")
}

/// A command as the table writes it, made one of the wire's.
pub fn command(written: &Value) -> Command {
    let mut m = written.clone();
    if let Some(l) = written.get("tracks").and_then(Value::as_str) {
        m["tracks"] = json!(tracks(l));
    }
    serde_json::from_value(m).unwrap()
}

/// What a player is told, as the table writes it: its tracks as letters, and only what it says of a queue.
fn written(told: &Command) -> Value {
    let on_wire = serde_json::to_value(told).unwrap();
    let mut out = Map::new();
    for key in ["command", "index", "from", "to", "at", "entry", "after", "now", "kept"] {
        if let Some(v) = on_wire.get(key).filter(|v| !v.is_null()) {
            out.insert(key.into(), v.clone());
        }
    }
    if let Some(t) = on_wire.get("tracks").filter(|t| !t.is_null()) {
        out.insert("tracks".into(), json!(letters(&serde_json::from_value::<Vec<QueueTrack>>(t.clone()).unwrap())));
    }
    Value::Object(out)
}

/// The command carried out as `PlayOn::command` does: a jump past the next moves first. What the player is told; none where refused.
fn asked_of(queue: &mut Queue, c: Command, current: Option<usize>) -> Option<Vec<Value>> {
    let mut told = Vec::new();
    let c = match c {
        Command::Jump { index, entry } => {
            let (moved, jump) = queue.jump_to(entry.as_deref(), index, current).ok()?;
            if let Some(m) = moved {
                told.push(written(&queue.edit_at(m, current).ok()?));
            }
            jump
        }
        other => other,
    };
    told.push(written(&queue.edit_at(c, current).ok()?));
    Some(told)
}

#[test]
fn cratarrs_queue_does_as_the_table_says() {
    for case in table()["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let Some(asked) = case.get("asked") else { continue };
        let mut queue = Queue { tracks: tracks(case["queue"].as_str().unwrap()), ..Queue::default() };
        let current = case["playing"].as_str().and_then(|e| queue.at(e));
        let told = asked_of(&mut queue, command(asked), current);
        assert_eq!(told.is_none(), case["refused"] == json!(true), "{name}: refused");
        if let Some(told) = told {
            assert_eq!(json!(told), case["told"], "{name}: what the player is told");
        }
        assert_eq!(json!(letters(&queue.tracks)), case["after"]["queue"], "{name}: Cratarr's queue");
    }
}

/// Every command on a queue has a case that Cratarr is asked, and every other is named as none of them.
#[test]
fn every_command_on_a_queue_has_a_case() {
    let table = table();
    let cases = table["cases"].as_array().unwrap();
    let mut held: Vec<&str> = Vec::new();
    for case in cases {
        for c in case.get("asked").into_iter().chain(case["told"].as_array().into_iter().flatten()) {
            held.push(on_a_queue(&command(c)).unwrap_or_else(|| panic!("no command on a queue: {c}")));
        }
    }
    for name in ["play", "add", "move", "upcoming", "clear", "remove", "jump", "stop"] {
        assert!(held.contains(&name), "{name} has no case");
    }
    let mut names: Vec<&str> = cases.iter().map(|c| c["name"].as_str().unwrap()).collect();
    names.sort_unstable();
    assert!(names.windows(2).all(|w| w[0] != w[1]), "each case its own name");
}
