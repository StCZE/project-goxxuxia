//! SHA-256 a podpisy ECDSA P-256. Počítá je kryptografická knihovna Windows (CNG), ne vlastní kód.

pub fn to_hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}
pub fn from_hex(s: &str) -> Option<Vec<u8>> {
    let b = s.as_bytes();
    if b.len() % 2 != 0 || !b.iter().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    b.chunks(2).map(|c| u8::from_str_radix(std::str::from_utf8(c).ok()?, 16).ok()).collect()
}

/// Dvojice klíčů. Bajty: veřejná část X a Y, za nimi soukromá část.
pub struct Key([u8; 96]);

impl Key {
    pub fn from_text(s: &str) -> Option<Key> {
        let k = Key(from_hex(s.trim())?.try_into().ok()?);
        // Klíč se zkusí na skutečném podpisu, poškozený soubor se tak pozná hned.
        let probe = b"zkouska klice";
        (verify(&k.public(), probe, &k.sign(probe))).then_some(k)
    }
    pub fn text(&self) -> String {
        to_hex(&self.0)
    }
    /// Veřejná část, kterou má v sobě hra.
    pub fn public(&self) -> String {
        to_hex(&self.0[..64])
    }
}

#[cfg(windows)]
mod cng {
    use super::*;
    use windows::Win32::Security::Cryptography::*;

    struct Handle(BCRYPT_KEY_HANDLE);
    impl Drop for Handle {
        fn drop(&mut self) {
            // SAFETY: klíč vytvořila knihovna a zavírá se právě jednou.
            let _ = unsafe { BCryptDestroyKey(self.0) };
        }
    }
    fn blob(magic: u32, body: &[u8]) -> Vec<u8> {
        [&magic.to_le_bytes()[..], &32u32.to_le_bytes()[..], body].concat()
    }
    fn import(private: bool, body: &[u8]) -> Option<Handle> {
        let (kind, magic) = if private { (BCRYPT_ECCPRIVATE_BLOB, BCRYPT_ECDSA_PRIVATE_P256_MAGIC) } else { (BCRYPT_ECCPUBLIC_BLOB, BCRYPT_ECDSA_PUBLIC_P256_MAGIC) };
        let mut h = BCRYPT_KEY_HANDLE::default();
        // SAFETY: předává se platná paměť, délku si vazba bere z ní.
        unsafe { BCryptImportKeyPair(BCRYPT_ECDSA_P256_ALG_HANDLE, None, kind, &mut h, &blob(magic, body), 0) }.is_ok().then_some(Handle(h))
    }

    pub fn sha256(data: &[u8]) -> [u8; 32] {
        let mut out = [0u8; 32];
        // SAFETY: výstup má délku otisku SHA-256.
        let r = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, data, &mut out) };
        assert!(r.is_ok(), "SHA-256 ve Windows selhalo");
        out
    }

    pub fn verify(public: &str, data: &[u8], sig: &[u8]) -> bool {
        let Some(body) = from_hex(public.trim()).filter(|b| b.len() == 64) else { return false };
        if sig.len() != 64 {
            return false;
        }
        let Some(k) = import(false, &body) else { return false };
        // SAFETY: klíč žije do konce funkce.
        unsafe { BCryptVerifySignature(k.0, None, &sha256(data), sig, BCRYPT_FLAGS(0)) }.is_ok()
    }

    impl Key {
        pub fn generate() -> Key {
            let mut h = BCRYPT_KEY_HANDLE::default();
            let mut out = [0u8; 104];
            let mut n = 0;
            // SAFETY: klíč se zavře přes Handle, výstup má délku soukromého klíče P-256 s hlavičkou.
            unsafe {
                assert!(BCryptGenerateKeyPair(BCRYPT_ECDSA_P256_ALG_HANDLE, &mut h, 256, 0).is_ok(), "klíč nejde vytvořit");
                let h = Handle(h);
                assert!(BCryptFinalizeKeyPair(h.0, 0).is_ok(), "klíč nejde vytvořit");
                assert!(BCryptExportKey(h.0, None, BCRYPT_ECCPRIVATE_BLOB, Some(&mut out), &mut n, 0).is_ok() && n == 104, "klíč nejde uložit");
            }
            Key(out[8..].try_into().unwrap())
        }
        pub fn sign(&self, data: &[u8]) -> Vec<u8> {
            let Some(k) = import(true, &self.0) else { return vec![] };
            let mut out = vec![0u8; 64];
            let mut n = 0;
            // SAFETY: podpis P-256 má 64 bajtů.
            let r = unsafe { BCryptSignHash(k.0, None, &sha256(data), Some(&mut out), &mut n, BCRYPT_FLAGS(0)) };
            if r.is_ok() { out } else { vec![] }
        }
    }
}
#[cfg(windows)]
pub use cng::{sha256, verify};

/// Jinde než na Windows se hra sama neaktualizuje, takže nic neprojde.
#[cfg(not(windows))]
mod none {
    use super::*;
    pub fn sha256(_: &[u8]) -> [u8; 32] {
        [0; 32]
    }
    pub fn verify(_: &str, _: &[u8], _: &[u8]) -> bool {
        false
    }
    impl Key {
        pub fn generate() -> Key {
            unimplemented!("podepisuje se jen na Windows")
        }
        pub fn sign(&self, _: &[u8]) -> Vec<u8> {
            vec![]
        }
    }
}
#[cfg(not(windows))]
pub use none::{sha256, verify};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_vectors() {
        assert_eq!(to_hex(&sha256(b"abc")), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(to_hex(&sha256(b"")), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        // RFC 6979, příloha A.2.5: P-256, SHA-256, zpráva „sample“.
        let public = "60fed4ba255a9d31c961eb74c6356d68c049b8923b61fa6ce669622e60f29fb67903fe1008b8bc99a41ae9e95628bc64f2f1b20c2d7e9f5177a3c294d4462299";
        let sig = from_hex("efd48b2aacb6a8fd1140dd9cd45e81d69d2c877b56aaf991c34d0ea84eaf3716f7cb1c942d657c41d436c7a1b6e29f65f3e900dbb9aff4064dc4ab2f843acda8").unwrap();
        assert!(verify(public, b"sample", &sig));
        assert!(!verify(public, b"Sample", &sig));
    }

    #[test]
    fn keys_survive_saving() {
        let k = Key::generate();
        let back = Key::from_text(&format!("{}\r\n", k.text())).unwrap();
        assert!(verify(&k.public(), b"data", &back.sign(b"data")));
        let mut bad = k.text().into_bytes();
        bad[5] = if bad[5] == b'0' { b'1' } else { b'0' };
        assert!(Key::from_text(std::str::from_utf8(&bad).unwrap()).is_none(), "poškozený klíč");
        assert!(Key::from_text("abc").is_none() && from_hex("0g").is_none() && from_hex("+1").is_none());
    }
}
