//! Тихе оновлення з GitHub: перевіряє останній реліз, качає новий exe поруч зі старим, звіряє SHA-256 і міняє файли місцями.
//! Нова версія починає працювати з наступного запуску; гру, що йде, це не перериває.
use std::{fs, path::Path, ptr::{null, null_mut}, time::Duration};
use windows_sys::Win32::{Networking::WinHttp::*, Security::Cryptography::*};

const REPO: &str = "Niko-l/ChibiDesktopDDLC";
const FILE: &str = "ChibiSnow.exe";
const MAX: usize = 30 << 20;
type Ver = [u32; 3];

struct H(*mut core::ffi::c_void);
impl Drop for H { fn drop(&mut self) { if !self.0.is_null() { unsafe { WinHttpCloseHandle(self.0); } } } }
fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() }

/// GET через HTTPS системними засобами Windows (проксі й сертифікати теж системні).
fn get(host: &str, path: &str) -> Option<Vec<u8>> {
    unsafe {
        let s = H(WinHttpOpen(wide("ChibiSnow").as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, null(), null(), 0));
        if s.0.is_null() { return None; }
        WinHttpSetTimeouts(s.0, 15000, 15000, 15000, 30000);
        let c = H(WinHttpConnect(s.0, wide(host).as_ptr(), 443, 0));
        if c.0.is_null() { return None; }
        let r = H(WinHttpOpenRequest(c.0, wide("GET").as_ptr(), wide(path).as_ptr(), null(), null(), null(), WINHTTP_FLAG_SECURE));
        if r.0.is_null() || WinHttpSendRequest(r.0, null(), 0, null(), 0, 0, 0) == 0 || WinHttpReceiveResponse(r.0, null_mut()) == 0 { return None; }
        let (mut code, mut n) = (0u32, 4u32);
        WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, null(), &mut code as *mut _ as _, &mut n, null_mut());
        if code != 200 { return None; }
        let (mut out, mut buf) = (Vec::new(), vec![0u8; 65536]);
        loop {
            let mut got = 0u32;
            if WinHttpReadData(r.0, buf.as_mut_ptr() as _, buf.len() as u32, &mut got) == 0 { return None; }
            if got == 0 { return Some(out); }
            out.extend_from_slice(&buf[..got as usize]);
            if out.len() > MAX { return None; }
        }
    }
}

fn sha256(d: &[u8]) -> Option<String> {
    let mut h = [0u8; 32];
    let e = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, null(), 0, d.as_ptr(), d.len() as u32, h.as_mut_ptr(), 32) };
    (e == 0).then(|| h.iter().map(|b| format!("{b:02x}")).collect())
}

/// Лише «v1.2.3»: тег потрапляє в адресу, тому нічого іншого не приймаємо.
fn version(s: &str) -> Option<Ver> {
    let mut v = [0; 3];
    let mut it = s.strip_prefix('v')?.split('.');
    for x in &mut v { let t = it.next()?; if t.is_empty() || !t.bytes().all(|b| b.is_ascii_digit()) { return None; } *x = t.parse().ok()?; }
    it.next().is_none().then_some(v)
}

/// Рядкове поле JSON після позиції. У текстах лапки екрановано, тому збігу всередині опису релізу не буде.
fn field<'a>(s: &'a str, key: &str) -> Option<(&'a str, &'a str)> {
    let k = format!("\"{key}\":");
    let t = s[s.find(&k)? + k.len()..].trim_start().strip_prefix('"')?;
    t.split_once('"')
}
/// Версія й SHA-256 файлу гри з відповіді GitHub.
fn latest(json: &str) -> Option<(Ver, String)> {
    let ver = version(field(json, "tag_name")?.0)?;
    let mut s = &json[json.find("\"assets\":")?..];
    loop {
        let (name, rest) = field(s, "name")?;
        s = rest;
        if name != FILE { continue; }
        let sum = field(s, "digest")?.0.strip_prefix("sha256:")?;
        return (sum.len() == 64).then(|| (ver, sum.to_lowercase()));
    }
}

/// Ставить новий файл на місце старого. Запущений exe можна перейменувати, але не перезаписати.
fn swap(exe: &Path, data: &[u8]) -> Option<()> {
    let (new, old) = (exe.with_extension("new"), exe.with_extension("old"));
    if fs::write(&new, data).is_err() { let _ = fs::remove_file(&new); return None; }
    let _ = fs::remove_file(&old);
    if fs::rename(exe, &old).is_err() { let _ = fs::remove_file(&new); return None; }
    if fs::rename(&new, exe).is_err() { let _ = fs::rename(&old, exe); let _ = fs::remove_file(&new); return None; }
    Some(())
}

/// None: не вдалося (спробуємо ще); Some(true): оновлено; Some(false): версія вже остання.
fn check(exe: &Path, now: Ver) -> Option<bool> {
    let json = String::from_utf8(get("api.github.com", &format!("/repos/{REPO}/releases/latest"))?).ok()?;
    let (ver, sum) = latest(&json)?;
    if ver <= now { return Some(false); }
    let data = get("github.com", &format!("/{REPO}/releases/download/v{}.{}.{}/{FILE}", ver[0], ver[1], ver[2]))?;
    if !data.starts_with(b"MZ") || sha256(&data)? != sum { return None; }
    swap(exe, &data).map(|_| true)
}

/// Прибирає попередню версію й, якщо дозволено, перевіряє оновлення у фоні.
pub fn start(on: bool) {
    let Ok(exe) = std::env::current_exe() else { return };
    let Some(now) = version(concat!("v", env!("CARGO_PKG_VERSION"))) else { return };
    std::thread::spawn(move || {
        let _ = fs::remove_file(exe.with_extension("old"));
        if !on { return; }
        // Після ввімкнення комп'ютера мережа може з'явитися не одразу.
        for wait in [3, 60, 600] {
            std::thread::sleep(Duration::from_secs(wait));
            if check(&exe, now).is_some() { return; }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_release() {
        let sum = "b8".repeat(32);
        let j = format!(r#"{{"tag_name":"v2.10.0","name":"x","body":"\"tag_name\":\"v9.9.9\"","assets":[{{"name":"a.zip","digest":"sha256:00"}},{{"name": "ChibiSnow.exe","uploader":{{"login":"u"}},"digest": "sha256:{sum}"}}]}}"#);
        assert_eq!(latest(&j), Some(([2, 10, 0], sum.clone())));
        assert!(version("v2.10.0") > version("v2.9.9"));
        assert!(["2.1.0", "v2.1", "v2.1.0-beta", "v2.1.0/../x", "v+2.1.0", "v1.2.3.4"].iter().all(|s| version(s).is_none()));
        assert_eq!(latest(&j.replace("ChibiSnow.exe", "Other.exe")), None);
        assert_eq!(latest(&j.replace(&sum, "12")), None);
        assert_eq!(latest(r#"{"message":"API rate limit exceeded"}"#), None);
        assert_eq!(sha256(b"abc").unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
    #[test]
    fn swaps_files() {
        let d = std::env::temp_dir().join(format!("chibisnow_test_{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        let exe = d.join("Гра.exe");
        fs::write(&exe, "old").unwrap();
        for v in ["one", "two"] { swap(&exe, v.as_bytes()).unwrap(); assert_eq!(fs::read_to_string(&exe).unwrap(), v); }
        assert_eq!(fs::read_to_string(d.join("Гра.old")).unwrap(), "one");
        assert!(!d.join("Гра.new").exists());
        assert!(swap(&d.join("нема").join("x.exe"), b"1").is_none());
        fs::remove_dir_all(&d).unwrap();
    }
}
