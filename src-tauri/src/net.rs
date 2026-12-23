//! UDP transport + call/stream state. Packet = [kind u8][seq u16 BE][payload].
use crate::audio::{self, Agc, Denoiser, Player, Source, FRAME};
use opus::{Application, Bitrate, Channels, Decoder, Encoder};
use serde::{Deserialize, Serialize};
use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU32, AtomicU64, Ordering};
use std::collections::{HashSet, VecDeque};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter};

pub const DEFAULT_PORT: u16 = 47000;
const CTRL: u8 = 0;
const VOICE: u8 = 1;
const APP: u8 = 2;
/// Hold-to-talk voice message audio: opus voice frames, collected and played when MsgEnd arrives.
const MSG: u8 = 3;
/// 60 s of 20 ms frames; longer holds are cut off.
const MSG_MAX_FRAMES: usize = 3000;

#[derive(Serialize, Deserialize, Debug, PartialEq)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum Ctrl {
    Call,
    Accept,
    Hangup,
    StreamStart { name: String },
    StreamStop,
    /// Text message; receiver always answers ChatAck, sender retries until acked.
    Chat { id: u64, text: String },
    ChatAck { id: u64 },
    /// Heartbeat during a call, so a crashed / sleeping / unplugged peer is noticed even while muted.
    /// Carries our mute state (also sent on every toggle), so the peer shows "muted" instead of "no audio".
    /// Defaults keep 0.0.2's bare `{"t":"alive"}` parsing.
    Alive {
        #[serde(default)]
        muted: bool,
        #[serde(default)]
        deafened: bool,
    },
    /// Hold-to-talk: MSG packets with this id follow; MsgEnd means play it.
    MsgStart { id: u64 },
    MsgEnd { id: u64 },
}

/// Emitted to the UI when a voice message from `peer` starts playing.
#[derive(Serialize, Clone)]
struct VoiceMsg {
    peer: String,
    secs: f32,
}

/// How a call ended, which decides whether (and what) to notify. The side that hangs up is never told.
#[derive(Clone, Copy, PartialEq)]
enum End {
    /// We hung up, cancelled or declined.
    Local,
    /// The peer sent Hangup.
    Peer,
    /// Nothing heard from the peer for HEARTBEAT_TIMEOUT_MS.
    Lost,
}

const HEARTBEAT_MS: u64 = 3_000;
const HEARTBEAT_TIMEOUT_MS: u64 = 15_000;

fn mmss(d: std::time::Duration) -> String {
    let s = d.as_secs();
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

/// Tailscale's MTU is 1280, so keep a whole control packet well under it.
const MAX_CTRL_PACKET: usize = 1180;

#[derive(Serialize, Clone)]
struct ChatIn {
    id: u64,
    peer: String,
    text: String,
    ts: u64,
}

#[derive(Serialize, Clone)]
struct ChatStatus {
    id: u64,
    ok: bool,
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

pub fn pack(kind: u8, seq: u16, payload: &[u8]) -> Vec<u8> {
    let mut p = Vec::with_capacity(3 + payload.len());
    p.push(kind);
    p.extend(seq.to_be_bytes());
    p.extend(payload);
    p
}

pub fn unpack(p: &[u8]) -> Option<(u8, u16, &[u8])> {
    (p.len() >= 3).then(|| (p[0], u16::from_be_bytes([p[1], p[2]]), &p[3..]))
}

/// "100.64.0.2", "audix-pc" is not supported (no DNS on purpose), "100.64.0.2:47001" for a custom port.
pub fn parse_peer(s: &str) -> Result<SocketAddr, String> {
    let s = s.trim();
    s.parse::<SocketAddr>()
        .or_else(|_| s.parse::<IpAddr>().map(|ip| SocketAddr::new(ip, DEFAULT_PORT)))
        .map_err(|_| format!("bad peer address: {s}"))
}

#[derive(Serialize, Clone, Copy, PartialEq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Call {
    #[default]
    Idle,
    Outgoing,
    Incoming,
    Active,
}

#[derive(Default)]
struct State {
    call: Call,
    peer: Option<SocketAddr>,
    /// When the current call was answered.
    since: Option<std::time::Instant>,
    mic: Option<Arc<AtomicBool>>,
    /// Outgoing app stream: (target, stop flag, app name).
    sending: Option<(SocketAddr, Arc<AtomicBool>, String)>,
    /// Incoming app stream: (source, app name).
    receiving: Option<(SocketAddr, String)>,
    /// Recording a voice message: (target, stop flag, message id).
    ptt: Option<(SocketAddr, Arc<AtomicBool>, u64)>,
    /// The call peer's mute / deafen state, from their Alive.
    peer_muted: bool,
    peer_deafened: bool,
}

/// Packet counters for the UI, to tell "nothing arrives" (firewall/network) from "arrives but ignored".
#[derive(Default)]
pub struct Stats {
    sent_voice: AtomicU64,
    sent_app: AtomicU64,
    recv_voice: AtomicU64,
    recv_app: AtomicU64,
    /// Audio packets that arrived but were ignored (not in a call with that sender, late, ...).
    ignored: AtomicU64,
}

#[derive(Serialize)]
pub struct StatsView {
    sent_voice: u64,
    sent_app: u64,
    recv_voice: u64,
    recv_app: u64,
    ignored: u64,
}

#[derive(Serialize, Clone)]
struct Snapshot {
    call: Call,
    peer: Option<String>,
    sending: Option<String>,
    receiving: Option<String>,
    muted: bool,
    deafened: bool,
    peer_muted: bool,
    peer_deafened: bool,
}

pub struct Core {
    sock: UdpSocket,
    state: Mutex<State>,
    player: Player,
    /// Mic muted: voice frames are captured but not sent.
    muted: Arc<AtomicBool>,
    mic: MicSettings,
    /// Packet counters per kind, shared across sender restarts (mic switch mid-call):
    /// restarting at 0 made the peer drop every packet as "late".
    seq: [Arc<AtomicU16>; 3],
    stats: Arc<Stats>,
    /// Chat ids the peer confirmed.
    acked: Mutex<HashSet<u64>>,
    /// Recently received chat ids, so retries don't show twice.
    seen: Mutex<VecDeque<u64>>,
    /// now_ms() of the last packet from the call peer (heartbeat watchdog).
    last_heard: AtomicU64,
    /// Voice message being received: (sender, id, (seq, opus) frames).
    inbox: Mutex<Option<(SocketAddr, u64, Vec<(u16, Vec<u8>)>)>>,
    app: AppHandle,
}

/// Read live by the voice sender thread.
#[derive(Clone)]
struct MicSettings {
    device: Arc<Mutex<Option<String>>>,
    /// Manual boost as f32 bits (1.0 = 100%).
    gain: Arc<AtomicU32>,
    auto: Arc<AtomicBool>,
    denoise: Arc<AtomicBool>,
}

impl Core {
    pub fn start(app: AppHandle) -> std::io::Result<Arc<Core>> {
        let port = std::env::var("AUDIX_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(DEFAULT_PORT);
        // Dual-stack-free: Tailscale IPv4 (100.x) covers the normal case.
        let sock = UdpSocket::bind(("0.0.0.0", port))?;
        let core = Arc::new(Core {
            sock,
            state: Mutex::default(),
            player: Player::start(),
            muted: Arc::default(),
            seq: Default::default(),
            stats: Arc::default(),
            acked: Mutex::default(),
            seen: Mutex::default(),
            last_heard: AtomicU64::new(0),
            inbox: Mutex::default(),
            mic: MicSettings {
                device: Arc::default(),
                gain: Arc::new(AtomicU32::new(1f32.to_bits())),
                auto: Arc::new(AtomicBool::new(true)),
                denoise: Arc::new(AtomicBool::new(true)),
            },
            app,
        });
        let c = core.clone();
        std::thread::spawn(move || c.recv_loop());
        let c = core.clone();
        std::thread::spawn(move || c.heartbeat_loop());
        Ok(core)
    }

    fn send_ctrl(&self, to: SocketAddr, c: &Ctrl) {
        let _ = self.sock.send_to(&pack(CTRL, 0, &serde_json::to_vec(c).unwrap()), to);
    }

    fn emit(&self, s: &State) {
        let snap = Snapshot {
            call: s.call,
            peer: s.peer.map(|p| p.to_string()),
            sending: s.sending.as_ref().map(|(to, _, name)| format!("{name} → {to}")),
            receiving: s.receiving.as_ref().map(|(from, name)| format!("{name} from {from}")),
            muted: self.muted.load(Ordering::Relaxed),
            deafened: self.player.deafened.load(Ordering::Relaxed),
            peer_muted: s.peer_muted,
            peer_deafened: s.peer_deafened,
        };
        let _ = self.app.emit("state", snap);
    }

    /// Sends a chat message in the background; emits `chat_status` {id, ok} when acked or given up.
    pub fn send_chat(self: &Arc<Self>, to: SocketAddr, text: String) -> Result<u64, String> {
        let text = text.trim().to_string();
        if text.is_empty() {
            return Err("Message is empty".into());
        }
        // Millisecond-based id that stays exact as a JS number (< 2^53).
        static N: AtomicU64 = AtomicU64::new(0);
        let id = now_ms() * 1000 + N.fetch_add(1, Ordering::Relaxed) % 1000;
        let msg = Ctrl::Chat { id, text };
        if serde_json::to_vec(&msg).unwrap().len() + 3 > MAX_CTRL_PACKET {
            return Err("Message is too long, split it into smaller messages".into());
        }
        let me = self.clone();
        std::thread::spawn(move || {
            for _ in 0..5 {
                me.send_ctrl(to, &msg);
                std::thread::sleep(std::time::Duration::from_millis(600));
                if me.acked.lock().unwrap().remove(&id) {
                    let _ = me.app.emit("chat_status", ChatStatus { id, ok: true });
                    return;
                }
            }
            let _ = me.app.emit("chat_status", ChatStatus { id, ok: false });
        });
        Ok(id)
    }

    /// Still ringing for a call from `from`?
    pub fn ringing(&self, from: SocketAddr) -> bool {
        let s = self.state.lock().unwrap();
        s.call == Call::Incoming && s.peer == Some(from)
    }

    pub fn stats(&self) -> StatsView {
        let l = |a: &AtomicU64| a.load(Ordering::Relaxed);
        let s = &self.stats;
        StatsView {
            sent_voice: l(&s.sent_voice),
            sent_app: l(&s.sent_app),
            recv_voice: l(&s.recv_voice),
            recv_app: l(&s.recv_app),
            ignored: l(&s.ignored),
        }
    }

    pub fn refresh(&self) {
        self.emit(&self.state.lock().unwrap());
    }

    // ---- commands -------------------------------------------------------

    pub fn call(&self, peer: SocketAddr) -> Result<(), String> {
        let mut s = self.state.lock().unwrap();
        if s.call != Call::Idle {
            return Err("already in a call".into());
        }
        s.call = Call::Outgoing;
        s.peer = Some(peer);
        self.send_ctrl(peer, &Ctrl::Call);
        self.emit(&s);
        Ok(())
    }

    pub fn accept(&self) -> Result<(), String> {
        let mut s = self.state.lock().unwrap();
        let (Call::Incoming, Some(peer)) = (s.call, s.peer) else { return Err("no incoming call".into()) };
        self.send_ctrl(peer, &Ctrl::Accept);
        self.go_active(&mut s, peer);
        Ok(())
    }

    pub fn hangup(&self) {
        let mut s = self.state.lock().unwrap();
        if let Some(peer) = s.peer {
            self.send_ctrl(peer, &Ctrl::Hangup);
        }
        self.end_call(&mut s, End::Local);
    }

    pub fn stream_app(&self, to: SocketAddr, pid: u32, name: String) -> Result<(), String> {
        let mut s = self.state.lock().unwrap();
        if let Some((old, stop, _)) = s.sending.take() {
            stop.store(true, Ordering::Relaxed);
            self.send_ctrl(old, &Ctrl::StreamStop);
        }
        self.send_ctrl(to, &Ctrl::StreamStart { name: name.clone() });
        let stop = Arc::new(AtomicBool::new(false));
        self.spawn_sender(Source::App(pid), to, stop.clone(), APP);
        s.sending = Some((to, stop, name));
        self.emit(&s);
        Ok(())
    }

    /// Hold-to-talk pressed: record the mic and send it as it is captured (paced, not one burst).
    pub fn ptt_start(&self, to: SocketAddr) -> Result<(), String> {
        let mut s = self.state.lock().unwrap();
        if s.call != Call::Idle {
            return Err("Voice messages are off during a call".into());
        }
        if let Some((old, stop, id)) = s.ptt.take() {
            stop.store(true, Ordering::Relaxed);
            self.send_ctrl(old, &Ctrl::MsgEnd { id });
        }
        let id = now_ms();
        self.send_ctrl(to, &Ctrl::MsgStart { id });
        let stop = Arc::new(AtomicBool::new(false));
        self.spawn_sender(Source::Mic(self.mic.device.lock().unwrap().clone()), to, stop.clone(), MSG);
        s.ptt = Some((to, stop, id));
        Ok(())
    }

    /// Hold-to-talk released: stop recording and tell the peer to play it.
    pub fn ptt_stop(&self) {
        let Some((to, stop, id)) = self.state.lock().unwrap().ptt.take() else { return };
        stop.store(true, Ordering::Relaxed);
        // The capture loop finishes its current frame first; MsgEnd twice in case one is lost.
        std::thread::sleep(std::time::Duration::from_millis(60));
        self.send_ctrl(to, &Ctrl::MsgEnd { id });
        self.send_ctrl(to, &Ctrl::MsgEnd { id });
    }

    pub fn set_muted(&self, muted: bool) {
        self.muted.store(muted, Ordering::Relaxed);
        self.tell_peer();
    }

    fn alive(&self) -> Ctrl {
        Ctrl::Alive { muted: self.muted.load(Ordering::Relaxed), deafened: self.player.deafened.load(Ordering::Relaxed) }
    }

    /// Sends our new mute state right away (the heartbeat repeats it, covering a lost packet) and updates the UI.
    fn tell_peer(&self) {
        let s = self.state.lock().unwrap();
        if let (Call::Active, Some(peer)) = (s.call, s.peer) {
            self.send_ctrl(peer, &self.alive());
        }
        self.emit(&s);
    }

    /// Silences all playback (voice, app stream, voice messages). The mic is muted too while deafened, like Discord.
    pub fn set_deafened(&self, on: bool) {
        self.player.deafened.store(on, Ordering::Relaxed);
        self.tell_peer();
    }

    /// Local playback volume, 1.0 = 100%.
    pub fn set_volume(&self, stream: &str, value: f32) -> Result<(), String> {
        let gain = match stream {
            "voice" => &self.player.voice_gain,
            "app" => &self.player.app_gain,
            _ => return Err(format!("unknown stream {stream}")),
        };
        gain.store(value.clamp(0.0, 4.0).to_bits(), Ordering::Relaxed);
        Ok(())
    }

    pub fn set_mic(&self, gain: f32, auto: bool, denoise: bool) {
        self.mic.gain.store(gain.clamp(0.0, 4.0).to_bits(), Ordering::Relaxed);
        self.mic.auto.store(auto, Ordering::Relaxed);
        self.mic.denoise.store(denoise, Ordering::Relaxed);
    }

    /// None = Windows default. Switches live if in a call.
    pub fn set_input_device(&self, id: Option<String>) {
        *self.mic.device.lock().unwrap() = id;
        let mut s = self.state.lock().unwrap();
        if let (Call::Active, Some(peer)) = (s.call, s.peer) {
            self.start_mic(&mut s, peer);
        }
    }

    pub fn set_output_device(&self, id: Option<String>) {
        self.player.set_device(id);
    }

    pub fn stop_stream(&self) {
        let mut s = self.state.lock().unwrap();
        if let Some((to, stop, _)) = s.sending.take() {
            stop.store(true, Ordering::Relaxed);
            self.send_ctrl(to, &Ctrl::StreamStop);
        }
        self.emit(&s);
    }

    // ---- internals ------------------------------------------------------

    fn go_active(&self, s: &mut State, peer: SocketAddr) {
        crate::notify::clear(&self.app);
        s.call = Call::Active;
        s.since = Some(std::time::Instant::now());
        self.last_heard.store(now_ms(), Ordering::Relaxed);
        self.start_mic(s, peer);
        self.emit(s);
    }

    /// (Re)starts the voice sender with the current mic device.
    fn start_mic(&self, s: &mut State, peer: SocketAddr) {
        if let Some(old) = s.mic.take() {
            old.store(true, Ordering::Relaxed);
        }
        let stop = Arc::new(AtomicBool::new(false));
        let dev = self.mic.device.lock().unwrap().clone();
        self.spawn_sender(Source::Mic(dev), peer, stop.clone(), VOICE);
        s.mic = Some(stop);
    }

    fn end_call(&self, s: &mut State, why: End) {
        crate::notify::clear(&self.app);
        if why != End::Local {
            if let Some(peer) = s.peer {
                // Snapshot under the lock; the name lookup runs the Tailscale CLI, so notify off-thread.
                let (call, dur, at, app) = (s.call, s.since.map(|t| mmss(t.elapsed())).unwrap_or_default(), crate::notify::local_hhmm(), self.app.clone());
                std::thread::spawn(move || {
                    let name = crate::tailscale::name_of(peer.ip()).unwrap_or_else(|| peer.ip().to_string());
                    let msg = match (call, why) {
                        (Call::Active, End::Lost) => Some(("Call dropped".to_string(), format!("Lost connection to {name} · {dur} · {at}"))),
                        (Call::Active, _) => Some(("Call ended".to_string(), format!("{name} hung up · {dur} · {at}"))),
                        (Call::Incoming, _) => Some((format!("Missed call from {name}"), format!("at {at}"))),
                        (Call::Outgoing, _) => Some((format!("{name} didn't answer"), format!("Declined or busy · {at}"))),
                        (Call::Idle, _) => None,
                    };
                    if let Some((title, body)) = msg {
                        crate::notify::call_ended(app, title, body);
                    }
                });
            }
        }
        s.since = None;
        if let Some(stop) = s.mic.take() {
            stop.store(true, Ordering::Relaxed);
        }
        s.call = Call::Idle;
        s.peer = None;
        self.muted.store(false, Ordering::Relaxed);
        self.player.deafened.store(false, Ordering::Relaxed);
        (s.peer_muted, s.peer_deafened) = (false, false);
        self.player.voice.lock().unwrap().clear();
        self.emit(s);
    }

    /// Capture (mic or app) → opus → UDP, on its own thread.
    /// Capture (mic or app) → opus → UDP as `kind` (VOICE, APP or MSG), on its own thread.
    fn spawn_sender(&self, src: Source, to: SocketAddr, stop: Arc<AtomicBool>, kind: u8) {
        let sock = self.sock.try_clone().expect("socket clone");
        let app = self.app.clone();
        let muted = self.muted.clone();
        let deafened = self.player.deafened.clone();
        let mic = self.mic.clone();
        // A voice message numbers its own frames from 0; live streams keep one counter across restarts.
        let seq = if kind == MSG { Arc::new(AtomicU16::new(0)) } else { self.seq[kind as usize].clone() };
        let mut sent = 0usize;
        let stats = self.stats.clone();
        std::thread::spawn(move || {
            let (ch, mut enc) = if kind != APP {
                let mut e = Encoder::new(48_000, Channels::Mono, Application::Voip).unwrap();
                e.set_bitrate(Bitrate::Bits(48_000)).unwrap();
                (1, e)
            } else {
                let mut e = Encoder::new(48_000, Channels::Stereo, Application::Audio).unwrap();
                e.set_bitrate(Bitrate::Bits(128_000)).unwrap();
                (2, e)
            };
            let mut level = 0f32;
            let mut frames = 0u32;
            let mut out = [0u8; 1500];
            let mut agc = Agc::new();
            let mut denoiser = Denoiser::new();
            let mut buf = Vec::new();
            let r = audio::capture(&src, ch, stop, |frame| {
                if kind == VOICE && (muted.load(Ordering::Relaxed) || deafened.load(Ordering::Relaxed)) {
                    return; // peer's jitter buffer runs dry and plays silence
                }
                if kind == MSG {
                    sent += 1;
                    if sent > MSG_MAX_FRAMES {
                        return;
                    }
                }
                let frame = if kind != APP {
                    buf.clear();
                    buf.extend_from_slice(frame);
                    if mic.denoise.load(Ordering::Relaxed) {
                        denoiser.process(&mut buf);
                    }
                    let gain = f32::from_bits(mic.gain.load(Ordering::Relaxed));
                    agc.process(&mut buf, mic.auto.load(Ordering::Relaxed), gain);
                    // Level meter for the UI, ~10 updates/s.
                    level = buf.iter().fold(level, |m, x| m.max(x.abs()));
                    frames += 1;
                    if frames % 5 == 0 {
                        let _ = app.emit("mic_level", level);
                        level = 0.0;
                    }
                    &buf[..]
                } else {
                    frame
                };
                if let Ok(n) = enc.encode_float(frame, &mut out) {
                    if sock.send_to(&pack(kind, seq.fetch_add(1, Ordering::Relaxed), &out[..n]), to).is_ok() {
                        match kind {
                            VOICE => stats.sent_voice.fetch_add(1, Ordering::Relaxed),
                            APP => stats.sent_app.fetch_add(1, Ordering::Relaxed),
                            _ => 0,
                        };
                    }
                }
            });
            if let Err(e) = r {
                let _ = app.emit("error", format!("capture failed: {e}"));
            }
        });
    }

    fn recv_loop(&self) {
        let mut voice_dec = Decoder::new(48_000, Channels::Mono).unwrap();
        let mut app_dec = Decoder::new(48_000, Channels::Stereo).unwrap();
        let mut last = [0u16; 3]; // last seq per kind, to drop late packets
        let mut buf = [0u8; 1500];
        let mut pcm = vec![0f32; FRAME * 2 * 6]; // room for up to 120 ms
        let (mut peer_peak, mut peer_n) = (0f32, 0u32);
        loop {
            let Ok((n, from)) = self.sock.recv_from(&mut buf) else { continue };
            let Some((kind, seq, payload)) = unpack(&buf[..n]) else { continue };
            if kind == CTRL {
                if let Ok(c) = serde_json::from_slice::<Ctrl>(payload) {
                    self.on_ctrl(from, c, &mut last);
                }
                continue;
            }
            if kind == MSG {
                if let Some((src, _, frames)) = self.inbox.lock().unwrap().as_mut() {
                    if *src == from && frames.len() < MSG_MAX_FRAMES {
                        frames.push((seq, payload.to_vec()));
                    }
                }
                continue;
            }
            // ponytail: late/reordered packets are dropped, no PLC/FEC; add decoder FEC if loss is audible.
            let k = kind as usize;
            if k >= last.len() {
                continue;
            }
            // Drop only slightly-late packets (reordering). A big backwards jump means the
            // sender restarted its counter (older versions did on mic switch): accept it.
            let d = seq.wrapping_sub(last[k]) as i16;
            if last[k] != 0 && d <= 0 && d > -100 {
                self.stats.ignored.fetch_add(1, Ordering::Relaxed);
                continue;
            }
            let s = self.state.lock().unwrap();
            if kind == VOICE && s.call == Call::Active && s.peer == Some(from) {
                drop(s);
                last[k] = seq;
                self.last_heard.store(now_ms(), Ordering::Relaxed);
                self.stats.recv_voice.fetch_add(1, Ordering::Relaxed);
                if let Ok(n) = voice_dec.decode_float(payload, &mut pcm, false) {
                    self.player.voice.lock().unwrap().push(&pcm[..n]);
                    // Their level for the call visualizer, ~10 updates/s.
                    peer_peak = pcm[..n].iter().fold(peer_peak, |m, x| m.max(x.abs()));
                    peer_n += 1;
                    if peer_n % 5 == 0 {
                        let _ = self.app.emit("peer_level", peer_peak);
                        peer_peak = 0.0;
                    }
                }
            } else if kind == APP && s.receiving.as_ref().is_some_and(|(src, _)| *src == from) {
                drop(s);
                last[k] = seq;
                self.stats.recv_app.fetch_add(1, Ordering::Relaxed);
                if let Ok(n) = app_dec.decode_float(payload, &mut pcm, false) {
                    self.player.app.lock().unwrap().push(&pcm[..n * 2]);
                }
            } else {
                self.stats.ignored.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    /// Decodes a finished voice message in order and queues it for playback.
    fn play_message(&self, from: SocketAddr, mut frames: Vec<(u16, Vec<u8>)>) {
        let (clip, app) = (self.player.clip.clone(), self.app.clone());
        std::thread::spawn(move || {
            // Stragglers may still be in flight behind MsgEnd; they're dropped (ponytail: no resend).
            frames.sort_by_key(|(seq, _)| *seq);
            let Ok(mut dec) = Decoder::new(48_000, Channels::Mono) else { return };
            let mut pcm = vec![0f32; FRAME * 6];
            let mut out = Vec::with_capacity(frames.len() * FRAME);
            for (_, f) in &frames {
                if let Ok(n) = dec.decode_float(f, &mut pcm, false) {
                    out.extend_from_slice(&pcm[..n]);
                }
            }
            if out.is_empty() {
                return;
            }
            let secs = out.len() as f32 / 48_000.0;
            clip.lock().unwrap().extend(out);
            let _ = app.emit("voice_msg", VoiceMsg { peer: from.ip().to_string(), secs });
            let name = crate::tailscale::name_of(from.ip()).unwrap_or_else(|| from.ip().to_string());
            crate::notify::info(&app, &format!("Voice message from {name}"), &format!("{secs:.0} s, playing now"));
        });
    }

    /// During a call: say we're alive every HEARTBEAT_MS, and drop the call if the peer went silent.
    fn heartbeat_loop(&self) {
        loop {
            std::thread::sleep(std::time::Duration::from_millis(HEARTBEAT_MS));
            let mut s = self.state.lock().unwrap();
            let (Call::Active, Some(peer)) = (s.call, s.peer) else { continue };
            self.send_ctrl(peer, &self.alive());
            if now_ms().saturating_sub(self.last_heard.load(Ordering::Relaxed)) > HEARTBEAT_TIMEOUT_MS {
                self.end_call(&mut s, End::Lost);
            }
        }
    }

    fn on_ctrl(&self, from: SocketAddr, c: Ctrl, last: &mut [u16; 3]) {
        match c {
            Ctrl::Chat { id, text } => {
                self.send_ctrl(from, &Ctrl::ChatAck { id });
                let mut seen = self.seen.lock().unwrap();
                if seen.contains(&id) {
                    return; // a retry of something we already showed
                }
                seen.push_back(id);
                if seen.len() > 256 {
                    seen.pop_front();
                }
                drop(seen);
                let _ = self.app.emit("chat", ChatIn { id, peer: from.ip().to_string(), text: text.clone(), ts: now_ms() });
                crate::notify::chat(self.app.clone(), from, text);
                return;
            }
            Ctrl::ChatAck { id } => {
                self.acked.lock().unwrap().insert(id);
                return;
            }
            Ctrl::MsgStart { id } => {
                *self.inbox.lock().unwrap() = Some((from, id, Vec::new()));
                return;
            }
            Ctrl::MsgEnd { id } => {
                let mut inbox = self.inbox.lock().unwrap();
                if inbox.as_ref().is_some_and(|(src, i, _)| *src == from && *i == id) {
                    let (_, _, frames) = inbox.take().unwrap();
                    drop(inbox);
                    self.play_message(from, frames);
                }
                return;
            }
            _ => {}
        }
        let mut s = self.state.lock().unwrap();
        if s.peer == Some(from) {
            self.last_heard.store(now_ms(), Ordering::Relaxed);
        }
        match c {
            Ctrl::Call if s.call == Call::Idle => {
                s.call = Call::Incoming;
                s.peer = Some(from);
                last[VOICE as usize] = 0;
                self.emit(&s);
                crate::notify::incoming_call(self.app.clone(), from);
            }
            Ctrl::Call => self.send_ctrl(from, &Ctrl::Hangup), // busy
            Ctrl::Accept if s.call == Call::Outgoing && s.peer == Some(from) => {
                last[VOICE as usize] = 0;
                self.go_active(&mut s, from);
            }
            Ctrl::Hangup if s.peer == Some(from) => self.end_call(&mut s, End::Peer),
            Ctrl::Alive { muted, deafened } if s.peer == Some(from) && (s.peer_muted, s.peer_deafened) != (muted, deafened) => {
                (s.peer_muted, s.peer_deafened) = (muted, deafened);
                self.emit(&s);
            }
            Ctrl::StreamStart { name } => {
                s.receiving = Some((from, name));
                last[APP as usize] = 0;
                self.player.app.lock().unwrap().clear();
                self.emit(&s);
            }
            Ctrl::StreamStop if s.receiving.as_ref().is_some_and(|(src, _)| *src == from) => {
                s.receiving = None;
                self.player.app.lock().unwrap().clear();
                self.emit(&s);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::Jitter;

    #[test]
    fn call_length_format() {
        use std::time::Duration;
        assert_eq!(mmss(Duration::from_secs(0)), "0:00");
        assert_eq!(mmss(Duration::from_secs(252)), "4:12");
        assert_eq!(mmss(Duration::from_secs(3_725)), "1:02:05");
        // 0.0.2 sends a bare alive; it must still parse (as unmuted) both ways.
        assert_eq!(serde_json::from_str::<Ctrl>(r#"{"t":"alive"}"#).unwrap(), Ctrl::Alive { muted: false, deafened: false });
        let c = Ctrl::Alive { muted: true, deafened: false };
        assert_eq!(serde_json::from_slice::<Ctrl>(&serde_json::to_vec(&c).unwrap()).unwrap(), c);
        // and 0.0.2 (unit Alive) must still read the new one as a heartbeat, or it drops the call.
        #[derive(Deserialize, Debug, PartialEq)]
        #[serde(tag = "t", rename_all = "snake_case")]
        enum Old { Alive }
        assert_eq!(serde_json::from_slice::<Old>(&serde_json::to_vec(&c).unwrap()).unwrap(), Old::Alive);
    }

    #[test]
    fn packet_ctrl_opus_jitter() {
        // framing
        let p = pack(APP, 513, b"hi");
        assert_eq!(unpack(&p), Some((APP, 513, &b"hi"[..])));
        assert_eq!(unpack(&[1, 2]), None);

        // control JSON round-trip
        for c in [Ctrl::StreamStart { name: "Spotify".into() }, Ctrl::Chat { id: 1_733_000_000_000_123, text: "hi 👋".into() }] {
            assert_eq!(serde_json::from_slice::<Ctrl>(&serde_json::to_vec(&c).unwrap()).unwrap(), c);
        }

        // peer parsing
        assert_eq!(parse_peer("100.64.0.2").unwrap().port(), DEFAULT_PORT);
        assert_eq!(parse_peer("127.0.0.1:47001").unwrap().port(), 47001);
        assert!(parse_peer("nope").is_err());

        // opus stereo round-trip of a 440 Hz sine keeps energy
        let mut enc = Encoder::new(48_000, Channels::Stereo, Application::Audio).unwrap();
        let mut dec = Decoder::new(48_000, Channels::Stereo).unwrap();
        let sine: Vec<f32> = (0..FRAME).flat_map(|i| {
            let v = (i as f32 * 440.0 * std::f32::consts::TAU / 48_000.0).sin() * 0.5;
            [v, v]
        }).collect();
        let mut pkt = [0u8; 1500];
        let mut pcm = vec![0f32; FRAME * 2];
        let mut n_out = 0;
        for _ in 0..5 {
            let n = enc.encode_float(&sine, &mut pkt).unwrap();
            n_out = dec.decode_float(&pkt[..n], &mut pcm, false).unwrap();
        }
        assert_eq!(n_out, FRAME);
        let rms = (pcm.iter().map(|x| x * x).sum::<f32>() / pcm.len() as f32).sqrt();
        assert!(rms > 0.2, "rms {rms}");

        // AGC: a quiet tone (-40 dBFS-ish) gets lifted a lot, never past full scale
        let mut agc = Agc::new();
        let quiet: Vec<f32> = (0..FRAME).map(|i| (i as f32 * 0.06).sin() * 0.014).collect();
        let mut f = quiet.clone();
        for _ in 0..100 {
            f.copy_from_slice(&quiet);
            agc.process(&mut f, true, 1.0);
        }
        let peak = f.iter().fold(0f32, |m, x| m.max(x.abs()));
        assert!(peak > 0.1 && peak <= 1.0, "agc peak {peak}");
        assert!(audio::soft_clip(5.0) <= 1.0 && audio::soft_clip(0.5) == 0.5);

        // RNNoise: processes a 20 ms frame in place, output stays finite and in range
        let mut dn = Denoiser::new();
        let mut f: Vec<f32> = (0..FRAME).map(|i| (i as f32 * 0.05).sin() * 0.3).collect();
        for _ in 0..10 {
            dn.process(&mut f);
        }
        assert!(f.iter().all(|x| x.is_finite() && x.abs() <= 1.5));
        // ...and it actually suppresses steady noise (white noise, fixed-seed LCG)
        let mut seed = 12345u32;
        let mut noise = || { seed = seed.wrapping_mul(1664525).wrapping_add(1013904223); (seed >> 8) as f32 / (1u32 << 24) as f32 * 0.1 - 0.05 };
        let rms = |v: &[f32]| (v.iter().map(|x| x * x).sum::<f32>() / v.len() as f32).sqrt();
        let mut dn = Denoiser::new();
        let (mut rin, mut rout) = (0.0, 0.0);
        for i in 0..100 {
            let mut f: Vec<f32> = (0..FRAME).map(|_| noise()).collect();
            let before = rms(&f);
            dn.process(&mut f);
            if i >= 50 { rin += before; rout += rms(&f); }
        }
        assert!(rout < rin * 0.6, "noise only reduced to {:.0}%", rout / rin * 100.0);

        // jitter: silent until primed (60 ms), then plays
        let mut j = Jitter::new(1);
        j.push(&vec![0.5; FRAME * 2]); // 40 ms
        assert_eq!(j.pop(), (0.0, 0.0));
        j.push(&vec![0.5; FRAME]); // 60 ms
        assert_eq!(j.pop(), (0.5, 0.5));
    }
}
