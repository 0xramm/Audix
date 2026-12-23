//! WASAPI audio: mic / per-app capture, mic auto-level, mixed playback, device + app listing.
use serde::Serialize;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use wasapi::*;

pub const RATE: usize = 48_000;
pub const FRAME: usize = RATE / 50; // 20 ms per opus frame
const PRIME_MS: usize = 60; // wait this much audio before playing
const MAX_MS: usize = 200; // drop oldest beyond this to cap latency

type Res<T> = Result<T, Box<dyn std::error::Error>>;

pub enum Source {
    /// Mic by device id; None = Windows default.
    Mic(Option<String>),
    /// Output of this process tree.
    App(u32),
}

/// Device by id, falling back to the Windows default (e.g. the chosen one was unplugged).
fn open_device(dir: Direction, id: &Option<String>) -> Res<Device> {
    let e = DeviceEnumerator::new()?;
    Ok(match id {
        Some(id) => e.get_device(id).or_else(|_| e.get_default_device(dir))?,
        None => e.get_default_device(dir)?,
    })
}

#[derive(Serialize)]
pub struct AudioDevice {
    pub id: String,
    pub name: String,
}

pub fn list_devices(capture: bool) -> Res<Vec<AudioDevice>> {
    let _ = initialize_mta();
    let dir = if capture { Direction::Capture } else { Direction::Render };
    let mut out = Vec::new();
    for d in &DeviceEnumerator::new()?.get_device_collection(dir)? {
        let d = d?;
        out.push(AudioDevice { id: d.get_id()?, name: d.get_friendlyname()? });
    }
    Ok(out)
}

/// Capture 48 kHz f32 audio and hand out 20 ms interleaved frames until `stop` is set.
pub fn capture(src: &Source, channels: usize, stop: Arc<AtomicBool>, mut on_frame: impl FnMut(&[f32])) -> Res<()> {
    let _ = initialize_mta();
    let fmt = WaveFormat::new(32, 32, SampleType::Float, RATE, channels, None);
    let (mut client, buffer_duration_hns) = match src {
        Source::App(pid) => (AudioClient::new_application_loopback_client(*pid, true)?, 0),
        Source::Mic(id) => {
            let c = open_device(Direction::Capture, id)?.get_iaudioclient()?;
            let min = c.get_device_period()?.1;
            (c, min)
        }
    };
    client.initialize_client(&fmt, Direction::Capture, StreamMode::EventsShared { autoconvert: true, buffer_duration_hns }, None)?;
    let event = client.set_get_eventhandle()?;
    let cap = client.get_audiocaptureclient()?;
    client.start_stream()?;

    let block = fmt.get_blockalign() as usize;
    let mut bytes = Vec::new();
    let mut acc: Vec<f32> = Vec::new();
    while !stop.load(Ordering::Relaxed) {
        // Silent apps may not signal at all; the timeout just lets us re-check `stop`.
        if event.wait_for_event(200).is_err() {
            continue;
        }
        while let Some(n) = cap.get_next_packet_size()?.filter(|&n| n > 0) {
            bytes.resize(n as usize * block, 0);
            let (got, _) = cap.read_from_device(&mut bytes)?;
            let got = &bytes[..got as usize * block];
            acc.extend(got.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])));
        }
        let n = FRAME * channels;
        while acc.len() >= n {
            on_frame(&acc[..n]);
            acc.drain(..n);
        }
    }
    client.stop_stream()?;
    Ok(())
}

/// Linear below 0.8, then eases into +-1.0 instead of hard clipping (no crackle when boosted).
pub fn soft_clip(x: f32) -> f32 {
    let a = x.abs();
    if a <= 0.8 { x } else { x.signum() * (0.8 + 0.2 * ((a - 0.8) / 0.2).tanh()) }
}

/// RNNoise (Xiph's open-source neural noise suppressor, via the pure-Rust `nnnoiseless` port).
pub struct Denoiser {
    st: Box<nnnoiseless::DenoiseState<'static>>,
    inb: [f32; nnnoiseless::FRAME_SIZE],
    outb: [f32; nnnoiseless::FRAME_SIZE],
}

impl Denoiser {
    pub fn new() -> Self {
        Denoiser { st: nnnoiseless::DenoiseState::new(), inb: [0.0; nnnoiseless::FRAME_SIZE], outb: [0.0; nnnoiseless::FRAME_SIZE] }
    }

    /// Denoises a mono 48 kHz frame in place (length a multiple of 480; ours is 960).
    pub fn process(&mut self, frame: &mut [f32]) {
        for chunk in frame.chunks_mut(nnnoiseless::FRAME_SIZE) {
            if chunk.len() != nnnoiseless::FRAME_SIZE {
                continue;
            }
            // RNNoise works in 16-bit sample units.
            for (d, s) in self.inb.iter_mut().zip(chunk.iter()) {
                *d = *s * 32768.0;
            }
            self.st.process_frame(&mut self.outb, &self.inb);
            for (d, s) in chunk.iter_mut().zip(self.outb.iter()) {
                *d = *s / 32768.0;
            }
        }
    }
}

/// Mic auto-level, like Discord/Zoom AGC: pulls speech toward a steady loudness.
/// Runs after the denoiser, so the RMS gate sees speech, not room noise.
pub struct Agc {
    gain: f32,
}

impl Agc {
    const TARGET: f32 = 0.12; // about -18 dBFS RMS, a typical "loud and clear" voice level
    const GATE: f32 = 0.004; // below this it is background noise: hold the gain, do not chase it
    const MAX_GAIN: f32 = 16.0; // +24 dB

    pub fn new() -> Self {
        Agc { gain: 1.0 }
    }

    pub fn process(&mut self, frame: &mut [f32], auto: bool, manual: f32) {
        if auto {
            let rms = (frame.iter().map(|s| s * s).sum::<f32>() / frame.len() as f32).sqrt();
            if rms > Self::GATE {
                let want = (Self::TARGET / rms).clamp(1.0, Self::MAX_GAIN);
                // Drop fast on loud bursts, rise slowly (about 0.4 s) so it does not pump.
                let k = if want < self.gain { 0.3 } else { 0.05 };
                self.gain += (want - self.gain) * k;
            }
        }
        let g = if auto { self.gain } else { 1.0 } * manual;
        for s in frame.iter_mut() {
            *s = soft_clip(*s * g);
        }
    }
}

/// Per-stream jitter buffer: fixed prebuffer, bounded latency.
/// ponytail: fixed prebuffer, swap for an adaptive one if internet paths get choppy.
pub struct Jitter {
    buf: VecDeque<f32>,
    ch: usize,
    primed: bool,
}

impl Jitter {
    pub fn new(ch: usize) -> Self {
        Self { buf: VecDeque::new(), ch, primed: false }
    }
    pub fn push(&mut self, s: &[f32]) {
        self.buf.extend(s);
        let max = MAX_MS * RATE / 1000 * self.ch;
        if self.buf.len() > max {
            let excess = self.buf.len() - max;
            self.buf.drain(..excess);
        }
        if self.buf.len() >= PRIME_MS * RATE / 1000 * self.ch {
            self.primed = true;
        }
    }
    /// One stereo frame (L, R); silence while priming or starved.
    pub(crate) fn pop(&mut self) -> (f32, f32) {
        if !self.primed || self.buf.len() < self.ch {
            self.primed = false;
            return (0.0, 0.0);
        }
        let l = self.buf.pop_front().unwrap();
        let r = if self.ch == 2 { self.buf.pop_front().unwrap() } else { l };
        (l, r)
    }
    pub fn clear(&mut self) {
        self.buf.clear();
        self.primed = false;
    }
}

/// Mixes voice (mono) + app stream (stereo) to the chosen output device.
#[derive(Clone)]
pub struct Player {
    pub voice: Arc<Mutex<Jitter>>,
    /// A received voice message, played start to end (no latency cap, unlike the live buffers).
    pub clip: Arc<Mutex<VecDeque<f32>>>,
    pub app: Arc<Mutex<Jitter>>,
    /// Playback gains as f32 bits (1.0 = 100%).
    pub voice_gain: Arc<AtomicU32>,
    pub app_gain: Arc<AtomicU32>,
    /// Deafened: everything plays as silence.
    pub deafened: Arc<AtomicBool>,
    device: Arc<Mutex<Option<String>>>,
    reopen: Arc<AtomicBool>,
}

impl Player {
    pub fn start() -> Self {
        let p = Player {
            voice: Arc::new(Mutex::new(Jitter::new(1))),
            clip: Arc::default(),
            app: Arc::new(Mutex::new(Jitter::new(2))),
            voice_gain: Arc::new(AtomicU32::new(1f32.to_bits())),
            app_gain: Arc::new(AtomicU32::new(1f32.to_bits())),
            deafened: Arc::default(),
            device: Arc::default(),
            reopen: Arc::default(),
        };
        let r = p.clone();
        // Reopens on device switch, and retries if the device disappears (headphones unplugged).
        std::thread::spawn(move || loop {
            if let Err(e) = render(&r) {
                eprintln!("playback error, retrying: {e}");
                std::thread::sleep(std::time::Duration::from_secs(1));
            }
        });
        p
    }

    pub fn set_device(&self, id: Option<String>) {
        *self.device.lock().unwrap() = id;
        self.reopen.store(true, Ordering::Relaxed);
    }
}

fn render(p: &Player) -> Res<()> {
    let _ = initialize_mta();
    let fmt = WaveFormat::new(32, 32, SampleType::Float, RATE, 2, None);
    let id = p.device.lock().unwrap().clone();
    let mut client = open_device(Direction::Render, &id)?.get_iaudioclient()?;
    let (period, _) = client.get_device_period()?;
    client.initialize_client(&fmt, Direction::Render, StreamMode::EventsShared { autoconvert: true, buffer_duration_hns: period }, None)?;
    let event = client.set_get_eventhandle()?;
    let out = client.get_audiorenderclient()?;
    client.start_stream()?;
    let mut bytes = Vec::new();
    while !p.reopen.swap(false, Ordering::Relaxed) {
        let _ = event.wait_for_event(1000);
        let frames = client.get_available_space_in_frames()? as usize;
        let deaf = if p.deafened.load(Ordering::Relaxed) { 0.0 } else { 1.0 };
        let vg = f32::from_bits(p.voice_gain.load(Ordering::Relaxed)) * deaf;
        let ag = f32::from_bits(p.app_gain.load(Ordering::Relaxed)) * deaf;
        bytes.clear();
        {
            let (mut v, mut a, mut c) = (p.voice.lock().unwrap(), p.app.lock().unwrap(), p.clip.lock().unwrap());
            for _ in 0..frames {
                let ((vl, vr), (al, ar)) = (v.pop(), a.pop());
                let m = c.pop_front().unwrap_or(0.0);
                bytes.extend(soft_clip((vl + m) * vg + al * ag).to_le_bytes());
                bytes.extend(soft_clip((vr + m) * vg + ar * ag).to_le_bytes());
            }
        }
        out.write_to_device(&bytes, None)?;
    }
    client.stop_stream()?;
    Ok(())
}


#[derive(Serialize, Clone)]
pub struct AudioApp {
    /// Process whose tree gets captured (may differ from the window's process, see below).
    pub pid: u32,
    pub name: String,
    /// Has an audio session right now.
    pub playing: bool,
}

/// Every app with a visible window, plus every process with an audio session on any output device.
/// Browsers only open a session while sound plays, hence the windows.
pub fn list_apps() -> Res<Vec<AudioApp>> {
    let _ = initialize_mta();
    let me = std::process::id();
    let mut apps: Vec<(AudioApp, Option<String>)> = Vec::new(); // (app, package family)
    for pid in window_pids() {
        if pid == me || apps.iter().any(|(a, _)| a.pid == pid) {
            continue;
        }
        let Some((name, fam)) = proc_info(pid) else { continue };
        if apps.iter().any(|(a, _)| a.name == name)
            || matches!(name.as_str(), "explorer" | "ApplicationFrameHost" | "TextInputHost" | "SystemSettings")
        {
            continue;
        }
        apps.push((AudioApp { pid, name, playing: false }, fam));
    }
    for dev in &DeviceEnumerator::new()?.get_device_collection(Direction::Render)? {
        for s in &dev?.get_iaudiosessionmanager()?.get_audiosessionenumerator()? {
            let s = s?;
            let Ok(pid) = s.get_process_id() else { continue };
            if pid == 0 || pid == me {
                continue; // 0 = system sounds
            }
            // "Active" only means an output stream is open (Discord/WhatsApp keep one open all the time),
            // so also require actual sound. ponytail: single peak sample, a pause between songs reads as silent.
            let active = s.get_state().is_ok_and(|st| st == SessionState::Active)
                && s.get_audiometerinformation().and_then(|m| m.get_peak_value()).is_ok_and(|p| p > 1e-3);
            let Some((name, fam)) = proc_info(pid) else { continue };
            // Same exe (browser/Discord child processes) or same Store package (Apple Music plays from
            // AMPLibraryAgent, not a child of AppleMusic.exe): capture the process that renders, keep one entry.
            // ponytail: one process per app; apps with several active audio processes only get the first.
            if let Some((a, _)) = apps.iter_mut().find(|(a, f)| a.name == name || (fam.is_some() && *f == fam)) {
                if !a.playing && (active || a.name != name) {
                    a.pid = pid;
                }
                a.playing |= active;
            } else {
                apps.push((AudioApp { pid, name, playing: active }, fam));
            }
        }
    }
    let mut apps: Vec<AudioApp> = apps.into_iter().map(|(a, _)| a).collect();
    apps.sort_by_key(|a| (!a.playing, a.name.to_lowercase()));
    Ok(apps)
}

fn window_pids() -> Vec<u32> {
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::UI::WindowsAndMessaging::*;
    use windows::core::BOOL;
    unsafe extern "system" fn cb(h: HWND, lp: LPARAM) -> BOOL {
        unsafe {
            let pids = &mut *(lp.0 as *mut Vec<u32>);
            if IsWindowVisible(h).as_bool() && GetWindow(h, GW_OWNER).is_err() && GetWindowTextLengthW(h) > 0 {
                let mut pid = 0;
                GetWindowThreadProcessId(h, Some(&mut pid));
                pids.push(pid);
            }
        }
        true.into()
    }
    let mut pids: Vec<u32> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut pids as *mut _ as isize));
    }
    pids
}

/// (exe name without ".exe", Store package family if packaged)
fn proc_info(pid: u32) -> Option<(String, Option<String>)> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::Storage::Packaging::Appx::GetPackageFamilyName;
    use windows::Win32::System::Threading::*;
    use windows::core::PWSTR;
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let name = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len)
            .ok()
            .map(|_| String::from_utf16_lossy(&buf[..len as usize]));
        let mut flen = buf.len() as u32;
        let fam = GetPackageFamilyName(h, &mut flen, Some(PWSTR(buf.as_mut_ptr())))
            .is_ok()
            .then(|| String::from_utf16_lossy(&buf[..flen.saturating_sub(1) as usize]));
        let _ = CloseHandle(h);
        let name = name?;
        Some((name.rsplit('\\').next()?.trim_end_matches(".exe").to_string(), fam))
    }
}



