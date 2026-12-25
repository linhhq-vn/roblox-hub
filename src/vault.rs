//! Mã hóa file sao lưu bằng mật khẩu: Argon2id sinh khóa, AES-256-GCM mã hóa.
//! Không dính gì tới Windows nên kiểm thử được ở mọi máy.
//!
//! Định dạng: "RHBK" · phiên bản (1) · m, t, p (u32 LE) · salt 16 · nonce 12 · dữ liệu mã hóa + tag.
//! Toàn bộ phần đầu được xác thực cùng dữ liệu, sửa một byte là không mở được.

use argon2::{Algorithm, Argon2, Params, Version};
use ring::aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey};
use ring::rand::{SecureRandom, SystemRandom};

pub const MIN_PASSWORD: usize = 10;
const MAGIC: &[u8; 5] = b"RHBK\x01";
const HEADER: usize = 5 + 12 + 16 + 12;
const MEMORY_KIB: u32 = 64 * 1024;
const PASSES: u32 = 3;
const LANES: u32 = 1;

fn key(password: &str, salt: &[u8], m: u32, t: u32, p: u32) -> Option<LessSafeKey> {
    let params = Params::new(m, t, p, Some(32)).ok()?;
    let mut out = [0u8; 32];
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(password.as_bytes(), salt, &mut out)
        .ok()?;
    Some(LessSafeKey::new(UnboundKey::new(&AES_256_GCM, &out).ok()?))
}

pub fn seal(password: &str, plain: &[u8]) -> Option<Vec<u8>> {
    if password.chars().count() < MIN_PASSWORD {
        return None;
    }
    let random = SystemRandom::new();
    let (mut salt, mut nonce) = ([0u8; 16], [0u8; 12]);
    random.fill(&mut salt).ok()?;
    random.fill(&mut nonce).ok()?;
    let mut out = MAGIC.to_vec();
    for n in [MEMORY_KIB, PASSES, LANES] {
        out.extend_from_slice(&n.to_le_bytes());
    }
    out.extend_from_slice(&salt);
    out.extend_from_slice(&nonce);
    let mut data = plain.to_vec();
    key(password, &salt, MEMORY_KIB, PASSES, LANES)?
        .seal_in_place_append_tag(Nonce::assume_unique_for_key(nonce), Aad::from(&out), &mut data)
        .ok()?;
    out.append(&mut data);
    Some(out)
}

pub fn open(password: &str, file: &[u8]) -> Result<Vec<u8>, &'static str> {
    const BAD: &str = "Không phải file sao lưu của Roblox Hub, hoặc file đã hỏng";
    if file.len() < HEADER + 16 || !file.starts_with(MAGIC) {
        return Err(BAD);
    }
    let number = |at: usize| u32::from_le_bytes([file[at], file[at + 1], file[at + 2], file[at + 3]]);
    let (m, t, p) = (number(5), number(9), number(13));
    // Chặn file giả bắt máy dùng hàng GB RAM hoặc chạy hàng giờ.
    if m > 256 * 1024 || t > 10 || p > 4 {
        return Err(BAD);
    }
    let key = key(password, &file[17..33], m, t, p).ok_or(BAD)?;
    let mut nonce = [0u8; 12];
    nonce.copy_from_slice(&file[33..HEADER]);
    let mut data = file[HEADER..].to_vec();
    let n = key
        .open_in_place(Nonce::assume_unique_for_key(nonce), Aad::from(&file[..HEADER]), &mut data)
        .map_err(|_| "Sai mật khẩu, hoặc file đã bị sửa")?
        .len();
    data.truncate(n);
    Ok(data)
}

#[test]
fn round_trip_and_tamper() {
    let file = seal("mật khẩu đủ dài", b"cookie bi mat").unwrap();
    assert!(!file.windows(6).any(|w| w == b"cookie"));
    assert_eq!(open("mật khẩu đủ dài", &file).unwrap(), b"cookie bi mat");
    assert!(open("mật khẩu khác hẳn", &file).is_err());
    for at in [6, 20, 35, file.len() - 1] {
        let mut bad = file.clone();
        bad[at] ^= 1;
        assert!(open("mật khẩu đủ dài", &bad).is_err(), "byte {at}");
    }
    assert!(open("mật khẩu đủ dài", &file[..30]).is_err());
    assert!(seal("ngắn", b"x").is_none());
}
