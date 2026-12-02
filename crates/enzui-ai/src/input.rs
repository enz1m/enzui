//! Inputs passed to the service by descriptor.
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::fd::{AsFd, OwnedFd};

use rustix::fs::{MemfdFlags, SealFlags};

/// Creates a memfd sealed against writes, growth, shrinking and seal changes.
///
/// # Errors
/// Fails if creation, writing, seeking or sealing fails.
pub fn sealed_memfd(name: &str, bytes: &[u8]) -> std::io::Result<OwnedFd> {
    let fd = rustix::fs::memfd_create(name, MemfdFlags::CLOEXEC | MemfdFlags::ALLOW_SEALING)?;
    let mut file = std::fs::File::from(fd);
    file.write_all(bytes)?;
    file.seek(SeekFrom::Start(0))?;
    let fd = OwnedFd::from(file);
    rustix::fs::fcntl_add_seals(
        &fd,
        SealFlags::WRITE | SealFlags::GROW | SealFlags::SHRINK | SealFlags::SEAL,
    )?;
    Ok(fd)
}

/// Reads a seekable descriptor from offset zero and closes it.
///
/// # Errors
/// Fails on I/O errors.
pub fn read_fd(fd: OwnedFd) -> std::io::Result<Vec<u8>> {
    let mut file = std::fs::File::from(fd);
    file.seek(SeekFrom::Start(0))?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// Pixel layout of raw image input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PixelFormat {
    /// 8-bit red, green, blue, alpha.
    Rgba8,
    /// 8-bit blue, green, red, alpha (the usual screen capture layout).
    Bgra8,
}

/// An image for OCR, vision or background removal.
#[derive(Debug)]
pub struct Image {
    pub(crate) fd: OwnedFd,
    pub(crate) raw: Option<(PixelFormat, u32, u32, u32)>,
}

impl Image {
    /// Duplicates an open PNG, JPEG or WebP descriptor. The service snapshots
    /// the file when it receives the request.
    ///
    /// # Errors
    /// Fails when the descriptor cannot be duplicated.
    pub fn from_file(file: &std::fs::File) -> std::io::Result<Self> {
        Ok(Self {
            fd: file.as_fd().try_clone_to_owned()?,
            raw: None,
        })
    }

    /// Encoded image bytes, copied into a sealed memfd.
    ///
    /// # Errors
    /// Returns an I/O error if preparing the sealed memfd fails.
    pub fn from_bytes(bytes: &[u8]) -> std::io::Result<Self> {
        Ok(Self {
            fd: sealed_memfd("enzui-ai-image", bytes)?,
            raw: None,
        })
    }

    /// Raw pixels, copied into a sealed memfd. `stride` is bytes per row.
    ///
    /// # Errors
    /// Returns `InvalidInput` if `stride` is less than `width * 4` or `pixels`
    /// holds fewer than `stride * height` bytes. Memfd preparation can also fail.
    pub fn from_pixels(
        format: PixelFormat,
        width: u32,
        height: u32,
        stride: u32,
        pixels: &[u8],
    ) -> std::io::Result<Self> {
        let needed = u64::from(stride) * u64::from(height);
        if u64::from(stride) < u64::from(width) * 4 || (pixels.len() as u64) < needed {
            return Err(std::io::Error::from(std::io::ErrorKind::InvalidInput));
        }
        Ok(Self {
            fd: sealed_memfd("enzui-ai-pixels", pixels)?,
            raw: Some((format, width, height, stride)),
        })
    }

    /// Takes ownership of a sealed memfd containing encoded image bytes.
    pub fn from_sealed_memfd(fd: OwnedFd) -> Self {
        Self { fd, raw: None }
    }

    /// Takes ownership of a sealed memfd containing raw pixels.
    pub fn from_sealed_pixels(
        fd: OwnedFd,
        format: PixelFormat,
        width: u32,
        height: u32,
        stride: u32,
    ) -> Self {
        Self {
            fd,
            raw: Some((format, width, height, stride)),
        }
    }
}

/// Audio for batch transcription.
#[derive(Debug)]
pub struct Audio {
    pub(crate) fd: OwnedFd,
    pub(crate) raw: Option<(u32, u32)>,
}

impl Audio {
    /// A WAV file (PCM s16le) in an already-open file.
    ///
    /// # Errors
    /// Fails when the descriptor cannot be duplicated.
    pub fn from_wav_file(file: &std::fs::File) -> std::io::Result<Self> {
        Ok(Self {
            fd: file.as_fd().try_clone_to_owned()?,
            raw: None,
        })
    }

    /// WAV bytes, copied into a sealed memfd.
    ///
    /// # Errors
    /// Returns an I/O error if preparing the sealed memfd fails.
    pub fn from_wav_bytes(bytes: &[u8]) -> std::io::Result<Self> {
        Ok(Self {
            fd: sealed_memfd("enzui-ai-audio", bytes)?,
            raw: None,
        })
    }

    /// Copies interleaved signed 16-bit little-endian PCM into a sealed memfd.
    ///
    /// # Errors
    /// Returns an I/O error if preparing the sealed memfd fails.
    pub fn from_pcm_s16le(sample_rate: u32, channels: u32, pcm: &[u8]) -> std::io::Result<Self> {
        Ok(Self {
            fd: sealed_memfd("enzui-ai-pcm", pcm)?,
            raw: Some((sample_rate, channels)),
        })
    }
}
