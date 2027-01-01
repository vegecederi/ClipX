//! Secrets in the operating system's credential store: the Secret Service on Linux and
//! the Credential Manager on Windows. There is no plain-text fallback: without a store,
//! saving fails.
//!
//! Every call blocks and may show the system's unlock prompt: keep them off the UI
//! thread. Errors never contain the secret.

use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SecretError {
    /// No credential store, or it stayed locked.
    Unavailable,
    Failed,
}

impl fmt::Display for SecretError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Unavailable => "the system credential store is not available",
            Self::Failed => "the system credential store refused the operation",
        })
    }
}

impl std::error::Error for SecretError {}

#[cfg(target_os = "linux")]
mod store {
    use super::SecretError;
    use futures_lite::future::block_on;

    async fn keyring() -> Result<oo7::Keyring, SecretError> {
        let keyring = oo7::Keyring::new()
            .await
            .map_err(|_| SecretError::Unavailable)?;
        keyring
            .unlock()
            .await
            .map_err(|_| SecretError::Unavailable)?;
        Ok(keyring)
    }

    fn attributes(account: &str) -> [(&str, &str); 2] {
        [("application", "ClipX"), ("account", account)]
    }

    pub fn set(account: &str, secret: &str) -> Result<(), SecretError> {
        block_on(async {
            keyring()
                .await?
                .create_item(
                    &format!("ClipX ({account})"),
                    &attributes(account),
                    secret,
                    true,
                )
                .await
                .map_err(|_| SecretError::Failed)
        })
    }

    pub fn get(account: &str) -> Result<Option<String>, SecretError> {
        block_on(async {
            let items = keyring()
                .await?
                .search_items(&attributes(account))
                .await
                .map_err(|_| SecretError::Failed)?;
            let Some(item) = items.first() else {
                return Ok(None);
            };
            item.unlock().await.map_err(|_| SecretError::Unavailable)?;
            let secret = item.secret().await.map_err(|_| SecretError::Failed)?;
            String::from_utf8(secret.as_bytes().to_vec())
                .map(Some)
                .map_err(|_| SecretError::Failed)
        })
    }

    pub fn delete(account: &str) -> Result<(), SecretError> {
        block_on(async {
            keyring()
                .await?
                .delete(&attributes(account))
                .await
                .map_err(|_| SecretError::Failed)
        })
    }
}

#[cfg(target_os = "windows")]
mod store {
    use super::SecretError;
    use windows_sys::Win32::{
        Foundation::{ERROR_NOT_FOUND, GetLastError},
        Security::Credentials::{
            CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree,
            CredReadW, CredWriteW,
        },
    };

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }

    fn target(account: &str) -> Vec<u16> {
        wide(&format!("ClipX/{account}"))
    }

    pub fn set(account: &str, secret: &str) -> Result<(), SecretError> {
        let mut target = target(account);
        let mut user = wide("ClipX");
        let mut blob = secret.as_bytes().to_vec();
        // SAFETY: CREDENTIALW is plain data, valid when zeroed.
        let mut credential: CREDENTIALW = unsafe { std::mem::zeroed() };
        credential.Type = CRED_TYPE_GENERIC;
        credential.TargetName = target.as_mut_ptr();
        credential.UserName = user.as_mut_ptr();
        credential.CredentialBlob = blob.as_mut_ptr();
        credential.CredentialBlobSize = blob.len().try_into().map_err(|_| SecretError::Failed)?;
        credential.Persist = CRED_PERSIST_LOCAL_MACHINE;
        // SAFETY: every pointer refers to a buffer that outlives the call.
        if unsafe { CredWriteW(&credential, 0) } == 0 {
            return Err(SecretError::Failed);
        }
        Ok(())
    }

    pub fn get(account: &str) -> Result<Option<String>, SecretError> {
        let target = target(account);
        let mut found: *mut CREDENTIALW = std::ptr::null_mut();
        // SAFETY: `target` is NUL-terminated and `found` receives the result.
        if unsafe { CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut found) } == 0 {
            // SAFETY: reads the calling thread's last error.
            return match unsafe { GetLastError() } {
                ERROR_NOT_FOUND => Ok(None),
                _ => Err(SecretError::Unavailable),
            };
        }
        // SAFETY: on success `found` is a credential with a blob of the stated size, and
        // it is freed exactly once, after the copy.
        let bytes = unsafe {
            let credential = &*found;
            let bytes = if credential.CredentialBlob.is_null() {
                Vec::new()
            } else {
                std::slice::from_raw_parts(
                    credential.CredentialBlob,
                    credential.CredentialBlobSize as usize,
                )
                .to_vec()
            };
            CredFree(found.cast());
            bytes
        };
        String::from_utf8(bytes)
            .map(Some)
            .map_err(|_| SecretError::Failed)
    }

    pub fn delete(account: &str) -> Result<(), SecretError> {
        let target = target(account);
        // SAFETY: `target` is NUL-terminated.
        if unsafe { CredDeleteW(target.as_ptr(), CRED_TYPE_GENERIC, 0) } == 0 {
            // SAFETY: reads the calling thread's last error.
            if unsafe { GetLastError() } != ERROR_NOT_FOUND {
                return Err(SecretError::Failed);
            }
        }
        Ok(())
    }
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
mod store {
    use super::SecretError;

    pub fn set(_: &str, _: &str) -> Result<(), SecretError> {
        Err(SecretError::Unavailable)
    }
    pub fn get(_: &str) -> Result<Option<String>, SecretError> {
        Err(SecretError::Unavailable)
    }
    pub fn delete(_: &str) -> Result<(), SecretError> {
        Err(SecretError::Unavailable)
    }
}

pub use store::{delete, get, set};
