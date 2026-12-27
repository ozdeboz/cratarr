//! The conversion queue (decision 0013): an album with hi-res files waits here while they are converted to its target's
//! quality limit (decision 0096's amendment), one album and one file at a time (the NAS stays free for the media
//! server), then Keep or Replace runs on it.
//!
//! Each file is converted into `<Incoming folder>/.cratarr-convert/<album>/…`. When all are done, one plan of moves
//! puts the originals in the trash and the converted files in their place; then the action runs, its event carrying
//! what was converted, so Undo puts the originals back. A failure puts them back at once.
//!
//! Safe to interrupt: the jobs are kept in the data folder; a restart finishes each where it was (a converted file is
//! not converted again, the swap repeats safely, an intended action is finished or forgotten by the journal).

#[cfg(test)]
pub use cratarr_base::app::incoming_base::{Action, State};

#[cfg(test)]
mod tests {
    use super::*;
    use cratarr_incoming::app::incoming::testing::folder;
    use cratarr_incoming::app::incoming::queue::Job;
    use cratarr_incoming::app::incoming::queue::Outcome;
    use cratarr_incoming::app::incoming::queue::staged;

    /// 0092's one lock, taken by every writer of library files (the audit of 2026-12-10): a conversion's swap takes the one turn
    /// over the libraries' files and keeps it through its Keep, so nothing writes between the two; the conversion itself goes on
    /// outside it. While a run holds the turn, an album converted already waits with its originals in place; once the run lets
    /// go, the swap and its Keep go on. Red first: the swap took no turn, and moved the originals into the trash beside the run.
    #[tokio::test]
    #[allow(clippy::await_holding_invalid_type, reason = "the tests of a turn: one at a time by design")]
    async fn a_conversions_swap_never_writes_beside_a_file_run() {
        use super::super::adding_tests::{located, low_tide_waiting, LOW_TIDE};
        let (music, inc) = (folder("lock-swap-music"), folder("lock-swap-inc"));
        let (svc, r) = low_tide_waiting(&music, &inc).await;
        let svc = std::sync::Arc::new(svc);
        let at = located(r, "Low Tide", LOW_TIDE, &inc);
        // Converted already: each file staged as its own copy, the swap next.
        let files: Vec<String> = ["a", "b", "c", "d", "e"].iter().map(|n| format!("{n}.flac")).collect();
        for rel in &files {
            let to = inc.join(staged(LOW_TIDE, rel));
            std::fs::create_dir_all(to.parent().unwrap()).unwrap();
            std::fs::copy(inc.join(LOW_TIDE).join(rel), &to).unwrap();
        }
        let job = Job {
            id: 1,
            source: at.source.clone(),
            album: at.album.clone(),
            folder: at.dir.folder,
            dir: at.dir.dir.clone(),
            release_group: None,
            action: Action::Keep,
            year: None,
            files: files.clone(),
            limit: cratarr_domain::convert::CD,
            done: files.len(),
            part: 0.0,
            state: State::Converting,
            to: String::new(),
            target: 0,
            swap: Some(100),
            event: None,
            undo: None,
            why: None,
            finished: None,
            by: None,
            library: None,
            learning: false,
            mending: None,
        };
        let run = svc.turn().await;
        let s = svc.clone();
        let converting = tokio::spawn(async move { s.run_job(job, &cratarr_domain::serve::who::Acting::Cratarr).await });
        tokio::time::sleep(std::time::Duration::from_millis(400)).await;
        assert!(!inc.join(cratarr_catalogue::catalogue_ext::folders::TRASH_DIR).join("100").exists(), "the originals stay in place while a run writes");
        assert!(!converting.is_finished(), "the swap waits");
        drop(run);
        let outcome = tokio::time::timeout(std::time::Duration::from_secs(30), converting).await.expect("it goes on once the run lets go").unwrap();
        let said = match &outcome {
            Outcome::Done(undo) => format!("done, its Undo {undo:?}"),
            Outcome::Failed(why) => format!("failed: {why}"),
            Outcome::Cancelled => "cancelled".into(),
            Outcome::Mending(track) => format!("mending: {track}"),
        };
        assert!(matches!(outcome, Outcome::Done(Some(_))), "{said}");
        assert!(music.join("Glass Harbour/Low Tide (2016)").is_dir(), "kept");
        for d in [music, inc] {
            std::fs::remove_dir_all(d).ok();
        }
    }
}
