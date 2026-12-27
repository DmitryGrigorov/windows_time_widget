//! Signed stable releases. The running process continues until the user quits.
use ring::{digest, signature};
use std::io::Write;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const SERVER: &str = "https://5.35.125.244/windows-time-widget";
const PUBLIC_KEY: &str = "E829335E7926F5197A67503C5130C951AC7BB1842F59B1C177E3A381400C4FE9";
pub const RELEASES: &str = "https://github.com/DmitryGrigorov/windows_time_widget/releases";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    pub checking: bool,
    pub auto_install: bool,
    pub installed: String,
    pub latest: String,
    pub newer: bool,
    pub url: String,
    pub error: String,
}

/// Числа версии: «v2.0.0-alpha.3» → [2, 0, 0] (метка предварительного выпуска не учитывается).
fn parse(v: &str) -> Vec<u32> {
    v.trim()
        .trim_start_matches(['v', 'V'])
        .split(['-', '+'])
        .next()
        .unwrap_or("")
        .split('.')
        .map(|p| p.parse().unwrap_or(0))
        .collect()
}

pub fn is_newer(latest: &str, current: &str) -> bool {
    let (a, b) = (parse(latest), parse(current));
    for i in 0..a.len().max(b.len()) {
        let (x, y) = (a.get(i).copied().unwrap_or(0), b.get(i).copied().unwrap_or(0));
        if x != y {
            return x > y;
        }
    }
    false
}

#[derive(serde::Deserialize)]
struct Release {
    version: String,
    sha256: String,
    signature: String,
}

fn hex<const N: usize>(s: &str) -> Result<[u8; N], String> {
    if !s.is_ascii() || s.len() != 2 * N {
        return Err("invalid length".into());
    }
    let mut out = [0; N];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).map_err(|e| e.to_string())?;
    }
    Ok(out)
}

fn verify(json: &[u8], key: &[u8]) -> Result<Release, String> {
    let r: Release = serde_json::from_slice(json).map_err(|e| e.to_string())?;
    if r.version.split('.').count() != 3 || !r.version.split('.').all(|v| v.parse::<u32>().is_ok_and(|n| n.to_string() == v)) {
        return Err("invalid version".into());
    }
    hex::<32>(&r.sha256)?;
    let message = format!("WindowsTimeWidget:{}:{}", r.version, r.sha256);
    signature::UnparsedPublicKey::new(&signature::ED25519, key)
        .verify(message.as_bytes(), &hex::<64>(&r.signature)?)
        .map_err(|_| "invalid update signature".to_string())?;
    Ok(r)
}

fn download(file: &str, limit: u64) -> Result<Vec<u8>, String> {
    let tls = ureq::tls::TlsConfig::builder()
        .provider(ureq::tls::TlsProvider::NativeTls)
        .root_certs(ureq::tls::RootCerts::PlatformVerifier)
        .build();
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(8)))
        .timeout_global(Some(Duration::from_secs(120)))
        .max_redirects(0)
        .tls_config(tls)
        .build()
        .into();
    let mut response = agent.get(format!("{SERVER}/{file}")).call().map_err(|e| e.to_string())?;
    if response.status() != 200 {
        return Err(response.status().to_string());
    }
    response
        .body_mut()
        .with_config()
        .limit(limit)
        .read_to_vec()
        .map_err(|e| e.to_string())
}

fn latest() -> Result<Release, String> {
    verify(&download("latest.json", 4096)?, &hex::<32>(PUBLIC_KEY)?)
}

fn stage(exe: &Path, bytes: &[u8], sha256: &str) -> Result<tempfile::TempPath, String> {
    if !bytes.starts_with(b"MZ") || digest::digest(&digest::SHA256, bytes).as_ref() != hex::<32>(sha256)? {
        return Err("invalid update file".into());
    }
    let mut file = tempfile::Builder::new()
        .prefix(".wtw-")
        .suffix(".exe")
        .tempfile_in(exe.parent().ok_or("invalid path")?)
        .map_err(|e| e.to_string())?;
    file.write_all(bytes)
        .and_then(|_| file.as_file().sync_all())
        .map_err(|e| e.to_string())?;
    Ok(file.into_temp_path())
}

// Windows permits renaming a running image, but won't overwrite it directly.
fn replace(exe: &Path, staged: tempfile::TempPath) -> Result<(), String> {
    let backup = exe.with_extension("exe.wtw-previous");
    std::fs::rename(exe, &backup).map_err(|e| e.to_string())?;
    if let Err(e) = staged.persist_noclobber(exe) {
        std::fs::rename(&backup, exe).map_err(|restore| format!("{e}, restore {backup:?}: {restore}"))?;
        return Err(e.to_string());
    }
    Ok(())
}

type Fetch = fn() -> Result<Release, String>;

fn check(state: &Mutex<State>, ctx: &egui::Context, fetch: Fetch, current: &str) {
    {
        let mut s = state.lock().unwrap();
        if s.checking || !s.installed.is_empty() {
            return;
        }
        s.checking = true;
    }
    ctx.request_repaint();
    let result = fetch().and_then(|release| {
        let auto = {
            let mut s = state.lock().unwrap();
            s.newer = is_newer(&release.version, current);
            s.latest = release.version.clone();
            s.url = format!("{SERVER}/");
            s.newer && s.auto_install
        };
        if auto {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let bytes = download(&format!("WindowsTimeWidget-{}.exe", release.version), 64 * 1024 * 1024)?;
            let staged = stage(&exe, &bytes, &release.sha256)?;
            let mut s = state.lock().unwrap();
            if s.auto_install {
                replace(&exe, staged)?;
                s.installed = release.version;
                s.newer = false;
            }
        }
        Ok(())
    });
    let mut s = state.lock().unwrap();
    s.checking = false;
    s.error = result.err().unwrap_or_default();
    drop(s);
    ctx.request_repaint();
}

/// Фоновая проверка: через минуту после запуска и затем раз в шесть часов.
pub fn spawn(ctx: egui::Context, state: Arc<Mutex<State>>) {
    spawn_with(ctx, state, latest, Duration::from_secs(60), Duration::from_secs(6 * 3600));
}

/// Поток держит состояние слабой ссылкой: когда программа его отпускает, проверки прекращаются.
fn spawn_with(ctx: egui::Context, state: Arc<Mutex<State>>, fetch: Fetch, first: Duration, every: Duration) -> std::thread::JoinHandle<()> {
    let state = Arc::downgrade(&state);
    std::thread::spawn(move || {
        std::thread::sleep(first);
        while let Some(s) = state.upgrade() {
            check(&s, &ctx, fetch, env!("CARGO_PKG_VERSION"));
            drop(s);
            std::thread::sleep(every);
        }
    })
}

/// Проверить сейчас (кнопка в настройках).
pub fn check_now(ctx: egui::Context, state: Arc<Mutex<State>>) {
    check_now_with(ctx, state, latest);
}

fn check_now_with(ctx: egui::Context, state: Arc<Mutex<State>>, fetch: Fetch) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        // повторное нажатие, пока идёт проверка, второй запрос не отправляет
        if !state.lock().unwrap().checking {
            check(&state, &ctx, fetch, env!("CARGO_PKG_VERSION"));
        }
    })
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;

    #[test]
    fn version_comparison() {
        assert!(is_newer("2.0.1", "2.0.0"));
        assert!(is_newer("v2.1", "2.0.9"));
        assert!(is_newer("10.0.0", "9.9.9"));
        assert!(!is_newer("2.0.0", "2.0.0"));
        assert!(!is_newer("1.1.4", "2.0.0-alpha.3"), "старая версия на GitHub не предлагается");
        assert!(!is_newer("2.0.0", "2.0.0-alpha.3"), "метка предварительного выпуска не учитывается");
        assert!(!is_newer("мусор", "1.0.0"));
        assert!(is_newer("2.0.0.1", "2.0.0"));
    }

    fn release() -> Result<Release, String> {
        Ok(Release {
            version: "99.0.0".into(),
            sha256: String::new(),
            signature: String::new(),
        })
    }

    fn offline() -> Result<Release, String> {
        Err("нет сети".into())
    }

    #[test]
    fn only_signed_stable_versions_and_matching_files() {
        use signature::KeyPair;
        let key = signature::Ed25519KeyPair::from_seed_unchecked(&[7; 32]).unwrap();
        let data = b"MZtest";
        let encode = |v: &[u8]| v.iter().map(|b| format!("{b:02x}")).collect::<String>();
        let hash = encode(digest::digest(&digest::SHA256, data).as_ref());
        let sig = key.sign(format!("WindowsTimeWidget:1.2.3:{hash}").as_bytes());
        let json = serde_json::json!({"version":"1.2.3","sha256":hash,"signature":encode(sig.as_ref())}).to_string();
        let read = |s: &str| verify(s.as_bytes(), key.public_key().as_ref());
        assert!(read(&json.replace("1.2.3", "2.0.0")).is_err());
        assert!(read(&json.replace("1.2.3", "../x")).is_err());
        assert!(verify(json.as_bytes(), &hex::<32>(PUBLIC_KEY).unwrap()).is_err());
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("widget.exe");
        std::fs::write(&exe, b"old").unwrap();
        let r = read(&json).unwrap();
        assert!(stage(&exe, b"MZbad", &r.sha256).is_err());
        let staged = stage(&exe, data, &r.sha256).unwrap();
        std::fs::remove_file(&staged).unwrap();
        assert!(replace(&exe, staged).is_err());
        assert_eq!(std::fs::read(&exe).unwrap(), b"old");
        replace(&exe, stage(&exe, data, &r.sha256).unwrap()).unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), data);
        assert_eq!(std::fs::read(exe.with_extension("exe.wtw-previous")).unwrap(), b"old");
    }

    #[test]
    fn check_fills_the_state() {
        let ctx = egui::Context::default();
        let state = Mutex::new(State::default());
        check(&state, &ctx, release, "0.0.7");
        let s = state.lock().unwrap().clone();
        assert!(s.newer && !s.checking && s.error.is_empty());
        assert_eq!(s.latest, "99.0.0");
        assert_eq!(s.url, format!("{SERVER}/"));
        // та же версия — не новее
        check(&state, &ctx, release, "99.0.0");
        assert!(!state.lock().unwrap().newer);
        // ошибка сети: прежний результат остаётся, причина видна
        check(&state, &ctx, offline, "0.0.7");
        let s = state.lock().unwrap().clone();
        assert_eq!(s.error, "нет сети");
        assert_eq!(s.latest, "99.0.0");
        assert!(!s.checking);
        // удачная проверка стирает прошлую ошибку
        check(&state, &ctx, release, "0.0.7");
        assert!(state.lock().unwrap().error.is_empty());
    }

    #[test]
    fn check_now_runs_in_background_once() {
        let ctx = egui::Context::default();
        let state = Arc::new(Mutex::new(State::default()));
        check_now_with(ctx.clone(), state.clone(), release).join().unwrap();
        assert_eq!(state.lock().unwrap().latest, "99.0.0");
        // проверка уже идёт — повторное нажатие ничего не делает
        let busy = Arc::new(Mutex::new(State {
            checking: true,
            ..Default::default()
        }));
        check_now_with(ctx, busy.clone(), release).join().unwrap();
        assert_eq!(busy.lock().unwrap().latest, "");
    }

    #[test]
    fn background_checks_stop_when_the_program_lets_go() {
        let ctx = egui::Context::default();
        let state = Arc::new(Mutex::new(State::default()));
        static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        fn counted() -> Result<Release, String> {
            CALLS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            release()
        }
        let handle = spawn_with(ctx, state.clone(), counted, Duration::ZERO, Duration::from_millis(20));
        let t = std::time::Instant::now();
        // проверки повторяются, пока программа держит состояние
        while CALLS.load(std::sync::atomic::Ordering::SeqCst) < 2 {
            assert!(t.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(state.lock().unwrap().latest, "99.0.0");
        drop(state);
        handle.join().unwrap();
    }

    #[test]
    fn program_checkers_never_reach_the_network_in_tests() {
        let state = Arc::new(Mutex::new(State::default()));
        // проверка уже идёт — «Проверить сейчас» второй запрос не шлёт (иначе здесь был бы настоящий сервер)
        state.lock().unwrap().checking = true;
        check_now(egui::Context::default(), state.clone());
        // фоновая проверка ждёт минуту; программа отпускает состояние раньше — запроса не будет
        spawn(egui::Context::default(), state.clone());
        drop(state);
    }
}
