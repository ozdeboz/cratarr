//! Crates's methods on the moved, as an extension trait the move made.
use std::path::Path;

use anyhow::{Context, Result};

use crate::crates;
use cratarr_store::moved::Moved;
use cratarr_store::moved::Report;
use cratarr_store::moved::Walk;

/// What crates asks of the moved.
pub trait CratesMoved {
    /// `crate-images`: a Sounds like's picture is named by its seed (`crates::image_file`), so it moves with it. A picture
    /// already there stays, and the other is left under its old name, counted: of two pictures of one crate, one can show.
    fn images(&self, dir: &Path, report: &mut Report) -> Result<()>;
}

impl CratesMoved for Moved {
    fn images(&self, dir: &Path, report: &mut Report) -> Result<()> {
        let mut walk = Walk::default();
        let mut pictures = 0;
        if let Ok(files) = std::fs::read_dir(dir) {
            for file in files.flatten() {
                pictures += 1;
                let Some(id) = file.file_name().to_str().and_then(crates::image_crate) else { continue };
                let Some(new) = self.crate_id(&id, &mut walk) else { continue };
                let to = dir.join(crates::image_file(&new));
                if to.exists() {
                    walk.unmatched.push(id);
                } else {
                    std::fs::rename(file.path(), &to).with_context(|| format!("moving {}", file.path().display()))?;
                }
            }
        }
        report.walked("crate-images", pictures, walk);
        Ok(())
    }

}
