//! Reading a file's tags and audio properties. Two layers are kept (decision 0008): each item's key as the format
//! stores it (ID3v2 "TPE1", Vorbis "ARTIST", …) and a normalised name in Picard's vocabulary ("artist"), with every
//! value as stored: nothing is split or merged here (see `normalise`). Cover art is not read.

/// Bumped when reading improves, so files that failed before are tried again (see `Catalogue::open`). Reader 10 names every role
/// tag Picard writes and reads ID3v2's TIPL, TMCL and IPLS pairs itself (SCENARIOS-CRED CRED.4, T-CRED-25). Reader 11 names a file's
/// type by its extension where its bytes name none (0.18.6, `read_tagged`): only the files that failed are read again.
/// Reader 12 reads a field from the file's primary tag alone where it holds it (0.19.1, `read_with`): only the files whose kept tags name
/// one field under two tags' keys are read again. Reader 13 folds a name in sort form as the plain one (issue #4, `alike_key`): the
/// files whose artist field names both spellings are read again.
pub const READER_VERSION: u32 = 13;
