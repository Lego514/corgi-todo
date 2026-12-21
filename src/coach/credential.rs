//! Application-owned generic credential, separate from the optional user environment variable.
use std::{io, ptr};
use windows_sys::Win32::{Foundation::ERROR_NOT_FOUND, Security::Credentials::*};

pub const TARGET: &str = "CorgiTodo/LeetCoach/v1";
fn wide(name: &str) -> Vec<u16> {
    name.encode_utf16().chain(Some(0)).collect()
}
pub fn valid(key: &str) -> bool {
    key.len() == 47
        && key.starts_with("lcc_")
        && key[4..]
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}
pub fn read(name: &str) -> io::Result<Option<String>> {
    let mut record = ptr::null_mut();
    // SAFETY: Windows allocates the credential and its blob as one block. Copy before CredFree.
    unsafe {
        if CredReadW(wide(name).as_ptr(), CRED_TYPE_GENERIC, 0, &mut record) == 0 {
            let e = io::Error::last_os_error();
            return if e.raw_os_error() == Some(ERROR_NOT_FOUND as i32) {
                Ok(None)
            } else {
                Err(e)
            };
        }
        let r = &*record;
        let key = if r.CredentialBlobSize == 47 && !r.CredentialBlob.is_null() {
            let bytes = std::slice::from_raw_parts(r.CredentialBlob, 47);
            std::str::from_utf8(bytes)
                .ok()
                .filter(|v| valid(v))
                .map(str::to_owned)
        } else {
            None
        };
        CredFree(record.cast());
        key.map(Some)
            .ok_or_else(|| io::ErrorKind::InvalidData.into())
    }
}
pub fn save(name: &str, key: &str) -> io::Result<()> {
    if !valid(key) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let mut target = wide(name);
    let mut user = wide("LeetCoach");
    let record = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: target.as_mut_ptr(),
        UserName: user.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        CredentialBlobSize: key.len() as u32,
        CredentialBlob: key.as_ptr() as *mut u8,
        ..Default::default()
    };
    // SAFETY: all strings and the read-only byte buffer outlive the call.
    if unsafe { CredWriteW(&record, 0) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
pub fn forget(name: &str) -> io::Result<()> {
    // SAFETY: the null-terminated name remains alive for this call.
    if unsafe { CredDeleteW(wide(name).as_ptr(), CRED_TYPE_GENERIC, 0) } == 0 {
        let e = io::Error::last_os_error();
        if e.raw_os_error() != Some(ERROR_NOT_FOUND as i32) {
            return Err(e);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn isolated_windows_credential_round_trip() {
        let name = format!(
            "CorgiTodo/Test-{}-{}",
            std::process::id(),
            super::super::now_ms()
        );
        assert!(read(&name).unwrap().is_none());
        assert!(save(&name, "bad").is_err());
        let fake = format!("lcc_{}", "X".repeat(43));
        save(&name, &fake).unwrap();
        let restored = read(&name);
        forget(&name).unwrap();
        assert!(restored.unwrap().as_ref() == Some(&fake));
        assert!(read(&name).unwrap().is_none());
    }
}
