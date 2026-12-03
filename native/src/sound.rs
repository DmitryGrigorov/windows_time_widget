//! Звуки Pomodoro: сигнал конца этапа (гонг, колокольчик) и фоновый шум (белый, розовый, коричневый, дождь,
//! тиканье). Всё синтезируется в памяти — без файлов и сети, как в версии на Electron (`lib/audio.ts`).
//! Сигнал играет `PlaySound` из памяти, фон — отдельный зацикленный буфер `waveOut`: Windows смешивает их сама.
use std::sync::Mutex;

pub const RATE: u32 = 22_050;

/// Простой генератор случайных чисел (xorshift): шуму не нужна криптостойкость, а зависимость лишняя.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32 * 2.0 - 1.0
    }
}

/// Полосовой фильтр (biquad, RBJ): капли дождя и щелчки часов.
struct Band {
    b0: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

impl Band {
    fn new(freq: f32, q: f32) -> Self {
        let w = std::f32::consts::TAU * freq / RATE as f32;
        let alpha = w.sin() / (2.0 * q);
        let a0 = 1.0 + alpha;
        Self { b0: alpha / a0, b2: -alpha / a0, a1: -2.0 * w.cos() / a0, a2: (1.0 - alpha) / a0, x1: 0.0, x2: 0.0, y1: 0.0, y2: 0.0 }
    }
    fn run(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.b2 * self.x2 - self.a1 * self.y1 - self.a2 * self.y2;
        (self.x2, self.x1, self.y2, self.y1) = (self.x1, x, self.y1, y);
        y
    }
}

/// Удар: набор синусоид (частота, громкость, затухание в секундах), как в Electron.
fn strike(out: &mut [f32], partials: &[(f32, f32, f32)], gain: f32, at: f32) {
    let start = (at * RATE as f32) as usize;
    for &(f, g, d) in partials {
        let n = ((d + 0.05) * RATE as f32) as usize;
        // хвост, не влезший в буфер, отбрасывается
        for (i, s) in out.iter_mut().skip(start).take(n).enumerate() {
            let t = i as f32 / RATE as f32;
            // атака 15 мс, затем экспоненциальное затухание до тишины к `d`
            let env = if t < 0.015 { t / 0.015 } else { (-(t - 0.015) / d * 9.2).exp() } * g;
            let freq = f * (1.0 - 0.005 * (t / d).min(1.0));
            *s += (std::f32::consts::TAU * freq * t).sin() * env * gain;
        }
    }
}

fn to_i16(samples: &[f32]) -> Vec<i16> {
    samples.iter().map(|s| (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16).collect()
}

/// Сигнал конца этапа: `gong` или `bell`; громкость 0..1. Для других названий — пусто.
pub fn chime_samples(kind: &str, volume: f32) -> Vec<i16> {
    let v = volume.clamp(0.0, 1.0) * 0.5;
    let mut out;
    match kind {
        "gong" => {
            out = vec![0.0; (4.6 * RATE as f32) as usize];
            strike(&mut out, &[(110.0, 0.9, 4.5), (110.0 * 2.76, 0.35, 3.0), (110.0 * 5.4, 0.15, 1.8), (110.0 * 8.93, 0.06, 1.0)], v, 0.0);
        }
        "bell" => {
            out = vec![0.0; (2.1 * RATE as f32) as usize];
            let bell = [(1046.5, 0.6, 1.6), (2093.0, 0.25, 1.1), (3136.0, 0.1, 0.7)];
            strike(&mut out, &bell, v, 0.0);
            strike(&mut out, &bell.map(|(f, g, d)| (f * 0.75, g, d)), v, 0.35);
        }
        _ => return vec![],
    }
    to_i16(&out)
}

/// Короткий щелчок через полосовой фильтр (тиканье, капли).
fn click(out: &mut [f32], at: usize, freq: f32, gain: f32, dur: f32, rng: &mut Rng) {
    let mut band = Band::new(freq, 8.0);
    let n = (dur * RATE as f32) as usize;
    // хвост фильтра звучит дольше самого щелчка
    for i in 0..n * 6 {
        let x = if i < n { rng.next() * (1.0 - i as f32 / n as f32).powi(3) } else { 0.0 };
        let y = band.run(x) * gain;
        let len = out.len();
        out[(at + i) % len] += y;
    }
}

/// Фоновый шум одной петлёй (повторяется без шва): `white`, `pink`, `brown`, `rain`, `tick`; громкость 0..1.
pub fn ambient_samples(kind: &str, volume: f32) -> Vec<i16> {
    let vol = volume.clamp(0.0, 1.0) * 0.6;
    if vol <= 0.0 {
        return vec![];
    }
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let len = 4 * RATE as usize;
    let mut out = vec![0.0f32; len];
    let pink = |rng: &mut Rng, out: &mut [f32]| {
        // фильтр Пола Келлета
        let (mut b0, mut b1, mut b2, mut b3, mut b4, mut b5, mut b6) = (0.0f32, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        for s in out.iter_mut() {
            let w = rng.next();
            b0 = 0.99886 * b0 + w * 0.0555179;
            b1 = 0.99332 * b1 + w * 0.0750759;
            b2 = 0.969 * b2 + w * 0.153852;
            b3 = 0.8665 * b3 + w * 0.3104856;
            b4 = 0.55 * b4 + w * 0.5329522;
            b5 = -0.7616 * b5 - w * 0.016898;
            *s = (b0 + b1 + b2 + b3 + b4 + b5 + b6 + w * 0.5362) * 0.11;
            b6 = w * 0.115926;
        }
    };
    match kind {
        "white" => out.iter_mut().for_each(|s| *s = rng.next() * 0.35),
        "pink" => pink(&mut rng, &mut out),
        "brown" => {
            let mut last = 0.0f32;
            for s in out.iter_mut() {
                last = (last + 0.02 * rng.next()) / 1.02;
                *s = last * 3.2;
            }
        }
        "rain" => {
            // шелест: розовый шум, срезанный снизу и сверху, и редкие капли
            pink(&mut rng, &mut out);
            let (mut lp, mut hp_in, mut hp) = (0.0f32, 0.0f32, 0.0f32);
            let a_lp = 1.0 - (-std::f32::consts::TAU * 2600.0 / RATE as f32).exp();
            let a_hp = (-std::f32::consts::TAU * 400.0 / RATE as f32).exp();
            for s in out.iter_mut() {
                lp += a_lp * (*s - lp);
                hp = a_hp * (hp + lp - hp_in);
                hp_in = lp;
                *s = hp;
            }
            let step = (0.04 * RATE as f32) as usize;
            for at in (0..len).step_by(step) {
                if rng.next() > 0.2 {
                    let f = 1800.0 + (rng.next() + 1.0) * 1500.0;
                    let g = 0.25 + (rng.next() + 1.0) * 0.2;
                    click(&mut out, at, f, g, 0.012, &mut rng);
                }
            }
        }
        "tick" => {
            // «тик — так» раз в секунду
            for sec in 0..4 {
                click(&mut out, sec * RATE as usize, if sec % 2 == 1 { 2200.0 } else { 3000.0 }, 1.1, 0.018, &mut rng);
            }
        }
        _ => return vec![],
    }
    out.iter_mut().for_each(|s| *s *= vol);
    to_i16(&out)
}

/// WAV в памяти: 16 бит, моно.
pub fn wav(samples: &[i16]) -> Vec<u8> {
    let data = (samples.len() * 2) as u32;
    let mut v = Vec::with_capacity(44 + data as usize);
    v.extend_from_slice(b"RIFF");
    v.extend_from_slice(&(36 + data).to_le_bytes());
    v.extend_from_slice(b"WAVEfmt ");
    v.extend_from_slice(&16u32.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes()); // PCM
    v.extend_from_slice(&1u16.to_le_bytes()); // моно
    v.extend_from_slice(&RATE.to_le_bytes());
    v.extend_from_slice(&(RATE * 2).to_le_bytes());
    v.extend_from_slice(&2u16.to_le_bytes());
    v.extend_from_slice(&16u16.to_le_bytes());
    v.extend_from_slice(b"data");
    v.extend_from_slice(&data.to_le_bytes());
    for s in samples {
        v.extend_from_slice(&s.to_le_bytes());
    }
    v
}

/* ───────────────────────────── воспроизведение ───────────────────────────── */

/// Буфер играющего сигнала: `PlaySound` читает его, пока звучит, поэтому он живёт до следующего сигнала.
static CHIME: Mutex<Vec<u8>> = Mutex::new(Vec::new());

/// Сигнал конца этапа. `system` — системный звук Windows, `none` и незнакомое название — тишина.
pub fn play_chime(kind: &str, volume: f32) {
    use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
    match kind {
        "none" => {}
        "system" => crate::platform::beep(),
        _ => {
            let samples = chime_samples(kind, volume);
            if samples.is_empty() {
                return;
            }
            let mut buf = CHIME.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            unsafe {
                // остановить прежний сигнал, прежде чем менять его буфер
                PlaySoundW(std::ptr::null(), std::ptr::null_mut(), 0);
            }
            *buf = wav(&samples);
            unsafe {
                PlaySoundW(buf.as_ptr() as *const u16, std::ptr::null_mut(), SND_MEMORY | SND_ASYNC | SND_NODEFAULT);
            }
        }
    }
}

struct Ambient {
    key: (String, u32),
    device: windows_sys::Win32::Media::Audio::HWAVEOUT,
    header: Box<windows_sys::Win32::Media::Audio::WAVEHDR>,
    _data: Vec<i16>,
}

// дескриптор устройства и буфер используются только под замком
unsafe impl Send for Ambient {}

/// Что играет и чем закончилась последняя неудачная попытка включить фон (вид и громкость, когда).
struct AmbientState {
    playing: Option<Ambient>,
    failed: Option<((String, u32), std::time::Instant)>,
}

static AMBIENT: Mutex<AmbientState> = Mutex::new(AmbientState { playing: None, failed: None });

/// Повтор после неудачи (нет устройства вывода звука) — не чаще раза в 30 секунд: `set_ambient` зовётся
/// каждый кадр, и без паузы программа каждый кадр заново синтезировала бы 4 секунды шума.
const RETRY: std::time::Duration = std::time::Duration::from_secs(30);

#[derive(Debug, PartialEq)]
enum Plan {
    /// Ничего не менять
    Keep,
    /// Остановить то, что играет, (если играет) и включить шум с этим ключом, если он не тишина
    Switch((String, u32)),
}

/// Решение для фона: `playing` — ключ того, что играет; `failed` — ключ неудачной попытки и сколько прошло.
fn plan(playing: Option<&(String, u32)>, failed: Option<(&(String, u32), std::time::Duration)>, kind: &str, volume: f32) -> Plan {
    let key = (kind.to_string(), (volume.clamp(0.0, 1.0) * 100.0).round() as u32);
    let silent = kind == "off" || key.1 == 0;
    if playing == Some(&key) || (playing.is_none() && silent) || failed.is_some_and(|(k, ago)| *k == key && ago < RETRY) {
        return Plan::Keep;
    }
    Plan::Switch(key)
}

fn stop(a: Ambient) {
    use windows_sys::Win32::Media::Audio::{waveOutClose, waveOutReset, waveOutUnprepareHeader, WAVEHDR};
    let mut a = a;
    unsafe {
        waveOutReset(a.device);
        waveOutUnprepareHeader(a.device, &mut *a.header, std::mem::size_of::<WAVEHDR>() as u32);
        waveOutClose(a.device);
    }
}

/// Неудачная попытка и сколько с неё прошло.
fn since(failed: &Option<((String, u32), std::time::Instant)>) -> Option<(&(String, u32), std::time::Duration)> {
    match failed {
        Some((k, at)) => Some((k, at.elapsed())),
        None => None,
    }
}

/// Фоновый шум: `off` или вид шума, громкость 0..1. Повторный вызов с тем же видом и громкостью ничего не делает.
pub fn set_ambient(kind: &str, volume: f32) {
    let mut st = AMBIENT.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let failed = since(&st.failed);
    let Plan::Switch(key) = plan(st.playing.as_ref().map(|a| &a.key), failed, kind, volume) else { return };
    if let Some(old) = st.playing.take() {
        stop(old);
    }
    let data = ambient_samples(kind, volume);
    if data.is_empty() {
        st.failed = None;
        return;
    }
    let started = start(data);
    started_or_failed(&mut st, key, started);
}

type Started = (windows_sys::Win32::Media::Audio::HWAVEOUT, Box<windows_sys::Win32::Media::Audio::WAVEHDR>, Vec<i16>);

/// Итог включения фона: играет — запомнить; не вышло (нет устройства вывода) — запомнить неудачу, чтобы повторить
/// не раньше чем через `RETRY`.
fn started_or_failed(st: &mut AmbientState, key: (String, u32), started: Option<Started>) {
    match started {
        Some((device, header, data)) => {
            st.playing = Some(Ambient { key, device, header, _data: data });
            st.failed = None;
        }
        None => st.failed = Some((key, std::time::Instant::now())),
    }
}

/// Включить петлю на устройстве вывода по умолчанию. None — устройства нет или оно не приняло звук.
fn start(data: Vec<i16>) -> Option<Started> {
    start_with(data, &windows_sys::Win32::Media::Audio::WAVEFORMATEX { wFormatTag: 1, nChannels: 1, nSamplesPerSec: RATE, nAvgBytesPerSec: RATE * 2, nBlockAlign: 2, wBitsPerSample: 16, cbSize: 0 })
}

/// `start` в заданном формате (устройство, которое формат не принимает, — None).
fn start_with(data: Vec<i16>, fmt: &windows_sys::Win32::Media::Audio::WAVEFORMATEX) -> Option<Started> {
    use windows_sys::Win32::Media::Audio::{WAVEHDR, WHDR_BEGINLOOP, WHDR_ENDLOOP};
    let device = open_device(fmt)?;
    let mut header: Box<WAVEHDR> = Box::new(unsafe { std::mem::zeroed() });
    header.lpData = data.as_ptr() as *mut u8;
    header.dwBufferLength = (data.len() * 2) as u32;
    header.dwFlags = WHDR_BEGINLOOP | WHDR_ENDLOOP;
    header.dwLoops = u32::MAX;
    loop_on(device, &mut header).then_some((device, header, data))
}

/// Открыть устройство вывода по умолчанию; формат, который оно не принимает (или устройства нет), — None.
fn open_device(fmt: &windows_sys::Win32::Media::Audio::WAVEFORMATEX) -> Option<windows_sys::Win32::Media::Audio::HWAVEOUT> {
    use windows_sys::Win32::Media::Audio::{waveOutOpen, CALLBACK_NULL, WAVE_MAPPER};
    let mut device = std::ptr::null_mut();
    (unsafe { waveOutOpen(&mut device, WAVE_MAPPER, fmt, 0, 0, CALLBACK_NULL) } == 0).then_some(device)
}

/// Поставить буфер петлёй на устройство. Не принят — устройство закрывается, false.
fn loop_on(device: windows_sys::Win32::Media::Audio::HWAVEOUT, header: &mut windows_sys::Win32::Media::Audio::WAVEHDR) -> bool {
    use windows_sys::Win32::Media::Audio::{waveOutClose, waveOutPrepareHeader, waveOutWrite, WAVEHDR};
    let size = std::mem::size_of::<WAVEHDR>() as u32;
    unsafe {
        (waveOutPrepareHeader(device, header, size) == 0 && waveOutWrite(device, header, size) == 0) || {
            waveOutClose(device);
            false
        }
    }
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;

    #[test]
    fn chimes_are_audible_and_follow_the_volume() {
        for kind in ["gong", "bell"] {
            let loud = chime_samples(kind, 1.0);
            let quiet = chime_samples(kind, 0.2);
            let peak = |s: &[i16]| s.iter().map(|x| x.unsigned_abs()).max().unwrap_or(0);
            assert!(peak(&loud) > 3000, "{kind}: слышно");
            assert!(peak(&quiet) < peak(&loud) / 3, "{kind}: тише при малой громкости");
            assert!(peak(&chime_samples(kind, 0.0)) == 0);
            // хвост затухает до тишины
            assert!(peak(&loud[loud.len() - RATE as usize / 20..]) < 200, "{kind}: без щелчка в конце");
        }
        assert!(chime_samples("system", 1.0).is_empty());
        assert!(chime_samples("none", 1.0).is_empty());
    }

    #[test]
    fn ambient_loops_are_four_seconds_of_sound() {
        for kind in ["white", "pink", "brown", "rain", "tick"] {
            let s = ambient_samples(kind, 0.5);
            assert_eq!(s.len(), 4 * RATE as usize, "{kind}");
            let energy: f64 = s.iter().map(|x| (*x as f64).powi(2)).sum::<f64>() / s.len() as f64;
            assert!(energy > 100.0, "{kind}: не тишина");
            assert!(s.iter().all(|x| x.unsigned_abs() < i16::MAX as u16), "{kind}: без перегруза");
        }
        assert!(ambient_samples("off", 1.0).is_empty());
        assert!(ambient_samples("pink", 0.0).is_empty());
    }

    #[test]
    fn ambient_plan() {
        use std::time::Duration;
        let k = |kind: &str, v: u32| (kind.to_string(), v);
        assert_eq!(plan(None, None, "off", 0.5), Plan::Keep, "тишина и так");
        assert_eq!(plan(None, None, "rain", 0.0), Plan::Keep, "громкость 0 — тишина");
        assert_eq!(plan(None, None, "rain", 0.5), Plan::Switch(k("rain", 50)));
        assert_eq!(plan(Some(&k("rain", 50)), None, "rain", 0.501), Plan::Keep, "то же самое не перезапускается");
        assert_eq!(plan(Some(&k("rain", 50)), None, "rain", 0.6), Plan::Switch(k("rain", 60)));
        assert_eq!(plan(Some(&k("rain", 50)), None, "off", 0.6), Plan::Switch(k("off", 60)), "выключить играющее");
        assert_eq!(plan(None, None, "pink", 7.0), Plan::Switch(k("pink", 100)));
        // нет устройства вывода: та же попытка — не раньше чем через 30 секунд, другая — сразу
        let failed = k("rain", 50);
        assert_eq!(plan(None, Some((&failed, Duration::from_secs(5))), "rain", 0.5), Plan::Keep);
        assert_eq!(plan(None, Some((&failed, Duration::from_secs(31))), "rain", 0.5), Plan::Switch(k("rain", 50)));
        assert_eq!(plan(None, Some((&failed, Duration::from_secs(5))), "pink", 0.5), Plan::Switch(k("pink", 50)));
    }

    /// Только то, что не звучит: тишина и незнакомые названия.
    #[test]
    fn silent_calls_do_nothing() {
        play_chime("none", 1.0);
        play_chime("незнакомый", 1.0);
        set_ambient("off", 1.0);
        set_ambient("незнакомый", 0.5);
        let st = AMBIENT.lock().unwrap();
        assert!(st.playing.is_none() && st.failed.is_none());
    }

    #[test]
    fn wav_header() {
        let w = wav(&[0, 1000, -1000]);
        assert_eq!(&w[0..4], b"RIFF");
        assert_eq!(&w[8..16], b"WAVEfmt ");
        assert_eq!(u32::from_le_bytes(w[24..28].try_into().unwrap()), RATE);
        assert_eq!(u32::from_le_bytes(w[40..44].try_into().unwrap()), 6);
        assert_eq!(w.len(), 50);
    }

    #[test]
    fn no_output_device_is_remembered_and_retried_later() {
        let mut st = AmbientState { playing: None, failed: None };
        started_or_failed(&mut st, ("rain".into(), 30), None);
        assert!(st.playing.is_none());
        assert_eq!(st.failed.as_ref().map(|f| f.0.clone()), Some(("rain".to_string(), 30)));
        // тот же фон сразу после неудачи не пробуется
        assert_eq!(plan(None, since(&st.failed), "rain", 0.3), Plan::Keep);
        assert_eq!(since(&None), None);
    }

    #[test]
    fn device_that_rejects_the_format_gives_no_sound_and_no_crash() {
        use windows_sys::Win32::Media::Audio::WAVEFORMATEX;
        // формат, которого не бывает: устройство не открывается
        let bad = WAVEFORMATEX { wFormatTag: 0x7777, nChannels: 1, nSamplesPerSec: 1, nAvgBytesPerSec: 1, nBlockAlign: 1, wBitsPerSample: 3, cbSize: 0 };
        assert!(start_with(vec![0; 16], &bad).is_none());
        // устройство пропало (недействительный дескриптор) — буфер не принят, без сбоя и без звука
        let data = vec![0i16; 64];
        let mut header: windows_sys::Win32::Media::Audio::WAVEHDR = unsafe { std::mem::zeroed() };
        header.lpData = data.as_ptr() as *mut u8;
        header.dwBufferLength = 128;
        assert!(!loop_on(std::ptr::null_mut(), &mut header));
    }

    #[test]
    fn sound_survives_a_panic_in_another_thread() {
        // поток упал, держа буфер сигнала или состояние фона: звук не должен падать следом
        let _ = std::thread::spawn(|| {
            let _g = CHIME.lock().unwrap();
            let _a = AMBIENT.lock().unwrap();
            panic!("падение потока в тесте");
        })
        .join();
        play_chime("gong", 0.0);
        set_ambient("off", 0.0);
        // недавняя неудача включить фон: тот же фон сразу не пробуется
        AMBIENT.lock().unwrap_or_else(|e| e.into_inner()).failed = Some((("rain".into(), 1), std::time::Instant::now()));
        set_ambient("rain", 0.01);
        assert!(AMBIENT.lock().unwrap_or_else(|e| e.into_inner()).playing.is_none());
    }

    #[test]
    fn silent_loop_starts_and_stops_on_the_real_device() {
        // тишина (нули) на настоящем устройстве: успешный путь включения и выключения фона, ничего не слышно
        let ok = windows_sys::Win32::Media::Audio::WAVEFORMATEX { wFormatTag: 1, nChannels: 1, nSamplesPerSec: RATE, nAvgBytesPerSec: RATE * 2, nBlockAlign: 2, wBitsPerSample: 16, cbSize: 0 };
        let mut st = AmbientState { playing: None, failed: Some((("x".into(), 1), std::time::Instant::now())) };
        let started = start_with(vec![0; RATE as usize / 10], &ok);
        let had_device = started.is_some();
        started_or_failed(&mut st, ("silence".into(), 1), started);
        if had_device {
            assert!(st.failed.is_none());
            stop(st.playing.take().unwrap());
        }
    }
}
