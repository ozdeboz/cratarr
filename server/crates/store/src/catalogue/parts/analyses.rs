use super::super::Catalogue;

/// The time signature of Beat this!'s beats and downbeats (milliseconds): beats a bar (0: none sure) and how sure.
pub fn meter_of(beats: &[u32], downbeats: &[u32]) -> (i64, f64) {
    let secs = |v: &[u32]| v.iter().map(|m| f64::from(*m) / 1000.0).collect::<Vec<f64>>();
    cratarr_rules::analysis::rhythm::meter(&secs(beats), &secs(downbeats)).map_or((0, 0.0), |(n, sure)| (i64::from(n), f64::from(sure)))
}

/// The first byte of the stored gating blocks: their format (1: six bytes a bin follow).
pub(crate) const BLOCKS_FORMAT: u8 = 1;

/// The gating blocks as stored: a format byte, then six bytes a bin (its index, then its count, little-endian).
pub fn blocks_bytes(blocks: &cratarr_domain::analysis::Loudness) -> Vec<u8> {
    let mut out = Vec::with_capacity(1 + blocks.0.len() * 6);
    out.push(BLOCKS_FORMAT);
    for (bin, count) in &blocks.0 {
        out.extend_from_slice(&bin.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
    }
    out
}

/// The gating blocks from their stored form: bytes, or (kept before the shape moved apart) JSON text.
pub fn blocks_from(value: rusqlite::types::ValueRef) -> cratarr_domain::analysis::Loudness {
    use rusqlite::types::ValueRef;
    match value {
        ValueRef::Blob([BLOCKS_FORMAT, b @ ..]) => cratarr_domain::analysis::Loudness(
            b.chunks_exact(6)
                .map(|c| (u16::from_le_bytes([c[0], c[1]]), u32::from_le_bytes([c[2], c[3], c[4], c[5]])))
                .collect(),
        ),
        ValueRef::Text(t) => std::str::from_utf8(t).ok().and_then(|t| serde_json::from_str(t).ok()).unwrap_or_default(),
        _ => Default::default(),
    }
}

impl Catalogue {
    /// The visuals' signals' store (AN2.5), as the analyses' open step attaches it (`signals::OPEN`); none attached reads as a file
    /// that can't be opened: none kept, worked out again. Once; a later one is ignored.
    pub fn attach_signals(&self, signals: std::sync::Arc<super::super::signals::SignalsStore>) {
        let _ = self.signals.set(signals);
    }
}
