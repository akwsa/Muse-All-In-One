//! "Backup profil": chosen accounts with their Muse sign-in in one
//! password-locked file, for another computer or the Android app.
//!
//! The Muse sign-in is a handful of muse.ai cookies. Only those
//! travel: never cookies of Google, Facebook, or any other site.
//! Whoever has the file and its password can use the accounts, so
//! the file is always encrypted (Argon2id + AES-256-GCM, no
//! home-grown crypto) and the password is never stored.
//!
//! A file may come from someone else. Everything read from it is
//! checked here before either app uses it.

use base64::Engine;
use serde::{Deserialize, Serialize};
use url::Url;

pub const MAGIC: &str = "muse-all-in-one-accounts";
pub const MIN_PASSWORD: usize = 10;
/// About 8 KB per account, so this is far above any real file.
pub const MAX_BYTES: usize = 16 * 1024 * 1024;
const MAX_ACCOUNTS: usize = 1000;
const MAX_COOKIES: usize = 200;
/// The cookie that keeps an account signed in.
const SESSION_COOKIE: &str = "hatch_sess";
/// About this screen or advertising, not about the sign-in.
const LEFT_OUT: &[&str] = &["_fbp", "_fbc", "dpr", "wd", "layout_state"];

const NOT_OURS: &str =
    "Berkas itu bukan backup profil Muse-All-In-One, atau dibuat versi yang lebih baru.";
const BROKEN: &str = "Berkas backup profil ini rusak. Tidak ada yang berubah.";
const LOCKED: &str = "Berkas tidak bisa dibuka. Password salah atau berkasnya rusak.";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SameSite {
    None,
    Lax,
    Strict,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Cookie {
    pub name: String,
    pub value: String,
    /// "muse.ai" for that host only, ".muse.ai" for its subdomains too.
    pub domain: String,
    pub path: String,
    /// Unix seconds.
    pub expires: i64,
    pub secure: bool,
    pub http_only: bool,
    #[serde(default)]
    pub same_site: Option<SameSite>,
}

/// Values are sign-ins. They must not end up in a log or test output.
impl std::fmt::Debug for Cookie {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Cookie({} on {})", self.name, self.domain)
    }
}

impl Cookie {
    /// Belongs in the file: a muse.ai cookie that says something
    /// about the sign-in and is still good.
    pub fn is_wanted(&self, now: u64) -> bool {
        self.expires > now as i64 && self.is_valid() && !LEFT_OUT.contains(&self.name.as_str())
    }

    fn is_valid(&self) -> bool {
        let host = self.domain.strip_prefix('.').unwrap_or(&self.domain);
        let whole_domain = self.domain.starts_with('.');
        let host_ok = is_muse_host(host)
            && host.split('.').all(|label| {
                !label.is_empty()
                    && label
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            });
        let printable = |text: &str| text.bytes().all(|b| (0x20..0x7f).contains(&b) && b != b';');
        let name_ok = (1..=128).contains(&self.name.len())
            && self
                .name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b));
        let value_ok =
            self.value.len() <= 8192 && printable(&self.value) && self.value.trim() == self.value;
        let path_ok =
            self.path.starts_with('/') && self.path.len() <= 1024 && printable(&self.path);
        // The prefixes are promises a browser checks; one that does
        // not hold would be refused there without a word.
        let promise_ok = if self.name.starts_with("__Host-") {
            self.secure && !whole_domain && self.path == "/"
        } else {
            !self.name.starts_with("__Secure-") || self.secure
        };
        let same_site_ok = self.same_site != Some(SameSite::None) || self.secure;
        host_ok
            && name_ok
            && value_ok
            && path_ok
            && promise_ok
            && same_site_ok
            && (1..=253_402_300_799).contains(&self.expires)
    }

    /// Address and `Set-Cookie` text that put this cookie into a
    /// browser again.
    pub fn set_cookie(&self, now: u64) -> (String, String) {
        let host = self.domain.trim_start_matches('.');
        let mut text = format!(
            "{}={}; Path={}; Max-Age={}",
            self.name,
            self.value,
            self.path,
            self.expires.saturating_sub(now as i64).max(0)
        );
        // Without Domain it stays on this one host.
        if self.domain.starts_with('.') {
            text.push_str("; Domain=");
            text.push_str(host);
        }
        if self.secure {
            text.push_str("; Secure");
        }
        if self.http_only {
            text.push_str("; HttpOnly");
        }
        match self.same_site {
            Some(SameSite::None) => text.push_str("; SameSite=None"),
            Some(SameSite::Lax) => text.push_str("; SameSite=Lax"),
            Some(SameSite::Strict) => text.push_str("; SameSite=Strict"),
            None => {}
        }
        (format!("https://{host}{}", self.path), text)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Login {
    Ok,
    Expired,
    None,
}

/// By the date on the cookie only. Muse may have ended it earlier.
pub fn login_of(cookies: &[Cookie], now: u64) -> Login {
    match cookies
        .iter()
        .filter(|c| c.name == SESSION_COOKIE)
        .map(|c| c.expires)
        .max()
    {
        Some(expires) if expires > now as i64 => Login::Ok,
        Some(_) => Login::Expired,
        None => Login::None,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedAccount {
    pub name: String,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub color_index: Option<u8>,
    #[serde(default)]
    pub last_url: Option<String>,
    #[serde(default)]
    pub cookies: Vec<Cookie>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Payload {
    pub saved_at: u64,
    pub accounts: Vec<SavedAccount>,
}

/// What the user sees before choosing. No cookie leaves this module
/// for a screen.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub saved_at: u64,
    pub accounts: Vec<SummaryEntry>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SummaryEntry {
    pub index: usize,
    pub name: String,
    pub email: Option<String>,
    pub login: Login,
    pub exists: bool,
}

/// `here` = name and e-mail of the accounts this app already has.
pub fn summary(payload: &Payload, here: &[(&str, Option<&str>)], now: u64) -> Summary {
    let same = |a: &str, b: &str| a.to_lowercase() == b.to_lowercase();
    Summary {
        saved_at: payload.saved_at,
        accounts: payload
            .accounts
            .iter()
            .enumerate()
            .map(|(index, account)| SummaryEntry {
                index,
                name: account.name.clone(),
                email: account.email.clone(),
                login: login_of(&account.cookies, now),
                exists: here.iter().any(|(name, email)| {
                    same(name, &account.name)
                        || matches!((email, &account.email), (Some(a), Some(b)) if same(a, b))
                }),
            })
            .collect(),
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LockedFile {
    magic: String,
    version: u32,
    kdf: String,
    salt: String,
    nonce: String,
    ciphertext: String,
}

fn derive_key(password: &str, salt: &[u8]) -> Result<[u8; 32], String> {
    use argon2::{Algorithm, Argon2, Params, Version};
    // OWASP Argon2id parameters: 19 MiB, 2 iterations, 1 lane.
    let params = Params::new(19_456, 2, 1, Some(32)).map_err(|e| e.to_string())?;
    let mut key = [0u8; 32];
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(password.as_bytes(), salt, &mut key)
        .map_err(|e| e.to_string())?;
    Ok(key)
}

pub fn check_password(password: &str) -> Result<(), String> {
    if password.chars().count() < MIN_PASSWORD {
        return Err(format!(
            "Password berkas paling sedikit {MIN_PASSWORD} huruf atau angka."
        ));
    }
    Ok(())
}

pub fn lock(payload: &Payload, password: &str) -> Result<String, String> {
    use aes_gcm::aead::{Aead, KeyInit};
    check_password(password)?;
    let plaintext = serde_json::to_vec(payload).map_err(|e| e.to_string())?;
    let mut salt = [0u8; 16];
    rand::fill(&mut salt);
    let mut nonce = [0u8; 12];
    rand::fill(&mut nonce);
    let key = derive_key(password, &salt)?;
    let ciphertext = aes_gcm::Aes256Gcm::new_from_slice(&key)
        .map_err(|e| e.to_string())?
        .encrypt(aes_gcm::Nonce::from_slice(&nonce), plaintext.as_ref())
        .map_err(|_| "Berkas gagal dikunci. Coba lagi.".to_string())?;
    let b64 = base64::engine::general_purpose::STANDARD;
    serde_json::to_string_pretty(&LockedFile {
        magic: MAGIC.to_string(),
        version: 1,
        kdf: "argon2id".to_string(),
        salt: b64.encode(salt),
        nonce: b64.encode(nonce),
        ciphertext: b64.encode(ciphertext),
    })
    .map_err(|e| e.to_string())
}

/// Unlock and check a file. What does not pass is refused as a whole,
/// except cookies: one Muse no longer needs must not cost the account.
pub fn open(text: &str, password: &str) -> Result<Payload, String> {
    use aes_gcm::aead::{Aead, KeyInit};
    if text.len() > MAX_BYTES {
        return Err(NOT_OURS.to_string());
    }
    let file: LockedFile = serde_json::from_str(text).map_err(|_| NOT_OURS.to_string())?;
    if file.magic == "muse-all-in-one-backup" {
        return Err(
            "Ini berkas Cadangan aplikasi, bukan backup profil. Buka lewat Pengaturan, Cadangan di aplikasi laptop."
                .to_string(),
        );
    }
    if file.magic != MAGIC || file.version != 1 || file.kdf != "argon2id" {
        return Err(NOT_OURS.to_string());
    }
    let b64 = base64::engine::general_purpose::STANDARD;
    let decode = |part: &str| b64.decode(part).map_err(|_| BROKEN.to_string());
    let (salt, nonce, ciphertext) = (
        decode(&file.salt)?,
        decode(&file.nonce)?,
        decode(&file.ciphertext)?,
    );
    if nonce.len() != 12 || !(8..=64).contains(&salt.len()) {
        return Err(BROKEN.to_string());
    }
    let key = derive_key(password, &salt)?;
    let plaintext = aes_gcm::Aes256Gcm::new_from_slice(&key)
        .map_err(|e| e.to_string())?
        .decrypt(aes_gcm::Nonce::from_slice(&nonce), ciphertext.as_ref())
        .map_err(|_| LOCKED.to_string())?;
    let payload: Payload = serde_json::from_slice(&plaintext).map_err(|_| BROKEN.to_string())?;
    checked(payload)
}

fn checked(mut payload: Payload) -> Result<Payload, String> {
    if payload.accounts.is_empty() || payload.accounts.len() > MAX_ACCOUNTS {
        return Err(BROKEN.to_string());
    }
    for account in &mut payload.accounts {
        if account.cookies.len() > MAX_COOKIES {
            return Err(BROKEN.to_string());
        }
        account.name = crate::names::sanitize_name(&account.name, "Akun");
        account.email = account
            .email
            .take()
            .map(|email| email.trim().to_string())
            .filter(|email| crate::autofill::valid_email(email));
        account.last_url = account.last_url.take().filter(|url| is_muse_page(url));
        account.cookies.retain(Cookie::is_valid);
    }
    Ok(payload)
}

fn is_muse_host(host: &str) -> bool {
    host == "muse.ai" || host.ends_with(".muse.ai")
}

/// A page an account may start on.
pub fn is_muse_page(url: &str) -> bool {
    url.len() <= 2048
        && Url::parse(url).is_ok_and(|url| {
            url.scheme() == "https"
                && url.username().is_empty()
                && url.password().is_none()
                && url.port().is_none()
                && url.host_str().is_some_and(is_muse_host)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_800_000_000;
    const PASSWORD: &str = "kata sandi uji";

    fn cookie(name: &str, domain: &str) -> Cookie {
        Cookie {
            name: name.into(),
            value: "abc-123".into(),
            domain: domain.into(),
            path: "/".into(),
            expires: NOW as i64 + 1000,
            secure: true,
            http_only: true,
            same_site: Some(SameSite::Lax),
        }
    }

    fn account(name: &str, cookies: Vec<Cookie>) -> SavedAccount {
        SavedAccount {
            name: name.into(),
            email: Some("a@contoh.id".into()),
            color_index: Some(3),
            last_url: Some("https://muse.ai/thread/1".into()),
            cookies,
        }
    }

    fn payload(accounts: Vec<SavedAccount>) -> Payload {
        Payload {
            saved_at: NOW,
            accounts,
        }
    }

    #[test]
    fn survives_a_round_trip_and_hides_the_sign_in() {
        let before = payload(vec![
            account("Kerja", vec![cookie("hatch_sess", ".muse.ai")]),
            account("Riset", vec![]),
        ]);
        let text = lock(&before, PASSWORD).unwrap();
        assert!(!text.contains("abc-123") && !text.contains("Kerja"));
        assert_eq!(open(&text, PASSWORD).unwrap(), before);
        assert_eq!(open(&text, "kata sandi lain").unwrap_err(), LOCKED);
        // Two files of the same accounts share nothing.
        assert_ne!(lock(&before, PASSWORD).unwrap(), text);
        assert!(lock(&before, "pendek").is_err());
        assert!(!format!("{before:?}").contains("abc-123"));
    }

    #[test]
    fn a_changed_or_foreign_file_is_refused() {
        let text = lock(&payload(vec![account("Kerja", vec![])]), PASSWORD).unwrap();
        let mut file: serde_json::Value = serde_json::from_str(&text).unwrap();
        let ciphertext = file["ciphertext"].as_str().unwrap().to_string();
        let first = if ciphertext.starts_with('A') {
            "B"
        } else {
            "A"
        };
        file["ciphertext"] = format!("{first}{}", &ciphertext[1..]).into();
        assert_eq!(open(&file.to_string(), PASSWORD).unwrap_err(), LOCKED);
        file["magic"] = "muse-all-in-one-backup".into();
        assert!(open(&file.to_string(), PASSWORD)
            .unwrap_err()
            .contains("Cadangan"));
        for text in ["", "{}", "bukan json"] {
            assert_eq!(open(text, PASSWORD).unwrap_err(), NOT_OURS);
        }
    }

    #[test]
    fn nothing_unchecked_comes_out_of_a_file() {
        let mut hostile = account(
            "../../etc",
            vec![
                cookie("hatch_sess", ".muse.ai"),
                cookie("SID", ".google.com"),
                cookie("x", "evilmuse.ai"),
                cookie("x", "muse.ai.evil.com"),
                cookie("x", ".MUSE.AI"),
                cookie("a b", "muse.ai"),
                cookie("__Host-x", ".muse.ai"),
                Cookie {
                    value: "a; Domain=evil.com".into(),
                    ..cookie("x", "muse.ai")
                },
                Cookie {
                    value: "a\tb\n.google.com".into(),
                    ..cookie("x", "muse.ai")
                },
                Cookie {
                    path: "/\n".into(),
                    ..cookie("x", "muse.ai")
                },
            ],
        );
        hostile.email = Some("bukan email".into());
        hostile.last_url = Some("https://muse.ai@evil.com/".into());
        let clean = checked(payload(vec![hostile])).unwrap().accounts.remove(0);
        assert_eq!(clean.name, "etc");
        assert_eq!((clean.email, clean.last_url), (None, None));
        let names: Vec<_> = clean.cookies.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["hatch_sess"]);
        assert!(checked(payload(vec![])).is_err());
        assert!(checked(payload(vec![account("x", vec![]); MAX_ACCOUNTS + 1])).is_err());
    }

    #[test]
    fn login_follows_the_session_cookie() {
        let session = cookie("hatch_sess", ".muse.ai");
        assert_eq!(login_of(std::slice::from_ref(&session), NOW), Login::Ok);
        assert_eq!(login_of(&[session], NOW + 2000), Login::Expired);
        assert_eq!(login_of(&[cookie("datr", ".muse.ai")], NOW), Login::None);
        assert!(!cookie("layout_state", ".muse.ai").is_wanted(NOW));
        assert!(!cookie("datr", ".muse.ai").is_wanted(NOW + 2000));
        assert!(cookie("datr", ".muse.ai").is_wanted(NOW));
    }

    #[test]
    fn cookies_go_back_to_the_same_place() {
        assert_eq!(
            cookie("hatch_sess", ".muse.ai").set_cookie(NOW),
            (
                "https://muse.ai/".into(),
                "hatch_sess=abc-123; Path=/; Max-Age=1000; Domain=muse.ai; Secure; HttpOnly; SameSite=Lax".into()
            )
        );
        let (_, host_only) = cookie("__Host-hatch_one_tap", "muse.ai").set_cookie(NOW);
        assert!(!host_only.contains("Domain"), "{host_only}");
    }

    #[test]
    fn an_account_already_here_is_recognised() {
        let file = payload(vec![account("Kerja", vec![]), account("Lain", vec![])]);
        let exists = |here: &[(&str, Option<&str>)]| {
            summary(&file, here, NOW)
                .accounts
                .iter()
                .map(|a| a.exists)
                .collect::<Vec<_>>()
        };
        assert_eq!(exists(&[("kerja", None)]), [true, false]);
        assert_eq!(exists(&[("x", Some("A@contoh.id"))]), [true, true]);
        assert_eq!(exists(&[("x", None)]), [false, false]);
    }
}
