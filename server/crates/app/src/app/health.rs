//! One health report (decision 0063): every domain's check says what it finds now, in one shape; the Health page
//! shows it all, Home's System status the most critical and the most recent. A check that fails is a finding itself, never a
//! missing report. When each finding was first found is kept while it stays, so "the most recent" means something.

#[cfg(test)]
mod tests {
            use cratarr_domain::app::health_findings::Finding;
            use cratarr_domain::issues::Level;
            use cratarr_requests::app::health_requests::soulseek_queue;
    use cratarr_health::app::health::testing::{data_folder, set_aside_in};

    /// P7.1, P7.3 (W7): a queue cut short is set aside at a start, a new empty one begun in its place, and Health's report says so:
    /// one warning of the requests by a key of its own, naming the file and its time, its detail saying the queue began empty and
    /// how to put the old one back. After a restart it is said still, as it reads the data folder; once the file is removed, no
    /// more. No queue, an empty one and 0.16's (copied aside) say nothing.
    #[test]
    fn a_queue_set_aside_is_on_health_until_it_is_dealt_with() {
        use cratarr_requests::app::{health_requests::check_requests, soulseek_list::load_for_tests};
        let d = data_folder("set-aside");
        let serve = cratarr_served::serve::Serve::open_on(Some(&d), &|_| None, std::sync::Arc::new(cratarr_store::catalogue::Catalogue::open(None).unwrap())).unwrap();
        let sk = cratarr_requests::app::soulseek::Soulseek::of(&crate::app::app_base::own_stores(&serve), &serve.outside, &serve.journal, &serve.data_dir, &crate::app::discography_db::testing::of(&serve), cratarr_requests::app::soulseek_list::SoulseekList::of(&serve.outside, &serve.data_dir));
        let said = || -> Vec<Finding> {
            check_requests(&sk, Some(&serve.as_ref().library), Some(&serve.as_ref().catalogue), Some(&serve.as_ref().userdata), Some(&serve.as_ref().data_dir)).unwrap().into_iter().filter(|f| ["requests:soulseek-set-aside", "requests:soulseek-frozen"].contains(&f.key.as_str())).collect()
        };
        let p = d.join("soulseek.json");
        let cut = br#"{"next": 3, "items": ["#;
        std::fs::write(&p, cut).unwrap();

        // The start.
        assert_eq!(load_for_tests(&p), (0, false), "a new empty queue, not frozen");
        let aside = set_aside_in(&d);
        assert_eq!(aside.len(), 1, "set aside");
        assert_eq!(std::fs::read(d.join(&aside[0])).unwrap(), cut, "whole");
        let at: i64 = aside[0].strip_prefix("soulseek.json.unreadable-").unwrap().parse().unwrap();
        // The new queue written in its place, as the start's first write leaves it.
        std::fs::write(&p, br#"{"next":0,"items":[],"dropped_records":[]}"#).unwrap();

        let found = said();
        assert_eq!(found.len(), 1, "{found:#?}");
        let f = &found[0];
        assert_eq!((f.domain, f.key.as_str(), f.level), ("requests", "requests:soulseek-set-aside", Level::Warning));
        assert_eq!(f.items.iter().map(|i| (i.title.as_str(), i.since)).collect::<Vec<_>>(), [(aside[0].as_str(), Some(at))], "the file and its time");
        let detail = f.detail.as_deref().unwrap_or_default();
        let rename = format!("rename {} in the data folder to soulseek.json", aside[0]);
        for words in ["began an empty queue", "stop Cratarr", rename.as_str(), "and start Cratarr"] {
            assert!(detail.contains(words), "{words:?} in {detail:?}");
        }

        // A restart: the queue begun in its place is read; the finding is said still, from the data folder.
        assert_eq!(load_for_tests(&p), (0, false));
        assert_eq!(set_aside_in(&d), aside, "nothing more set aside");
        assert_eq!(said(), found, "said after a restart while the file is there");

        // Dealt with: the file removed by hand.
        std::fs::remove_file(d.join(&aside[0])).unwrap();
        assert!(said().is_empty(), "gone with the file");
        drop(serve);
        std::fs::remove_dir_all(&d).ok();

        // P7.3: nothing to say.
        for (name, queue) in [("none", None), ("empty", Some(r#"{"next":0,"items":[]}"#))] {
            let d = data_folder(name);
            let p = d.join("soulseek.json");
            if let Some(q) = queue {
                std::fs::write(&p, q).unwrap();
            }
            assert!(!load_for_tests(&p).1, "{name}");
            assert_eq!(soulseek_queue(&d, false), Vec::new(), "{name}");
            std::fs::remove_dir_all(&d).ok();
        }
    }
}
