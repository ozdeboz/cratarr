//! A size on disk, in words.

const GB: u64 = 1_000_000_000;

/// A size as Health says it (AL03.3): in GB from one GB up ("150 GB", "199.9 GB"), else in MB or KB.
pub fn size_text(bytes: u64) -> String {
    let (n, unit) = match bytes {
        b if b >= GB => (b as f64 / GB as f64, "GB"),
        b if b >= 1_000_000 => (b as f64 / 1e6, "MB"),
        b => (b as f64 / 1e3, "KB"),
    };
    let s = format!("{n:.1}");
    format!("{} {unit}", s.strip_suffix(".0").unwrap_or(&s))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_size_reads_in_its_own_unit() {
        for (bytes, text) in [
            (0, "0 KB"),
            (1_500, "1.5 KB"),
            (999_949, "999.9 KB"),
            (1_000_000, "1 MB"),
            (8_400_000, "8.4 MB"),
            (999_900_000, "999.9 MB"),
            (1_000_000_000, "1 GB"),
            (150_000_000_000, "150 GB"),
            (199_900_000_000, "199.9 GB"),
        ] {
            assert_eq!(size_text(bytes), text);
        }
    }
}
