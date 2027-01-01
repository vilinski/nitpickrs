//! The file that tells a later call where the server of a plan is.
//!
//! It is in a folder that only the user can read, because it holds the token of the calls. The server
//! keeps a lock on its file. The system removes the lock at the end of the process, so a call never
//! trusts the file of a dead server, whose port can belong to another program now.

use std::fs::{self, DirBuilder, File, Permissions, TryLockError};
use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::io::{self, Read as _, Write as _};
use std::net::SocketAddr;
use std::os::unix::fs::{DirBuilderExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// A running server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Entry {
    /// The full path of the plan.
    pub plan: PathBuf,
    /// The terminal session with the overlay. Empty for `--http`.
    pub session: String,
    /// The address of the server.
    pub address: SocketAddr,
    /// The token of the calls. The page has another one.
    pub token: String,
    /// The process id of the server.
    pub pid: u32,
}

/// The place of the entry for 1 plan in 1 terminal session.
#[derive(Debug)]
pub(super) struct Registry {
    file: PathBuf,
    plan: PathBuf,
    session: String,
}

impl Registry {
    /// The place in the cache folder of the user.
    pub(super) fn open(plan: &Path, session: &str) -> io::Result<Self> {
        let home = std::env::var_os("HOME")
            .filter(|home| !home.is_empty())
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "HOME is not set"))?;
        Self::at(&Path::new(&home).join(".cache/nitpickrs"), plan, session)
    }

    fn at(dir: &Path, plan: &Path, session: &str) -> io::Result<Self> {
        DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
        // The folder can be older than this program. This fails for the folder of another user.
        fs::set_permissions(dir, Permissions::from_mode(0o700))?;
        let mut hasher = DefaultHasher::new();
        (plan, session).hash(&mut hasher);
        Ok(Self {
            file: dir.join(format!("{:016x}.json", hasher.finish())),
            plan: plan.to_owned(),
            session: session.to_owned(),
        })
    }

    /// Waits until no other call looks for a server or starts one. The returned file is the lock.
    pub(super) fn starting(&self) -> io::Result<File> {
        let lock = File::create(self.file.with_file_name("start.lock"))?;
        lock.lock()?;
        Ok(lock)
    }

    /// The running server of this plan. Call it under the lock of [`Registry::starting`].
    pub(super) fn find(&self) -> io::Result<Option<Entry>> {
        let mut file = match File::open(&self.file) {
            Ok(file) => file,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e),
        };
        match file.try_lock() {
            Err(TryLockError::WouldBlock) => {}
            Err(TryLockError::Error(e)) => return Err(e),
            // The server is dead.
            Ok(()) => {
                fs::remove_file(&self.file)?;
                return Ok(None);
            }
        }
        let mut text = String::new();
        file.read_to_string(&mut text)?;
        Ok(self.parse(&text))
    }

    fn parse(&self, text: &str) -> Option<Entry> {
        serde_json::from_str::<Entry>(text)
            .ok()
            .filter(|e| e.plan == self.plan && e.session == self.session)
    }

    /// Writes the whole entry at once, so that a call never reads a part of it. The server keeps
    /// the returned file, which holds the lock.
    pub(super) fn write(&self, address: SocketAddr, token: &str) -> io::Result<File> {
        let entry = Entry {
            plan: self.plan.clone(),
            session: self.session.clone(),
            address,
            token: token.to_owned(),
            pid: std::process::id(),
        };
        let dir = self.file.parent().unwrap_or(Path::new("."));
        let mut file = tempfile::NamedTempFile::new_in(dir)?;
        file.write_all(serde_json::to_string(&entry)?.as_bytes())?;
        file.as_file().lock()?;
        file.persist(&self.file).map_err(|e| e.error)
    }

    /// Removes the entry of the server with this token, but not the entry of a newer server.
    pub(super) fn remove(&self, token: &str) {
        // Without the lock, a newer entry could come between the check and the removal.
        let _lock = self.starting();
        let text = fs::read_to_string(&self.file).unwrap_or_default();
        if self.parse(&text).is_some_and(|e| e.token == token) {
            let _ = fs::remove_file(&self.file);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_belongs_to_1_plan_in_1_session_and_only_the_user_can_read_it() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("live");
        let place = |plan: &str, session| Registry::at(&dir, Path::new(plan), session).unwrap();
        let one = place("/a/plan.md", "s1");
        let address = SocketAddr::from(([127, 0, 0, 1], 4000));
        let lock = one.write(address, "secret").unwrap();
        let entry = one.find().unwrap().unwrap();
        assert_eq!((entry.address, entry.token.as_str()), (address, "secret"));
        assert_eq!(place("/a/plan.md", "s2").find().unwrap(), None);
        assert_eq!(place("/b/plan.md", "s1").find().unwrap(), None);
        let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!((mode(&dir), mode(&one.file)), (0o700, 0o600));
        one.remove("other");
        assert!(one.find().unwrap().is_some());
        one.remove("secret");
        assert_eq!(one.find().unwrap(), None);
        drop(lock);

        // The end of the process removes the lock, so the entry of a dead server counts no more.
        drop(one.write(address, "secret").unwrap());
        assert_eq!(one.find().unwrap(), None);
        assert!(!one.file.exists());
    }
}
