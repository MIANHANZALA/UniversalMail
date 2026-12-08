use aes_gcm::{
    aead::{Aead, KeyInit, Payload},
    Aes256Gcm, Nonce,
};
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use rand::RngCore;
use scrypt::{scrypt, Params};
use std::fs;
use std::path::{Path, PathBuf};
use subtle::ConstantTimeEq;
use windows_sys::Win32::Foundation::{LocalFree, HLOCAL};
use windows_sys::Win32::Security::Cryptography::{
    CryptProtectData, CryptUnprotectData, CRYPT_INTEGER_BLOB,
};
use windows_sys::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

const CRYPTPROTECT_UI_FORBIDDEN: u32 = 0x1;

pub fn get_data_root(custom_root: Option<&Path>) -> PathBuf {
    if let Some(p) = custom_root {
        return p.to_path_buf();
    }
    if let Ok(env_dir) = std::env::var("UniversalMail_DATA_DIR") {
        if !env_dir.trim().is_empty() {
            return PathBuf::from(env_dir);
        }
    }
    let base = std::env::var("LOCALAPPDATA")
        .or_else(|_| std::env::var("USERPROFILE").map(|u| format!("{u}\\AppData\\Local")))
        .unwrap_or_else(|_| ".".to_string());
    PathBuf::from(base).join("UniversalMail")
}

pub fn ensure_vault_directories(
    custom_root: Option<&Path>,
) -> Result<(PathBuf, PathBuf, PathBuf, PathBuf), String> {
    let root = get_data_root(custom_root);
    let config_dir = root.join("config");
    let data_dir = root.join("data");
    let attachments_dir = root.join("attachments");

    let is_new = !root.exists();
    fs::create_dir_all(&config_dir).map_err(|e| e.to_string())?;
    fs::create_dir_all(&data_dir).map_err(|e| e.to_string())?;
    fs::create_dir_all(&attachments_dir).map_err(|e| e.to_string())?;

    if is_new {
        if let Ok(user) = std::env::var("USERNAME") {
            let _ = std::process::Command::new("icacls")
                .args([
                    root.to_string_lossy().as_ref(),
                    "/inheritance:r",
                    "/grant:r",
                    &format!("{user}:(OI)(CI)F"),
                ])
                .output();
        }
    }

    Ok((root, config_dir, data_dir, attachments_dir))
}

pub fn protect_with_dpapi(raw: &[u8]) -> Result<Vec<u8>, String> {
    let mut in_buf = raw.to_vec();
    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: in_buf.len() as u32,
        pbData: in_buf.as_mut_ptr(),
    };
    let mut out_blob = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };

    let ok = unsafe {
        CryptProtectData(
            &in_blob,
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
    };
    if ok == 0 || out_blob.pbData.is_null() {
        return Err("DPAPI CryptProtectData failed".to_string());
    }
    let slice = unsafe { std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize) };
    let res = slice.to_vec();
    unsafe {
        LocalFree(out_blob.pbData as HLOCAL);
    }
    Ok(res)
}

pub fn unprotect_with_dpapi(enc: &[u8]) -> Result<Vec<u8>, String> {
    let mut in_buf = enc.to_vec();
    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: in_buf.len() as u32,
        pbData: in_buf.as_mut_ptr(),
    };
    let mut out_blob = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };

    let ok = unsafe {
        CryptUnprotectData(
            &in_blob,
            std::ptr::null_mut(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
    };
    if ok == 0 || out_blob.pbData.is_null() {
        return Err("DPAPI CryptUnprotectData failed".to_string());
    }
    let slice = unsafe { std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize) };
    let res = slice.to_vec();
    unsafe {
        LocalFree(out_blob.pbData as HLOCAL);
    }
    Ok(res)
}

pub fn init_master_key(custom_root: Option<&Path>) -> Result<[u8; 32], String> {
    let (_, config_dir, _, _) = ensure_vault_directories(custom_root)?;
    let key_file = config_dir.join("master.dpapi");
    if key_file.exists() {
        let sealed = fs::read(&key_file).map_err(|e| e.to_string())?;
        let unsealed = unprotect_with_dpapi(&sealed)?;
        if unsealed.len() != 32 {
            return Err("SECURITY_INVALID_MASTER_KEY: Unsealed key has invalid length".to_string());
        }
        let mut out = [0u8; 32];
        out.copy_from_slice(&unsealed);
        Ok(out)
    } else {
        let mut key = [0u8; 32];
        rand::thread_rng().fill_bytes(&mut key);
        let sealed = protect_with_dpapi(&key)?;
        fs::write(&key_file, sealed).map_err(|e| e.to_string())?;
        Ok(key)
    }
}

/// Format matches Node backend: [iv(12) | tag(16) | ciphertext]
pub fn encrypt_data(plaintext: &[u8], aad: &str, master_key: &[u8; 32]) -> Result<Vec<u8>, String> {
    let cipher = Aes256Gcm::new_from_slice(master_key).map_err(|e| e.to_string())?;
    let mut iv = [0u8; 12];
    rand::thread_rng().fill_bytes(&mut iv);
    let nonce = Nonce::from_slice(&iv);
    let ct_with_tag = cipher
        .encrypt(
            nonce,
            Payload {
                msg: plaintext,
                aad: aad.as_bytes(),
            },
        )
        .map_err(|e| format!("SECURITY_ENCRYPT_FAILED: {e}"))?;

    if ct_with_tag.len() < 16 {
        return Err("SECURITY_ENCRYPT_FAILED: short output".to_string());
    }
    let split = ct_with_tag.len() - 16;
    let ct = &ct_with_tag[..split];
    let tag = &ct_with_tag[split..];

    let mut out = Vec::with_capacity(12 + 16 + ct.len());
    out.extend_from_slice(&iv);
    out.extend_from_slice(tag);
    out.extend_from_slice(ct);
    Ok(out)
}

pub fn decrypt_data(envelope: &[u8], aad: &str, master_key: &[u8; 32]) -> Result<Vec<u8>, String> {
    if envelope.len() < 28 {
        return Err("SECURITY_DECRYPT_FAILED: Corrupted ciphertext envelope".to_string());
    }
    let iv = &envelope[..12];
    let tag = &envelope[12..28];
    let ct = &envelope[28..];

    let mut combined = Vec::with_capacity(ct.len() + 16);
    combined.extend_from_slice(ct);
    combined.extend_from_slice(tag);

    let cipher = Aes256Gcm::new_from_slice(master_key).map_err(|e| e.to_string())?;
    let nonce = Nonce::from_slice(iv);
    cipher
        .decrypt(
            nonce,
            Payload {
                msg: &combined,
                aad: aad.as_bytes(),
            },
        )
        .map_err(|_| "SECURITY_DECRYPT_FAILED: Authentication tag mismatch".to_string())
}

pub fn encrypt_to_base64(text: &str, aad: &str, master_key: &[u8; 32]) -> Result<String, String> {
    let env = encrypt_data(text.as_bytes(), aad, master_key)?;
    Ok(B64.encode(env))
}

pub fn decrypt_from_base64(b64: &str, aad: &str, master_key: &[u8; 32]) -> Result<String, String> {
    if b64.is_empty() {
        return Ok(String::new());
    }
    let raw = B64
        .decode(b64)
        .map_err(|e| format!("Invalid base64 envelope: {e}"))?;
    let plain = decrypt_data(&raw, aad, master_key)?;
    String::from_utf8(plain).map_err(|e| e.to_string())
}

pub fn hash_pin(pin: &str) -> Result<String, String> {
    let mut salt = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut salt);
    let params = Params::new(14, 8, 1, 32).map_err(|e| e.to_string())?;
    let mut derived = [0u8; 32];
    scrypt(pin.as_bytes(), &salt, &params, &mut derived).map_err(|e| e.to_string())?;
    Ok(format!("{}:{}", hex::encode(salt), hex::encode(derived)))
}

pub fn verify_pin(pin: &str, stored_hash: &str) -> bool {
    let Some((salt_hex, hash_hex)) = stored_hash.split_once(':') else {
        return false;
    };
    let Ok(salt) = hex::decode(salt_hex) else {
        return false;
    };
    let Ok(expected) = hex::decode(hash_hex) else {
        return false;
    };
    let Ok(params) = Params::new(14, 8, 1, 32) else {
        return false;
    };
    let mut actual = [0u8; 32];
    if scrypt(pin.as_bytes(), &salt, &params, &mut actual).is_err() {
        return false;
    }
    actual.len() == expected.len() && bool::from(actual.ct_eq(&expected))
}

pub fn get_process_memory_mb() -> u64 {
    unsafe {
        let mut pmc: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        pmc.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        if GetProcessMemoryInfo(GetCurrentProcess(), &mut pmc, pmc.cb) != 0 {
            (pmc.WorkingSetSize as u64) / (1024 * 1024)
        } else {
            24
        }
    }
}
