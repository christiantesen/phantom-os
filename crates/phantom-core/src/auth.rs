//! Autenticación por HWID nativo (Registro + Volumen) y firma HMAC-SHA256 (`XXXX-XXXX-XXXX-XXXX`).

use std::fs;
use std::path::PathBuf;

use sha2::{Digest, Sha256};
use windows::core::w;
use windows::Win32::Storage::FileSystem::GetVolumeInformationW;
use winreg::enums::HKEY_LOCAL_MACHINE;
use winreg::RegKey;

const SECRET_MASK: u8 = 0xA7;
const MASKED_SECRET: [u8; 33] = [
    0xF7, 0xCF, 0x93, 0xC9, 0xD3, 0x97, 0xCA, 0xF8,
    0xE8, 0xF4, 0xF8, 0x95, 0x97, 0x95, 0x91, 0xF8,
    0xDF, 0x9F, 0x91, 0xF8, 0xDF, 0x91, 0x93, 0xF8,
    0xF1, 0x94, 0xF8, 0xF4, 0x94, 0xC4, 0xD5, 0x94,
    0xD3,
];

fn client_secret() -> [u8; 33] {
    let mut out = [0u8; 33];
    for (i, &b) in MASKED_SECRET.iter().enumerate() {
        out[i] = b ^ SECRET_MASK;
    }
    out
}

/// Implementación estándar RFC 2104 de HMAC-SHA256.
pub fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    const BLOCK_SIZE: usize = 64;
    let mut key_block = [0u8; BLOCK_SIZE];
    if key.len() > BLOCK_SIZE {
        let hashed = Sha256::digest(key);
        key_block[..32].copy_from_slice(&hashed);
    } else {
        key_block[..key.len()].copy_from_slice(key);
    }

    let mut ipad = [0x36u8; BLOCK_SIZE];
    let mut opad = [0x5cu8; BLOCK_SIZE];
    for i in 0..BLOCK_SIZE {
        ipad[i] ^= key_block[i];
        opad[i] ^= key_block[i];
    }

    let mut inner = Sha256::new();
    inner.update(ipad);
    inner.update(data);
    let inner_hash = inner.finalize();

    let mut outer = Sha256::new();
    outer.update(opad);
    outer.update(inner_hash);
    outer.finalize().into()
}

fn read_machine_guid() -> String {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    hklm.open_subkey("SOFTWARE\\Microsoft\\Cryptography")
        .and_then(|k| k.get_value::<String, _>("MachineGuid"))
        .unwrap_or_default()
}

fn read_system_volume_serial() -> u32 {
    let mut serial = 0u32;
    let ok = unsafe {
        GetVolumeInformationW(
            w!("C:\\"),
            None,
            Some(&mut serial),
            None,
            None,
            None,
        )
    }
    .is_ok();
    if ok { serial } else { 0 }
}

/// Obtiene el HWID estable de 16 caracteres hex sin depender de `wmic`.
pub fn get_hwid() -> String {
    let guid = read_machine_guid();
    let serial = read_system_volume_serial();
    let computer = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "UNKNOWN".into());

    let raw = if !guid.is_empty() {
        format!("{guid}_{serial:08X}")
    } else {
        format!("{computer}_{serial:08X}")
    };

    let digest = Sha256::digest(raw.as_bytes());
    hex::encode_upper(&digest[..8])
}

fn expected_signature_hex(hwid: &str) -> String {
    let secret = client_secret();
    let clean_hwid = hwid.trim().to_uppercase();
    let mac = hmac_sha256(&secret, clean_hwid.as_bytes());
    hex::encode_upper(&mac[..8]) // 16 caracteres hex
}

/// Genera una llave en formato `XXXX-XXXX-XXXX-XXXX` para un `hwid` dado.
pub fn generate_license_for_hwid(hwid: &str) -> String {
    let sig = expected_signature_hex(hwid);
    format!("{}-{}-{}-{}", &sig[0..4], &sig[4..8], &sig[8..12], &sig[12..16])
}

/// Comparación en tiempo constante de dos slices de igual longitud.
fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Verifica una llave `XXXX-XXXX-XXXX-XXXX` (o sin guiones) para un `hwid`.
pub fn verify_license(hwid: &str, license_key: &str) -> bool {
    let clean_key: String = license_key
        .trim()
        .replace('-', "")
        .replace(' ', "")
        .to_uppercase();
    let expected = expected_signature_hex(hwid);
    constant_time_eq(clean_key.as_bytes(), expected.as_bytes())
}

fn license_file_path() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    Some(PathBuf::from(appdata).join("PhantomOS_Lic.dat"))
}

pub fn save_license(license_key: &str) -> std::io::Result<()> {
    let Some(path) = license_file_path() else {
        return Ok(());
    };
    fs::write(path, license_key.trim())
}

pub fn load_license() -> Option<String> {
    let path = license_file_path()?;
    let raw = fs::read_to_string(path).ok()?;
    let trimmed = raw.trim().to_string();
    if trimmed.is_empty() { None } else { Some(trimmed) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hwid_has_expected_length() {
        let hwid = get_hwid();
        assert_eq!(hwid.len(), 16);
        assert!(hwid.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn rfc4231_hmac_sha256_vector_matches() {
        let key = [0x0bu8; 20];
        let mac = hmac_sha256(&key, b"Hi There");
        assert_eq!(
            hex::encode(mac),
            "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
        );
    }

    #[test]
    fn secret_unmasks_correctly() {
        assert_eq!(&client_secret(), b"Ph4nt0m_OS_2026_x86_x64_V3_S3cr3t");
    }

    #[test]
    fn license_roundtrip_accepts_valid_and_rejects_other_hwid() {
        let hwid = "A1B2C3D4E5F60708";
        let key = generate_license_for_hwid(hwid);
        assert_eq!(key.len(), 19); // XXXX-XXXX-XXXX-XXXX
        assert!(verify_license(hwid, &key));
        assert!(verify_license(hwid, &key.replace('-', "")));
        assert!(!verify_license("FFFFFFFFFFFFFFFF", &key));
    }
}
