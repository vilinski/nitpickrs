//! Replace a plan only after the clean copy is complete.

use std::fs;
use std::io::{self, Write};
use std::path::Path;

use nitpickrs::markdown::discussion;

#[derive(Debug, thiserror::Error)]
pub(super) enum Error {
    #[error(transparent)]
    Mark(#[from] discussion::Error),
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error("expected a regular file without a symbolic link")]
    File,
    #[error("the plan changed during cleanup. Try again")]
    Changed,
}

pub(super) fn run(path: &Path) -> Result<(), Error> {
    let metadata = path.symlink_metadata()?;
    if !metadata.is_file() {
        return Err(Error::File);
    }
    let source = fs::read_to_string(path)?;
    let clean = discussion::clean(&source)?;
    if clean == source {
        return Ok(());
    }
    let mut copy = tempfile::NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))?;
    copy.write_all(clean.as_bytes())?;
    copy.as_file().set_permissions(metadata.permissions())?;
    copy.as_file().sync_all()?;
    if fs::read_to_string(path)? != source {
        return Err(Error::Changed);
    }
    copy.persist(path).map_err(|e| e.error)?;
    Ok(())
}
