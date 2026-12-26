//! A Cratarr library by its folder's id for life (CU17, SCENARIOS-LB §1): `folders.home`, as decimal text ("3"; its key
//! `cratarr/3`), never its path. What a start reads of a source's settings to place its libraries and give their folders ids.
#[cfg(any(test, feature = "test-utils"))]
use cratarr_catalogue::catalogue_ext::CatalogueFolders;

/// A test's libraries chosen at `(path, kind)`, each by its folder's id for life, given now in `data`'s catalogue: as Settings
/// names a library added by its path, so a test's settings file is the shape a start reads.
#[cfg(any(test, feature = "test-utils"))]
pub fn chosen_for_tests(data: &std::path::Path, chosen: &[(&str, &str)]) -> serde_json::Value {
    let cat = cratarr_store::catalogue::Catalogue::open_as_is(Some(&data.join("catalogue.sqlite"))).expect("the catalogue");
    let paths: Vec<String> = chosen.iter().map(|(p, _)| p.trim_end_matches('/').to_string()).collect();
    cat.file().write_blocking(|cat_tx| cat.give_ids(cat_tx, &paths)).expect("ids given");
    let ids = cat.ids_by_path().expect("ids read");
    let by_id = |(p, kind): &(&str, &str)| {
        let p = p.trim_end_matches('/');
        serde_json::json!({ "id": ids[p].to_string(), "path": p, "kind": kind })
    };
    serde_json::Value::Array(chosen.iter().map(by_id).collect())
}
