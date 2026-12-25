//! Roblox Hub account profiles. Authentication stays inside isolated WebView2 profiles.
use serde_json::{Value, json};
use std::{
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};
use windows::Win32::Foundation::{HLOCAL, LocalFree};
use windows::Win32::Security::Cryptography::{
    CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
};

#[derive(Clone)]
pub struct ProfileAccount {
    pub display_name: String,
    pub profile_key: String,
    pub user_id: u64,
    pub avatar_url: Option<String>,
    pub updated_at: u64,
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn root() -> Result<PathBuf, String> {
    let local = std::env::var_os("LOCALAPPDATA")
        .ok_or_else(|| "Windows LOCALAPPDATA is unavailable.".to_string())?;
    Ok(PathBuf::from(local).join("RobloxHub"))
}
fn vault_path() -> Result<PathBuf, String> {
    Ok(root()?.join("profiles.dat"))
}
pub fn user_data_dir(profile_key: &str) -> Result<PathBuf, String> {
    if profile_key.is_empty()
        || !profile_key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-')
    {
        return Err("Invalid account profile key.".into());
    }
    Ok(root()?.join("WebProfiles").join(profile_key))
}
pub fn new_profile_key() -> String {
    let ticks = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    format!("p{:x}-{:x}", ticks, std::process::id())
}
fn protect(data: &[u8]) -> Result<Vec<u8>, String> {
    let input = CRYPT_INTEGER_BLOB {
        cbData: data.len() as u32,
        pbData: data.as_ptr() as *mut u8,
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    unsafe {
        CryptProtectData(
            &input,
            windows::core::PCWSTR::null(),
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
        .map_err(|e| format!("Windows DPAPI encryption failed: {e}"))?;
        if output.pbData.is_null() || output.cbData == 0 {
            return Err("DPAPI returned empty data.".into());
        }
        let bytes = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        let _ = LocalFree(HLOCAL(output.pbData as *mut core::ffi::c_void));
        Ok(bytes)
    }
}
fn unprotect(data: &[u8]) -> Result<Vec<u8>, String> {
    let input = CRYPT_INTEGER_BLOB {
        cbData: data.len() as u32,
        pbData: data.as_ptr() as *mut u8,
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    unsafe {
        CryptUnprotectData(
            &input,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
        .map_err(|_| "Cannot decrypt the Hub account list with this Windows user.".to_string())?;
        if output.pbData.is_null() || output.cbData == 0 {
            return Err("DPAPI returned empty data.".into());
        }
        let bytes = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        let _ = LocalFree(HLOCAL(output.pbData as *mut core::ffi::c_void));
        Ok(bytes)
    }
}
pub fn load_accounts() -> Result<Vec<ProfileAccount>, String> {
    let path = vault_path()?;
    if !path.exists() {
        return Ok(Vec::new());
    }
    let encrypted = fs::read(path).map_err(|e| format!("Cannot read Hub account list: {e}"))?;
    let mut plain = unprotect(&encrypted)?;
    let parsed: Result<Value, _> = serde_json::from_slice(&plain);
    plain.fill(0);
    let value = parsed.map_err(|e| format!("Invalid Hub account list: {e}"))?;
    let rows = value
        .get("accounts")
        .and_then(Value::as_array)
        .ok_or_else(|| "Hub account list is missing its accounts array.".to_string())?;
    let mut accounts = Vec::new();
    for row in rows {
        if let (Some(display_name), Some(profile_key), Some(user_id)) = (
            row.get("display_name").and_then(Value::as_str),
            row.get("profile_key").and_then(Value::as_str),
            row.get("user_id").and_then(Value::as_u64),
        ) {
            if !display_name.trim().is_empty()
                && !profile_key.is_empty()
                && profile_key
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-')
            {
                accounts.push(ProfileAccount {
                    display_name: display_name.to_string(),
                    profile_key: profile_key.to_string(),
                    user_id,
                    avatar_url: row
                        .get("avatar_url")
                        .and_then(Value::as_str)
                        .map(str::to_string),
                    updated_at: row.get("updated_at").and_then(Value::as_u64).unwrap_or(0),
                });
            }
        }
    }
    Ok(accounts)
}
fn save_accounts(accounts: &[ProfileAccount]) -> Result<(), String> {
    let rows: Vec<Value> = accounts
        .iter()
        .map(|a| {
            json!({
                "display_name": a.display_name, "profile_key": a.profile_key, "user_id": a.user_id,
                "avatar_url": a.avatar_url, "updated_at": a.updated_at
            })
        })
        .collect();
    let mut plain = serde_json::to_vec(&json!({"version": 2, "accounts": rows}))
        .map_err(|e| format!("Cannot serialize Hub accounts: {e}"))?;
    let encrypted = protect(&plain);
    plain.fill(0);
    let encrypted = encrypted?;
    let path = vault_path()?;
    fs::create_dir_all(path.parent().ok_or("Invalid Hub vault path")?)
        .map_err(|e| format!("Cannot create Hub data folder: {e}"))?;
    let temp = path.with_extension("dat.tmp");
    fs::write(&temp, encrypted).map_err(|e| format!("Cannot write Hub account list: {e}"))?;
    fs::rename(&temp, &path)
        .or_else(|_| {
            fs::copy(&temp, &path)?;
            fs::remove_file(&temp)
        })
        .map_err(|e| format!("Cannot finish saving Hub accounts: {e}"))?;
    Ok(())
}
pub fn save_account(
    profile_key: &str,
    display_name: &str,
    user_id: u64,
    avatar_url: Option<&str>,
) -> Result<(), String> {
    let _ = user_data_dir(profile_key)?;
    if display_name.trim().is_empty() || display_name.len() > 64 {
        return Err("Roblox returned an invalid account name.".into());
    }
    let avatar_url = avatar_url
        .filter(|url| url.starts_with("https://"))
        .map(str::to_string);
    let mut accounts = load_accounts()?;
    if let Some(existing) = accounts
        .iter_mut()
        .find(|a| a.profile_key == profile_key || a.user_id == user_id)
    {
        existing.profile_key = profile_key.to_string();
        existing.display_name = display_name.to_string();
        existing.user_id = user_id;
        existing.avatar_url = avatar_url;
        existing.updated_at = now_unix();
    } else {
        accounts.push(ProfileAccount {
            display_name: display_name.to_string(),
            profile_key: profile_key.to_string(),
            user_id,
            avatar_url,
            updated_at: now_unix(),
        });
    }
    save_accounts(&accounts)
}
pub fn rename_account(index: usize, display_name: &str) -> Result<(), String> {
    let name = display_name.trim();
    if name.is_empty() || name.len() > 64 {
        return Err("Account label must contain 1-64 characters.".into());
    }
    let mut accounts = load_accounts()?;
    let account = accounts
        .get_mut(index)
        .ok_or("Selected account no longer exists.")?;
    account.display_name = name.to_string();
    account.updated_at = now_unix();
    save_accounts(&accounts)
}
pub fn delete_account(index: usize) -> Result<ProfileAccount, String> {
    let mut accounts = load_accounts()?;
    if index >= accounts.len() {
        return Err("Selected account no longer exists.".into());
    }
    let removed = accounts.remove(index);
    save_accounts(&accounts)?;
    Ok(removed)
}
#[cfg(test)]
mod tests {
    use super::{protect, unprotect};
    #[test]
    fn dpapi_round_trip_for_profile_metadata() {
        let source = br#"{"display_name":"Example","profile_key":"p123-456","user_id":123456}"#;
        let encrypted = protect(source).expect("DPAPI should encrypt metadata");
        assert_ne!(encrypted, source);
        let decrypted = unprotect(&encrypted).expect("DPAPI should decrypt metadata");
        assert_eq!(decrypted, source);
    }
}
