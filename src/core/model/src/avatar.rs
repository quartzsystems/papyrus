// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Profile pictures.

use crate::ValidationError;

/// The largest profile picture accepted, in bytes (512 KiB).
pub const MAX_AVATAR_BYTES: usize = 512 * 1024;

/// An image format a profile picture may have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageFormat {
    Png,
    Jpeg,
    Webp,
}

impl ImageFormat {
    /// Recognizes the format from the file's first bytes.
    pub fn sniff(bytes: &[u8]) -> Option<Self> {
        if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            Some(Self::Png)
        } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
            Some(Self::Jpeg)
        } else if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
            Some(Self::Webp)
        } else {
            None
        }
    }

    pub fn content_type(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::Webp => "image/webp",
        }
    }

    pub fn from_content_type(s: &str) -> Option<Self> {
        match s {
            "image/png" => Some(Self::Png),
            "image/jpeg" => Some(Self::Jpeg),
            "image/webp" => Some(Self::Webp),
            _ => None,
        }
    }
}

/// A profile picture: a PNG, JPEG or WebP image of at most
/// [`MAX_AVATAR_BYTES`]. The format is read from the bytes, never taken from
/// what a client claims.
#[derive(Clone, PartialEq, Eq)]
pub struct Avatar {
    format: ImageFormat,
    data: Vec<u8>,
}

impl Avatar {
    pub fn new(data: Vec<u8>) -> Result<Self, ValidationError> {
        if data.is_empty() {
            return Err(ValidationError::new("avatar", "the image is empty"));
        }
        if data.len() > MAX_AVATAR_BYTES {
            return Err(ValidationError::new(
                "avatar",
                format!("the image is larger than {} KiB", MAX_AVATAR_BYTES / 1024),
            ));
        }
        let format = ImageFormat::sniff(&data).ok_or_else(|| {
            ValidationError::new("avatar", "the image must be a PNG, JPEG or WebP file")
        })?;
        Ok(Self { format, data })
    }

    pub fn format(&self) -> ImageFormat {
        self.format
    }

    pub fn data(&self) -> &[u8] {
        &self.data
    }
}

impl std::fmt::Debug for Avatar {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Avatar")
            .field("format", &self.format)
            .field("bytes", &self.data.len())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";

    #[test]
    fn recognizes_the_three_formats() {
        assert_eq!(ImageFormat::sniff(PNG), Some(ImageFormat::Png));
        assert_eq!(
            ImageFormat::sniff(&[0xff, 0xd8, 0xff, 0xe0]),
            Some(ImageFormat::Jpeg)
        );
        assert_eq!(
            ImageFormat::sniff(b"RIFF\x10\0\0\0WEBPVP8 "),
            Some(ImageFormat::Webp)
        );
        for format in [ImageFormat::Png, ImageFormat::Jpeg, ImageFormat::Webp] {
            assert_eq!(
                ImageFormat::from_content_type(format.content_type()),
                Some(format)
            );
        }
    }

    #[test]
    fn refuses_other_files() {
        for bytes in [
            &b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>"[..],
            b"GIF89a",
            b"RIFF\x10\0\0\0WAVE",
            b"\x89PN",
            b"",
        ] {
            assert!(Avatar::new(bytes.to_vec()).is_err(), "{bytes:?}");
        }
        assert_eq!(ImageFormat::from_content_type("image/svg+xml"), None);
    }

    #[test]
    fn limits_the_size() {
        let mut big = PNG.to_vec();
        big.resize(MAX_AVATAR_BYTES, 0);
        assert!(Avatar::new(big.clone()).is_ok());
        big.push(0);
        assert!(Avatar::new(big).is_err());
    }
}
