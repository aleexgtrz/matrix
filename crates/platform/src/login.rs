//! Signing in with somebody else: the proof that it is us who asked, and what we are given instead of a password.
//! That is kept encrypted for this Windows account.
use crate::{util, web};
use serde_json::{json, Value};
use std::path::PathBuf;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Security::Cryptography::*;

/// Where permissions come from, and for which registration. The registration belongs to the user and is no secret.
#[derive(Clone, Debug)]
pub struct Desk {
    pub file: &'static str,
    pub token: &'static str,
    pub client: String,
}
impl Desk {
    fn kept(&self) -> PathBuf {
        util::data_dir().join(self.file)
    }
    pub fn forget(&self) {
        let _ = std::fs::remove_file(self.kept());
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Keys {
    pub access: String,
    pub refresh: String,
    pub until: i64,
    /// Whose they are, if that is known.
    pub who: String,
}
impl Keys {
    pub fn load(d: &Desk) -> Option<Keys> {
        let v: Value = serde_json::from_slice(&crypt(&std::fs::read(d.kept()).ok()?, false)?).ok()?;
        // They are worth nothing with another registration. The first ones did not say which was theirs.
        if v["client"].as_str().is_some_and(|c| c != d.client) {
            return None;
        }
        Some(Keys { access: v["access"].as_str()?.into(), refresh: v["refresh"].as_str()?.into(), until: v["until"].as_i64()?, who: v["who"].as_str().unwrap_or_default().into() })
    }
    pub fn save(&self, d: &Desk) {
        let v = json!({"client": d.client, "access": self.access, "refresh": self.refresh, "until": self.until, "who": self.who}).to_string();
        if let Some(b) = crypt(v.as_bytes(), true) {
            let _ = std::fs::write(d.kept(), b);
        }
    }
    /// An answer may leave out what has not changed.
    fn read(answer: &str, now: i64, old: Option<&Keys>) -> Option<Keys> {
        let v: Value = serde_json::from_str(answer).ok()?;
        let refresh = v["refresh_token"].as_str().or(old.map(|o| o.refresh.as_str()))?;
        Some(Keys { access: v["access_token"].as_str()?.into(), refresh: refresh.into(), until: now + v["expires_in"].as_i64()?, who: old.map_or(String::new(), |o| o.who.clone()) })
    }
    /// `None` if they say no; an error if they could not be asked.
    fn ask(d: &Desk, form: &str, old: Option<&Keys>) -> Result<Option<Keys>> {
        match web::post(d.token, &format!("client_id={}&{form}", d.client)) {
            Ok(b) => {
                let k = Keys::read(&b, util::now(), old);
                if let Some(k) = &k {
                    k.save(d);
                }
                Ok(k)
            }
            Err(e) if web::refused(&e) => Ok(None),
            Err(e) => Err(e),
        }
    }
    /// `code` has to be as it may stand in a form.
    pub fn first(d: &Desk, code: &str, proof: &str, back: &str) -> Result<Option<Keys>> {
        Keys::ask(d, &format!("grant_type=authorization_code&code={code}&code_verifier={proof}&redirect_uri={}", smooth_core::search::encode(back)), None)
    }
    pub fn renew(&self, d: &Desk) -> Result<Option<Keys>> {
        Keys::ask(d, &format!("grant_type=refresh_token&refresh_token={}", smooth_core::search::encode(&self.refresh)), Some(self))
    }
}

/// Something nobody can guess, and what may be shown of it beforehand.
pub fn proof() -> Option<(String, String)> {
    let mut b = [0u8; 48];
    unsafe { BCryptGenRandom(None, &mut b, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.ok().ok()?;
    let proof = letters(&b);
    let shown = letters(&sum(proof.as_bytes())?);
    Some((proof, shown))
}
/// Letters for bytes, as they may stand in an address.
fn letters(b: &[u8]) -> String {
    const ALL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for c in b.chunks(3) {
        let v = (0..3).fold(0u32, |v, i| v << 8 | *c.get(i).unwrap_or(&0) as u32);
        (0..=c.len()).for_each(|i| out.push(ALL[(v >> (18 - 6 * i) & 63) as usize] as char));
    }
    out
}
fn sum(b: &[u8]) -> Option<[u8; 32]> {
    let mut sum = [0u8; 32];
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, b, &mut sum) }.is_ok().then_some(sum)
}
fn crypt(b: &[u8], lock: bool) -> Option<Vec<u8>> {
    let from = CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as _ };
    let mut to = CRYPT_INTEGER_BLOB::default();
    unsafe {
        if lock {
            CryptProtectData(&from, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to).ok()?;
        } else {
            CryptUnprotectData(&from, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to).ok()?;
        }
        let out = std::slice::from_raw_parts(to.pbData, to.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(to.pbData as _)));
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_proof_is_written_as_others_read_it() {
        // The example of RFC 7636.
        assert_eq!(letters(&sum(b"dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk").unwrap()), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
        let (a, b) = (proof().unwrap(), proof().unwrap());
        assert_eq!((a.0.len(), a.1.len()), (64, 43));
        assert_ne!(a.0, b.0);
    }
    #[test]
    fn what_is_kept_cannot_be_read_as_it_is() {
        let b = crypt(b"secret", true).unwrap();
        assert!(!b.windows(6).any(|w| w == b"secret"));
        assert_eq!(crypt(&b, false).unwrap(), b"secret");
    }
    #[test]
    fn what_an_answer_leaves_out_stays() {
        let k = Keys::read(r#"{"access_token":"a","refresh_token":"b","expires_in":10}"#, 5, None).unwrap();
        assert_eq!(k, Keys { access: "a".into(), refresh: "b".into(), until: 15, who: String::new() });
        let old = Keys { who: "Ada".into(), ..k };
        let new = Keys::read(r#"{"access_token":"c","expires_in":10}"#, 50, Some(&old)).unwrap();
        assert_eq!(new, Keys { access: "c".into(), refresh: "b".into(), until: 60, who: "Ada".into() });
        assert!(Keys::read(r#"{"access_token":"c","expires_in":10}"#, 50, None).is_none());
    }
}
