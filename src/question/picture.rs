//! The pictures of the options: the path, the limits, the format and the `data:` address.
//!
//! The page loads nothing from outside, so it holds the picture files themselves.
//! The first bytes of a file tell its format. Its name does not count.

use std::fs::File;
use std::io::Read as _;
use std::path::{Path, PathBuf};

/// The largest picture file: 2 MiB.
pub const MAX_FILE: u64 = 2 * 1024 * 1024;

/// The largest size of all picture files of a page together: 8 MiB.
pub const MAX_PAGE: u64 = 8 * 1024 * 1024;

/// A picture of an option.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    /// The text of the picture.
    pub alt: String,
    /// The `data:` address with the content of the file.
    pub address: String,
}

/// A picture line that is not valid.
#[derive(Debug, thiserror::Error)]
pub(super) enum PictureError {
    #[error("a picture must be `![text](path)`")]
    Syntax,
    #[error("a picture must be a file, not the address `{0}`")]
    Address(String),
    #[error("cannot read the picture `{path}`: {source}")]
    Read {
        path: String,
        source: std::io::Error,
    },
    #[error("the picture `{0}` is not a file")]
    NoFile(String),
    #[error("the picture `{0}` is not PNG, JPEG, WebP or GIF")]
    Format(String),
    #[error("the picture `{0}` is larger than 2 MiB")]
    TooLarge(String),
    #[error("the pictures of the page are larger than 8 MiB together")]
    PageTooLarge,
}

/// Reads the pictures of a page and counts their size.
pub(super) struct Loader<'a> {
    /// The folder at which a relative path starts.
    dir: &'a Path,
    /// The size of all pictures so far.
    total: u64,
}

impl<'a> Loader<'a> {
    pub(super) const fn new(dir: &'a Path) -> Self {
        Self { dir, total: 0 }
    }

    /// Reads the picture of a line `![text](path)`. The error is the message for that line.
    pub(super) fn load(&mut self, line: &str) -> Result<Picture, PictureError> {
        let (alt, path) = line
            .strip_prefix("![")
            .and_then(|l| l.strip_suffix(')'))
            .and_then(|l| l.split_once("]("))
            .map(|(alt, path)| (alt.trim(), path.trim()))
            .filter(|(_, path)| !path.is_empty())
            .ok_or(PictureError::Syntax)?;
        if is_address(path) {
            return Err(PictureError::Address(path.to_owned()));
        }
        let data = self.read(path)?;
        let format = format(&data).ok_or_else(|| PictureError::Format(path.to_owned()))?;
        Ok(Picture {
            alt: alt.to_owned(),
            address: format!("data:image/{format};base64,{}", base64(&data)),
        })
    }

    fn read(&mut self, path: &str) -> Result<Vec<u8>, PictureError> {
        let file: PathBuf = self.dir.join(path);
        let cannot = |source| PictureError::Read {
            path: path.to_owned(),
            source,
        };
        // The check comes before the open: the open of a pipe waits for a writer.
        if !std::fs::metadata(&file).map_err(cannot)?.is_file() {
            return Err(PictureError::NoFile(path.to_owned()));
        }
        let mut data = Vec::new();
        File::open(&file)
            .map_err(cannot)?
            .take(MAX_FILE + 1)
            .read_to_end(&mut data)
            .map_err(cannot)?;
        let size = data.len() as u64;
        if size > MAX_FILE {
            return Err(PictureError::TooLarge(path.to_owned()));
        }
        self.total += size;
        if self.total > MAX_PAGE {
            return Err(PictureError::PageTooLarge);
        }
        Ok(data)
    }
}

/// A web address or a `data:` address, and not a path.
fn is_address(path: &str) -> bool {
    path.contains("://")
        || path.starts_with("//")
        || path
            .get(..5)
            .is_some_and(|head| head.eq_ignore_ascii_case("data:"))
}

/// The name of the format in the media type, from the first bytes of the file.
fn format(data: &[u8]) -> Option<&'static str> {
    if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else if data.starts_with(b"\xff\xd8\xff") {
        Some("jpeg")
    } else if data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a") {
        Some("gif")
    } else if data.starts_with(b"RIFF") && data.get(8..12) == Some(b"WEBP") {
        Some("webp")
    } else {
        None
    }
}

/// Standard base64 with padding.
fn base64(data: &[u8]) -> String {
    const CHARS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for part in data.chunks(3) {
        let byte = |i: usize| u32::from(part.get(i).copied().unwrap_or(0));
        let bits = byte(0) << 16 | byte(1) << 8 | byte(2);
        for i in 0..4 {
            if i <= part.len() {
                out.push(char::from(CHARS[(bits >> (18 - 6 * i) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_pads_the_end() {
        // The test vectors of RFC 4648.
        for (data, text) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(base64(data.as_bytes()), text);
        }
        assert_eq!(base64(&[0xfb, 0xff, 0xfe]), "+//+");
    }

    #[test]
    fn the_first_bytes_tell_the_format() {
        assert_eq!(format(b"\x89PNG\r\n\x1a\nrest"), Some("png"));
        assert_eq!(format(b"\xff\xd8\xff\xe0"), Some("jpeg"));
        assert_eq!(format(b"GIF87a"), Some("gif"));
        assert_eq!(format(b"RIFF\0\0\0\0WEBPVP8 "), Some("webp"));
        assert_eq!(format(b"RIFF\0\0\0\0WAVE"), None);
        assert_eq!(format(b"<svg xmlns"), None);
        assert_eq!(format(b""), None);
    }

    #[test]
    fn a_picture_line_has_a_path() {
        let mut loader = Loader::new(Path::new("."));
        for line in ["![a]", "![a]()", "![a](x.png) more", "![a](x.png"] {
            let e = loader.load(line).unwrap_err();
            assert_eq!(e.to_string(), "a picture must be `![text](path)`", "{line}");
        }
        for path in ["https://x.y/a.png", "//x.y/a.png", "DATA:image/png;base64,"] {
            let e = loader.load(&format!("![a]({path})")).unwrap_err();
            assert!(e.to_string().contains("not the address"), "{e}");
        }
    }
}
