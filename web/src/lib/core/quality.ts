// A file's and a record's quality, the server's one rule and wording (`words::lossless`, `words::quality`, shared/quality.json):
// the Library's order and filter, a record's lines and its copies' read it alike. Pure.

/** The formats that lose nothing, as the catalogue names them; an MP4 by its bitrate (`isLossless`). */
const LOSSLESS = new Set(['FLAC', 'WAV', 'AIFF', 'APE', 'WAVPACK']);
/** Whether a file or a record loses nothing, the server's one rule (`words::lossless`, shared/quality.json): FLAC, WAV, AIFF,
 *  APE and WavPack, and an MP4 at 500 kbps or more, which is ALAC. */
export const isLossless = (format: string | null | undefined, kbps: number | null = null) => {
  const f = format?.toUpperCase();
  return !!f && (LOSSLESS.has(f) || (f === 'MP4' && kbps !== null && kbps >= 500));
};
/** A record's or a copy's quality as every line says it, the server's one wording (`words::quality`, shared/quality.json):
 *  "FLAC", "MP3 320 kbps"; "Mixed formats" where its files differ, with no bitrate, as none is the whole record's. */
export const quality = (a: { format: string | null; bitrate_kbps: number | null }) =>
  !a.format ? 'Mixed formats' : isLossless(a.format, a.bitrate_kbps) || !a.bitrate_kbps ? a.format : `${a.format} ${a.bitrate_kbps} kbps`;
