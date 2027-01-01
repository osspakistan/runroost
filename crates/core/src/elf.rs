//! The little of the ELF header Runroost needs: CPU type and where the
//! appended filesystem image starts.

use std::fmt;
use std::io::{self, Read, Seek, SeekFrom};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arch {
    X86,
    X86_64,
    Arm,
    Aarch64,
    Other(u16),
}

impl Arch {
    pub fn host() -> Arch {
        match std::env::consts::ARCH {
            "x86" => Arch::X86,
            "x86_64" => Arch::X86_64,
            "arm" => Arch::Arm,
            "aarch64" => Arch::Aarch64,
            _ => Arch::Other(0),
        }
    }

    /// Whether `host` can run a binary of this type natively.
    pub fn runs_on(self, host: Arch) -> bool {
        self == host
            || matches!(
                (self, host),
                (Arch::X86, Arch::X86_64) | (Arch::Arm, Arch::Aarch64)
            )
    }
}

impl fmt::Display for Arch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Arch::X86 => f.write_str("x86 (32-bit)"),
            Arch::X86_64 => f.write_str("x86_64"),
            Arch::Arm => f.write_str("ARM (32-bit)"),
            Arch::Aarch64 => f.write_str("aarch64"),
            Arch::Other(n) => write!(f, "an unsupported CPU (ELF machine {n})"),
        }
    }
}

pub(crate) struct Header {
    pub arch: Arch,
    /// End of the ELF runtime, which is where the payload begins.
    pub payload_offset: u64,
}

/// `None` when the file is not a little-endian ELF executable.
pub(crate) fn read_header(file: &mut (impl Read + Seek)) -> io::Result<Option<Header>> {
    let mut h = [0u8; 64];
    file.seek(SeekFrom::Start(0))?;
    if let Err(e) = file.read_exact(&mut h) {
        return if e.kind() == io::ErrorKind::UnexpectedEof {
            Ok(None)
        } else {
            Err(e)
        };
    }
    if &h[..4] != b"\x7fELF" || h[5] != 1 {
        return Ok(None);
    }
    let u16_at = |i: usize| u16::from_le_bytes([h[i], h[i + 1]]);
    let (shoff, shentsize, shnum) = match h[4] {
        1 => (
            u64::from(u32::from_le_bytes(h[0x20..0x24].try_into().unwrap())),
            u16_at(0x2e),
            u16_at(0x30),
        ),
        2 => (
            u64::from_le_bytes(h[0x28..0x30].try_into().unwrap()),
            u16_at(0x3a),
            u16_at(0x3c),
        ),
        _ => return Ok(None),
    };
    let arch = match u16_at(0x12) {
        0x03 => Arch::X86,
        0x3e => Arch::X86_64,
        0x28 => Arch::Arm,
        0xb7 => Arch::Aarch64,
        n => Arch::Other(n),
    };
    let payload_offset = shoff.saturating_add(u64::from(shentsize) * u64::from(shnum));
    Ok(Some(Header {
        arch,
        payload_offset,
    }))
}
