//! Provisioning blob — the binary format flashed to the `prov` partition (or
//! optionally read from an SD card's `wifi.conf`). One source of truth shared
//! between the backend (which generates it), the `paperanywhere-provtool` CLI,
//! and the firmware (which reads it on first boot, migrates it into NVS, then
//! erases the partition).
//!
//! Layout is fixed-offset C-style so firmware can parse it without allocation:
//!
//! ```text
//! Offset  Size  Field
//!   0       4   magic = b"PAPR"
//!   4       1   version
//!   5       1   flags     bit 0 = has_claim_code, bit 1 = has_backend_url
//!   6       2   ssid_len  (LE)
//!   8       2   password_len  (LE)
//!  10       2   backend_url_len  (LE)
//!  12       1   claim_code_len
//!  13       3   reserved (zero)
//!  16      32   ssid          (NUL-padded)
//!  48      64   password      (NUL-padded)
//! 112     128   backend_url   (NUL-padded)
//! 240      16   claim_code    (NUL-padded; ignored if !has_claim_code)
//! 256       4   crc32 over bytes 0..256 (IEEE poly, init 0xFFFFFFFF, reflected)
//! 260      ..  trailing zero pad to BLOB_SIZE
//! ```

use alloc::string::String;
use alloc::vec::Vec;

pub const MAGIC: [u8; 4] = *b"PAPR";
pub const VERSION: u8 = 1;

/// Total blob size including the CRC and zero pad. 4 KB = one ESP32-S3 flash sector.
pub const BLOB_SIZE: usize = 4096;

pub const FLAG_HAS_CLAIM_CODE: u8 = 1 << 0;
pub const FLAG_HAS_BACKEND_URL: u8 = 1 << 1;

const OFF_MAGIC: usize = 0;
const OFF_VERSION: usize = 4;
const OFF_FLAGS: usize = 5;
const OFF_SSID_LEN: usize = 6;
const OFF_PASSWORD_LEN: usize = 8;
const OFF_BACKEND_URL_LEN: usize = 10;
const OFF_CLAIM_CODE_LEN: usize = 12;
const OFF_SSID: usize = 16;
const OFF_PASSWORD: usize = 48;
const OFF_BACKEND_URL: usize = 112;
const OFF_CLAIM_CODE: usize = 240;
const OFF_CRC: usize = 256;
const CRC_REGION_END: usize = 256;

pub const MAX_SSID: usize = 32;
pub const MAX_PASSWORD: usize = 64;
pub const MAX_BACKEND_URL: usize = 128;
pub const MAX_CLAIM_CODE: usize = 16;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProvBlob {
    pub ssid: String,
    pub password: String,
    pub backend_url: Option<String>,
    pub claim_code: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProvError {
    /// Buffer too small to hold the canonical blob layout.
    BufferTooSmall,
    /// `magic` doesn't match `b"PAPR"`.
    BadMagic,
    /// `version` is newer than this firmware knows how to read.
    BadVersion,
    /// CRC32 mismatch — bytes corrupt or partially written.
    BadCrc,
    /// A field length exceeded its hard cap.
    FieldTooLong,
    /// A field's UTF-8 was invalid.
    BadUtf8,
}

impl ProvBlob {
    /// Serialize this blob into a fresh `Vec<u8>` of length `BLOB_SIZE`.
    pub fn encode(&self) -> Result<Vec<u8>, ProvError> {
        if self.ssid.len() > MAX_SSID
            || self.password.len() > MAX_PASSWORD
            || self.backend_url.as_ref().map(|s| s.len()).unwrap_or(0) > MAX_BACKEND_URL
            || self.claim_code.as_ref().map(|s| s.len()).unwrap_or(0) > MAX_CLAIM_CODE
        {
            return Err(ProvError::FieldTooLong);
        }
        let mut buf = alloc::vec![0u8; BLOB_SIZE];
        buf[OFF_MAGIC..OFF_MAGIC + 4].copy_from_slice(&MAGIC);
        buf[OFF_VERSION] = VERSION;

        let mut flags = 0u8;
        if self.backend_url.is_some() { flags |= FLAG_HAS_BACKEND_URL; }
        if self.claim_code.is_some() { flags |= FLAG_HAS_CLAIM_CODE; }
        buf[OFF_FLAGS] = flags;

        write_u16(&mut buf, OFF_SSID_LEN, self.ssid.len() as u16);
        write_u16(&mut buf, OFF_PASSWORD_LEN, self.password.len() as u16);
        write_u16(
            &mut buf,
            OFF_BACKEND_URL_LEN,
            self.backend_url.as_ref().map(|s| s.len() as u16).unwrap_or(0),
        );
        buf[OFF_CLAIM_CODE_LEN] = self.claim_code.as_ref().map(|s| s.len() as u8).unwrap_or(0);

        write_field(&mut buf, OFF_SSID, MAX_SSID, self.ssid.as_bytes());
        write_field(&mut buf, OFF_PASSWORD, MAX_PASSWORD, self.password.as_bytes());
        if let Some(url) = &self.backend_url {
            write_field(&mut buf, OFF_BACKEND_URL, MAX_BACKEND_URL, url.as_bytes());
        }
        if let Some(code) = &self.claim_code {
            write_field(&mut buf, OFF_CLAIM_CODE, MAX_CLAIM_CODE, code.as_bytes());
        }
        let crc = crc32(&buf[..CRC_REGION_END]);
        buf[OFF_CRC..OFF_CRC + 4].copy_from_slice(&crc.to_le_bytes());
        Ok(buf)
    }

    /// Parse a `ProvBlob` from raw bytes. The caller is responsible for reading
    /// at least `BLOB_SIZE` bytes from the partition; trailing pad is ignored.
    pub fn decode(buf: &[u8]) -> Result<Self, ProvError> {
        if buf.len() < BLOB_SIZE { return Err(ProvError::BufferTooSmall); }
        if &buf[OFF_MAGIC..OFF_MAGIC + 4] != MAGIC { return Err(ProvError::BadMagic); }
        if buf[OFF_VERSION] != VERSION { return Err(ProvError::BadVersion); }

        let expected_crc = u32::from_le_bytes(buf[OFF_CRC..OFF_CRC + 4].try_into().unwrap());
        let actual_crc = crc32(&buf[..CRC_REGION_END]);
        if expected_crc != actual_crc { return Err(ProvError::BadCrc); }

        let flags = buf[OFF_FLAGS];
        let ssid_len = read_u16(buf, OFF_SSID_LEN) as usize;
        let password_len = read_u16(buf, OFF_PASSWORD_LEN) as usize;
        let backend_url_len = read_u16(buf, OFF_BACKEND_URL_LEN) as usize;
        let claim_code_len = buf[OFF_CLAIM_CODE_LEN] as usize;
        if ssid_len > MAX_SSID || password_len > MAX_PASSWORD
            || backend_url_len > MAX_BACKEND_URL || claim_code_len > MAX_CLAIM_CODE
        {
            return Err(ProvError::FieldTooLong);
        }

        let ssid = read_string(&buf[OFF_SSID..OFF_SSID + MAX_SSID], ssid_len)?;
        let password = read_string(&buf[OFF_PASSWORD..OFF_PASSWORD + MAX_PASSWORD], password_len)?;
        let backend_url = if flags & FLAG_HAS_BACKEND_URL != 0 {
            Some(read_string(
                &buf[OFF_BACKEND_URL..OFF_BACKEND_URL + MAX_BACKEND_URL],
                backend_url_len,
            )?)
        } else {
            None
        };
        let claim_code = if flags & FLAG_HAS_CLAIM_CODE != 0 {
            Some(read_string(
                &buf[OFF_CLAIM_CODE..OFF_CLAIM_CODE + MAX_CLAIM_CODE],
                claim_code_len,
            )?)
        } else {
            None
        };
        Ok(Self { ssid, password, backend_url, claim_code })
    }
}

fn write_u16(buf: &mut [u8], off: usize, value: u16) {
    buf[off..off + 2].copy_from_slice(&value.to_le_bytes());
}

fn read_u16(buf: &[u8], off: usize) -> u16 {
    u16::from_le_bytes(buf[off..off + 2].try_into().unwrap())
}

fn write_field(buf: &mut [u8], off: usize, cap: usize, src: &[u8]) {
    let n = src.len().min(cap);
    buf[off..off + n].copy_from_slice(&src[..n]);
}

fn read_string(buf: &[u8], len: usize) -> Result<String, ProvError> {
    let s = core::str::from_utf8(&buf[..len]).map_err(|_| ProvError::BadUtf8)?;
    Ok(String::from(s))
}

/// IEEE 802.3 CRC-32 (poly 0xEDB88320, init 0xFFFFFFFF, reflected, xor-out 0xFFFFFFFF).
/// Computed via a small table — small enough to embed in firmware without bloating flash.
pub fn crc32(data: &[u8]) -> u32 {
    const POLY: u32 = 0xEDB88320;
    let mut table = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 { (c >> 1) ^ POLY } else { c >> 1 };
            k += 1;
        }
        table[i] = c;
        i += 1;
    }
    let mut crc: u32 = 0xFFFFFFFF;
    for &b in data {
        crc = (crc >> 8) ^ table[((crc ^ b as u32) & 0xFF) as usize];
    }
    !crc
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::string::ToString;

    #[test]
    fn roundtrip_minimal() {
        let p = ProvBlob {
            ssid: "home-wifi".to_string(),
            password: "hunter2hunter2".to_string(),
            backend_url: None,
            claim_code: None,
        };
        let bytes = p.encode().unwrap();
        assert_eq!(bytes.len(), BLOB_SIZE);
        assert_eq!(&bytes[..4], &MAGIC);
        let back = ProvBlob::decode(&bytes).unwrap();
        assert_eq!(p, back);
    }

    #[test]
    fn roundtrip_all_fields() {
        let p = ProvBlob {
            ssid: "guest-iot".to_string(),
            password: "let me in 4 real".to_string(),
            backend_url: Some("https://api.paperanywhere.io".to_string()),
            claim_code: Some("ABCD3F".to_string()),
        };
        let bytes = p.encode().unwrap();
        let back = ProvBlob::decode(&bytes).unwrap();
        assert_eq!(p, back);
    }

    #[test]
    fn bad_magic_rejected() {
        let mut bytes = ProvBlob {
            ssid: "x".to_string(),
            password: "y".to_string(),
            backend_url: None,
            claim_code: None,
        }
        .encode()
        .unwrap();
        bytes[0] = b'Z';
        assert!(matches!(ProvBlob::decode(&bytes), Err(ProvError::BadMagic)));
    }

    #[test]
    fn bad_crc_rejected() {
        let mut bytes = ProvBlob {
            ssid: "x".to_string(),
            password: "y".to_string(),
            backend_url: None,
            claim_code: None,
        }
        .encode()
        .unwrap();
        bytes[100] ^= 0xFF;
        assert!(matches!(ProvBlob::decode(&bytes), Err(ProvError::BadCrc)));
    }

    #[test]
    fn oversize_fields_rejected() {
        let too_long = "x".repeat(MAX_SSID + 1);
        let p = ProvBlob {
            ssid: too_long,
            password: "p".to_string(),
            backend_url: None,
            claim_code: None,
        };
        assert!(matches!(p.encode(), Err(ProvError::FieldTooLong)));
    }

    #[test]
    fn crc_known_vector() {
        // "123456789" → 0xCBF43926 (standard CRC-32 IEEE test vector).
        assert_eq!(crc32(b"123456789"), 0xCBF43926);
    }
}
