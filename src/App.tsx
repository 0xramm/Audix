import { useEffect, useRef, useState, type CSSProperties, type MutableRefObject, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { getVersion } from "@tauri-apps/api/app";
import "./App.css";

type Call = "idle" | "outgoing" | "incoming" | "active";
type Snap = { call: Call; peer: string | null; sending: string | null; receiving: string | null; muted: boolean; deafened: boolean; peer_muted: boolean; peer_deafened: boolean };
type AudioApp = { pid: number; name: string; playing: boolean };
type Peer = { name: string; ip: string; os: string; owner: string; online: boolean; direct: boolean; relay: string };
type TsStatus = { state: string; tailnet: string; me: Peer | null; peers: Peer[] };
type Device = { id: string; name: string };
type Stats = { sent_voice: number; sent_app: number; recv_voice: number; recv_app: number; ignored: number };
type Tab = "call" | "stream" | "settings";
type WaveMode = "off" | "ring" | "live";

const TABS = ["call", "stream", "settings"] as const;
const IP_RE = /(\d+\.\d+\.\d+\.\d+)(:\d+)?/g;
const ipOf = (addr: string | null | undefined) => (addr ?? "").split(":")[0];
const fmt = (n: number) => n.toLocaleString();
/** The app name repeated round the record's grooves, about one lap. */
const ringText = (name: string) => `${name.toUpperCase()}  ·  `.repeat(Math.max(1, Math.floor(30 / (name.length + 5))));
const mmss = (s: number) => `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;

// Chat was removed; drop any history an older build left behind.
try { localStorage.removeItem("chats-v1"); localStorage.removeItem("unread-v1"); } catch {}

// ---- icons ----------------------------------------------------------------

const PHONE =
  "M22 16.92v3a2 2 0 0 1-2.18 2 19.79 19.79 0 0 1-8.63-3.07 19.5 19.5 0 0 1-6-6 19.79 19.79 0 0 1-3.07-8.67A2 2 0 0 1 4.11 2h3a2 2 0 0 1 2 1.72c.13.96.36 1.9.7 2.81a2 2 0 0 1-.45 2.11L8.09 9.91a16 16 0 0 0 6 6l1.27-1.27a2 2 0 0 1 2.11-.45c.9.34 1.85.57 2.81.7A2 2 0 0 1 22 16.92z";

const ICONS = {
  phone: <path d={PHONE} />,
  hangup: <path transform="rotate(135 12 12)" d={PHONE} />,
  mic: <><rect x="9" y="2" width="6" height="12" rx="3" /><path d="M19 10v2a7 7 0 0 1-14 0v-2M12 19v3" /></>,
  micOff: <><rect x="9" y="2" width="6" height="12" rx="3" /><path d="M19 10v2a7 7 0 0 1-14 0v-2M12 19v3M3 3l18 18" /></>,
  speaker: <><path d="M11 5 6 9H2v6h4l5 4V5z" /><path d="M15.54 8.46a5 5 0 0 1 0 7.07M19.07 4.93a10 10 0 0 1 0 14.14" /></>,
  speakerOff: <><path d="M11 5 6 9H2v6h4l5 4V5z" /><path d="M23 9l-6 6M17 9l6 6" /></>,
  music: <><path d="M9 18V5l12-2v13" /><circle cx="6" cy="18" r="3" /><circle cx="18" cy="16" r="3" /></>,
  gear: <><circle cx="12" cy="12" r="3" /><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06A1.65 1.65 0 0 0 4.68 15a1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06A1.65 1.65 0 0 0 9 4.68a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06A1.65 1.65 0 0 0 19.4 9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z" /></>,
  refresh: <><path d="M21 12a9 9 0 1 1-2.64-6.36L21 8" /><path d="M21 3v5h-5" /></>,
  pulse: <path d="M22 12h-4l-3 9L9 3l-3 9H2" />,
  x: <path d="M18 6 6 18M6 6l12 12" />,
} satisfies Record<string, ReactNode>;
type IconName = keyof typeof ICONS;

function Icon({ name, size = 18 }: { name: IconName; size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      {ICONS[name]}
    </svg>
  );
}

// ---- small components -----------------------------------------------------

/** useState that survives restarts (localStorage, best effort). */
function usePersist<T>(key: string, init: T) {
  const [v, setV] = useState<T>(() => {
    try {
      const raw = localStorage.getItem(key);
      return raw === null ? init : (JSON.parse(raw) as T);
    } catch {
      return init;
    }
  });
  useEffect(() => {
    try { localStorage.setItem(key, JSON.stringify(v)); } catch {}
  }, [key, v]);
  return [v, setV] as const;
}

/** `live` switches go lime when on (something is being sent); settings switches go purple. */
function Switch({ on, onChange, label, disabled, live }: { on: boolean; onChange: (v: boolean) => void; label: string; disabled?: boolean; live?: boolean }) {
  return (
    <button type="button" role="switch" aria-checked={on} aria-label={label} className={"switch" + (live ? " live" : "")} disabled={disabled} onClick={() => onChange(!on)}>
      <span className="knob" />
    </button>
  );
}

function Slider({ label, value, onChange }: { label: string; value: number; onChange: (v: number) => void }) {
  return (
    <label className="slider">
      <span className="slider-top"><span>{label}</span><output>{value}%</output></span>
      <input type="range" min={0} max={300} step={5} value={value} style={{ "--fill": `${value / 3}%` } as CSSProperties} onChange={(e) => onChange(+e.target.value)} />
    </label>
  );
}

function DevicePicker({ label, input }: { label: string; input: boolean }) {
  const [list, setList] = useState<Device[]>([]);
  const [id, setId] = usePersist(input ? "dev-in" : "dev-out", "");
  useEffect(() => { invoke<Device[]>("list_devices", { input }).then(setList).catch(() => {}); }, [input]);
  useEffect(() => { invoke("set_device", { input, id }).catch(() => {}); }, [input, id]);
  return (
    <label className="field">
      <span>{label}</span>
      <select value={id} onChange={(e) => setId(e.target.value)}>
        <option value="">Windows default</option>
        {list.map((d) => <option key={d.id} value={d.id}>{d.name}</option>)}
        {id && list.length > 0 && !list.some((d) => d.id === id) && <option value={id}>(disconnected device)</option>}
      </select>
    </label>
  );
}

function Row({ title, hint, on, children }: { title: string; hint?: string; on?: boolean; children?: ReactNode }) {
  return (
    <div className="set-row">
      <span className="set-text"><b>{on !== undefined && <span className={"mark" + (on ? " set" : " avail")} aria-hidden="true" />}{title}</b>{hint && <small>{hint}</small>}</span>
      {children}
    </div>
  );
}

/**
 * The call window: you on the left (lime), them on the right (lilac), mirrored around a centre line.
 * Each side is a filled envelope plus four strands, pinned at the edge and the centre, scaled by live levels.
 */
function Waves({ mine, theirs, muted, mode }: { mine: MutableRefObject<number>; theirs: MutableRefObject<number>; muted: boolean; mode: WaveMode }) {
  const ref = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const c = ref.current;
    const ctx = c?.getContext("2d");
    if (!c || !ctx) return;
    const still = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    const ME = "200,245,66", THEM = "184,155,255";
    let raf = 0, t = 0;
    const amp = { me: 0, them: 0 };
    // freq, speed, phase, alpha, width
    const strands: [number, number, number, number, number][] = [
      [1.0, 1.0, 0.0, 0.95, 2.2],
      [1.6, 1.4, 1.9, 0.5, 1.4],
      [2.4, 1.9, 0.8, 0.32, 1.1],
      [0.7, 0.6, 2.6, 0.24, 1.0],
    ];
    const draw = () => {
      const dpr = window.devicePixelRatio || 1;
      const w = c.clientWidth, h = c.clientHeight, mid = h / 2, half = w / 2;
      if (c.width !== Math.round(w * dpr) || c.height !== Math.round(h * dpr)) { c.width = Math.round(w * dpr); c.height = Math.round(h * dpr); }
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.clearRect(0, 0, w, h);

      // Levels arrive ~10x/s as peaks: ease toward them and let them decay between updates.
      const target = (v: number) => Math.min(1, v * 4);
      const live = mode === "live";
      amp.me += ((live && !muted ? target(mine.current) : 0) - amp.me) * 0.14;
      amp.them += ((live ? target(theirs.current) : 0) - amp.them) * 0.14;
      mine.current *= 0.96;
      theirs.current *= 0.96;
      if (!still) t += mode === "off" ? 0.01 : 0.045;
      const base = mode === "ring" ? 0.22 : mode === "live" ? 0.05 : 0.03;

      // k runs 0 at the outer edge to 1 at the centre line, so both sides mirror.
      const y = (k: number, a: number, [f, s, p]: (typeof strands)[number]) =>
        mid + Math.sin(k * f * Math.PI * 2 + t * s + p) * a * Math.sin(Math.PI * k) ** 2 * h * 0.44;
      const side = (a: number, rgb: string, right: boolean) => {
        const X = (k: number) => (right ? w - k * half : k * half);
        const steps = Math.max(24, Math.round(half / 2));
        if (mode !== "off") {
          ctx.beginPath();
          for (let i = 0; i <= steps; i++) ctx.lineTo(X(i / steps), y(i / steps, a, strands[0]));
          for (let i = steps; i >= 0; i--) ctx.lineTo(X(i / steps), mid - (y(i / steps, a, strands[0]) - mid) * 0.5);
          ctx.closePath();
          ctx.fillStyle = `rgba(${rgb},${0.08 + a * 0.14})`;
          ctx.fill();
        }
        strands.forEach((s) => {
          ctx.beginPath();
          for (let i = 0; i <= steps; i++) {
            const px = X(i / steps), py = y(i / steps, a, s);
            if (i === 0) ctx.moveTo(px, py); else ctx.lineTo(px, py);
          }
          ctx.strokeStyle = `rgba(${rgb},${mode === "off" ? s[3] * 0.4 : s[3]})`;
          ctx.lineWidth = s[4];
          ctx.stroke();
        });
      };
      side(base + amp.me, ME, false);
      side(base + amp.them, THEM, true);
      ctx.fillStyle = "rgba(200,245,66,.28)";
      ctx.fillRect(half - 0.5, 10, 1, h - 20);
      raf = requestAnimationFrame(draw);
    };
    draw();
    return () => cancelAnimationFrame(raf);
  }, [muted, mode]);
  return <canvas ref={ref} className="waves" aria-hidden="true" />;
}

/** Our own title bar (the native one is off): drag anywhere on it, double-click to maximize, traffic lights on the left. */
function TitleBar() {
  const [focused, setFocused] = useState(true);
  useEffect(() => {
    const w = getCurrentWindow();
    const un = w.onFocusChanged(({ payload }) => setFocused(payload));
    return () => { un.then((f) => f()); };
  }, []);
  const w = getCurrentWindow();
  return (
    <header className={"titlebar" + (focused ? "" : " blur")} data-tauri-drag-region>
      <div className="lights">
        {/* Close hides to the tray (see on_window_event in lib.rs), so calls still ring. */}
        <button className="light close" onClick={() => w.close()} aria-label="Close to tray" title="Close to tray">
          <svg viewBox="0 0 10 10" aria-hidden="true"><path d="M3 3l4 4M7 3l-4 4" /></svg>
        </button>
        <button className="light min" onClick={() => w.minimize()} aria-label="Minimize" title="Minimize">
          <svg viewBox="0 0 10 10" aria-hidden="true"><path d="M2.5 5h5" /></svg>
        </button>
        <button className="light max" onClick={() => w.toggleMaximize()} aria-label="Maximize" title="Maximize">
          <svg viewBox="0 0 10 10" aria-hidden="true"><path d="M3 6.6V3h3.6M7 3.4V7H3.4" /></svg>
        </button>
      </div>
      <span className="title">
        {/* the Lens mark: two PCs, the shared space is the call (branding/logo/svg/audix-mark.svg) */}
        <svg viewBox="0 0 64 64" width="15" height="15" aria-hidden="true">
          <path d="M32 19.31 A15 15 0 0 1 32 44.69 A15 15 0 0 1 32 19.31 Z" fill="#2a1650" />
          <circle cx="24" cy="32" r="15" fill="none" stroke="#7a3fe0" strokeWidth="5" />
          <circle cx="40" cy="32" r="15" fill="none" stroke="#7a3fe0" strokeWidth="5" />
        </svg>
        Audix
      </span>
    </header>
  );
}

// ---- app ------------------------------------------------------------------

export default function App() {
  const [savedTab, setTab] = usePersist<Tab>("tab", "call");
  const tab: Tab = TABS.includes(savedTab) ? savedTab : "call";
  const [peer, setPeer] = usePersist("peer-ip", "");
  const [manualIp, setManualIp] = useState("");
  const [snap, setSnap] = useState<Snap>({ call: "idle", peer: null, sending: null, receiving: null, muted: false, deafened: false, peer_muted: false, peer_deafened: false });
  const [apps, setApps] = useState<AudioApp[]>([]);
  const [err, setErr] = useState("");
  const [ts, setTs] = useState<TsStatus | null>(null);
  const [tsErr, setTsErr] = useState("");
  const [ping, setPing] = useState("");
  const myLevel = useRef(0);
  const peerLevel = useRef(0);
  const [privacy, setPrivacy] = usePersist("privacy", true);
  const [stats, setStats] = useState<Stats | null>(null);
  const [silent, setSilent] = useState(false);
  const lastRecv = useRef({ n: -1, at: 0 });
  const [callStart, setCallStart] = useState(0);
  const [now, setNow] = useState(Date.now());

  // audio settings (applied on start, remembered)
  const [voice, setVoice] = usePersist("vol-voice", 100);
  const [stream, setStream] = usePersist("vol-app", 100);
  const [boost, setBoost] = usePersist("mic-boost", 100);
  const [auto, setAuto] = usePersist("mic-auto", true);
  const [denoise, setDenoise] = usePersist("mic-denoise", true);
  useEffect(() => { invoke("set_volume", { stream: "voice", value: voice / 100 }).catch(() => {}); }, [voice]);
  useEffect(() => { invoke("set_volume", { stream: "app", value: stream / 100 }).catch(() => {}); }, [stream]);
  useEffect(() => { invoke("set_mic", { gain: boost / 100, auto, denoise }).catch(() => {}); }, [boost, auto, denoise]);
  useEffect(() => { invoke("set_privacy", { on: privacy }).catch((e) => setErr(String(e))); }, [privacy]);
  const [autostart, setAutostart] = usePersist("autostart", true);
  useEffect(() => { invoke("set_autostart", { on: autostart }).catch((e) => setErr(String(e))); }, [autostart]);

  const peers = ts?.peers ?? [];
  const sel = peers.find((p) => p.ip === peer);
  const nameOf = (ip: string) => peers.find((p) => p.ip === ip)?.name ?? ip;
  const named = (text: string | null | undefined) => (text ?? "").replace(IP_RE, (m, ip) => peers.find((p) => p.ip === ip)?.name ?? m);

  const run = (cmd: string, args?: Record<string, unknown>) =>
    invoke(cmd, args).then(() => setErr("")).catch((e) => setErr(String(e)));
  const loadApps = () => invoke<AudioApp[]>("list_apps").then(setApps).catch((e) => setErr(String(e)));
  const loadTs = () =>
    invoke<TsStatus>("tailscale_status").then((s) => { setTs(s); setTsErr(""); }).catch((e) => setTsErr(String(e)));
  const doPing = (ip: string) => {
    setPing("Pinging…");
    invoke<string>("ping_peer", { ip }).then(setPing).catch((e) => setPing(String(e)));
  };

  useEffect(() => {
    const un = [
      listen<Snap>("state", (e) => setSnap(e.payload)),
      listen<string>("error", (e) => setErr(e.payload)),
      listen<number>("mic_level", (e) => { myLevel.current = Math.max(myLevel.current, e.payload); }),
      listen<number>("peer_level", (e) => { peerLevel.current = Math.max(peerLevel.current, e.payload); }),
      listen<{ peer: string; secs: number }>("voice_msg", ({ payload: m }) => setHeard({ peer: m.peer, until: Date.now() + m.secs * 1000 + 500 })),
    ];
    invoke("refresh").catch(() => {});
    loadApps();
    loadTs();
    const t = setInterval(loadTs, 15000);
    return () => { clearInterval(t); un.forEach((p) => p.then((f) => f())); };
  }, []);

  // Packet counters + the "nothing arriving" check.
  useEffect(() => {
    lastRecv.current = { n: -1, at: Date.now() };
    const t = setInterval(() => {
      setNow(Date.now());
      invoke<Stats>("stats").then((st) => {
        setStats(st);
        if (st.recv_voice !== lastRecv.current.n) lastRecv.current = { n: st.recv_voice, at: Date.now() };
      }).catch(() => {});
    }, 1000);
    return () => clearInterval(t);
  }, []);

  useEffect(() => {
    if (snap.call === "active") { setCallStart(Date.now()); lastRecv.current.at = Date.now(); }
    else setSilent(false);
  }, [snap.call]);
  // A muted peer sends no voice on purpose: not a network problem. Restart the clock when they unmute.
  const peerQuiet = snap.peer_muted || snap.peer_deafened;
  useEffect(() => { lastRecv.current.at = Date.now(); }, [peerQuiet]);
  useEffect(() => { setSilent(snap.call === "active" && !peerQuiet && now - lastRecv.current.at > 4000); }, [now, snap.call, peerQuiet]);
  useEffect(() => setPing(""), [peer]);
  // Latency for the status line: ping the chosen machine on selection and every 30 s while it is online.
  const [lat, setLat] = useState("");
  const selOnline = !!sel?.online;
  useEffect(() => {
    setLat("");
    if (!peer || !selOnline) return;
    const measure = () => invoke<string>("ping_peer", { ip: peer }).then((r) => setLat(/in ([\d.]+)\s*ms/.exec(r)?.[1] ?? "")).catch(() => setLat(""));
    measure();
    const t = setInterval(measure, 30000);
    return () => clearInterval(t);
  }, [peer, selOnline]);
  useEffect(() => {
    if (!ping || ping === "Pinging…") return;
    const t = setTimeout(() => setPing(""), 8000);
    return () => clearTimeout(t);
  }, [ping]);
  useEffect(() => {
    if (!err) return;
    const t = setTimeout(() => setErr(""), 7000);
    return () => clearTimeout(t);
  }, [err]);

  const pick = (ip: string) => { setPeer(ip); setTab("call"); };
  const [version, setVersion] = useState("0.0.1");
  useEffect(() => { getVersion().then(setVersion).catch(() => {}); }, []); // from tauri.conf.json

  // Hold-to-talk: record while held, the peer plays it on release. Only outside calls.
  const [talking, setTalking] = useState(0); // start time, 0 = not recording
  const [heard, setHeard] = useState<{ peer: string; until: number } | null>(null);
  const startTalk = () => {
    if (talking || !peer) return;
    setTalking(Date.now());
    invoke("ptt_start", { peer }).catch((e) => { setErr(String(e)); setTalking(0); });
  };
  const stopTalk = () => {
    if (!talking) return;
    setTalking(0);
    invoke("ptt_stop").catch(() => {});
  };
  useEffect(() => { if (talking && now - talking > 60_000) stopTalk(); }, [now, talking]); // backend also caps at 60 s
  useEffect(() => { if (heard && now > heard.until) setHeard(null); }, [now, heard]);

  const me = ts?.me;
  const callIp = ipOf(snap.peer);
  const callHere = snap.call !== "idle" && callIp === peer;
  const otherCall = snap.call !== "idle" && !callHere;
  const [streamingName, streamingTo] = snap.sending?.split(" → ") ?? [];
  const peerName = sel?.name ?? (peer || "No machine");
  const callSecs = snap.call === "active" ? Math.max(0, Math.floor((now - callStart) / 1000)) : 0;
  const statusOf = (p: Peer) => (p.online ? (p.direct ? "Online · direct" : `Online · relay ${p.relay}`) : "Offline");
  const peerSub = ping || (sel ? statusOf(sel) + (sel.online && lat ? ` · ${Math.round(+lat)} ms` : "") : peer ? `Manual address · ${peer}` : tsErr ? "Tailscale unavailable" : "Not connected");
  const canCall = !!peer && snap.call === "idle" && (!sel || sel.online);
  const ringElsewhere = snap.call === "incoming" && !(tab === "call" && callIp === peer);
  const callLabel = snap.call === "active" ? mmss(callSecs) : snap.call === "incoming" ? "Incoming call" : snap.call === "outgoing" ? "Ringing…" : "";

  // ---- call tab: the stage (who, live audio, controls) + machine list ----
  const callView = (
    <div className="scroll">
      <section className={"stage" + (callHere ? " is-" + snap.call : "")} aria-label="Call">
        <div className="stage-top">
          <span className="status">
            <span className={"mark" + (callHere && snap.call === "active" ? " on" : sel?.online ? " avail" : "")} aria-hidden="true" />
            <span className={ping || heard ? "ping" : ""}>{heard ? `Voice message from ${nameOf(heard.peer)}` : peerSub}</span>
          </span>
          {callHere ? <span className={"timer" + (snap.call === "active" ? " num" : "")}>{callLabel}</span> : (
            <button className="icon-btn on-panel" onClick={() => peer && doPing(peer)} disabled={!sel?.online} aria-label="Ping" title="Ping">
              <Icon name="pulse" size={17} />
            </button>
          )}
        </div>

        <h1>{peerName}</h1>
        {peer && <p className="pair">You <span aria-hidden="true">↔</span> {peerName}</p>}

        <div className="window">
          <Waves mine={myLevel} theirs={peerLevel} muted={snap.muted || snap.deafened} mode={talking ? "live" : !callHere ? "off" : snap.call === "active" ? "live" : "ring"} />
          <span className={"win-label l" + ((callHere && snap.call === "active" && !snap.muted && !snap.deafened) || talking ? " live" : "")}>{talking ? <>Recording · <span className="num">{mmss(Math.max(0, Math.floor((now - talking) / 1000)))}</span></> : <>You{callHere ? (snap.deafened ? " · deafened" : snap.muted ? " · muted" : "") : ""}</>}</span>
          <span className={"win-label r" + (callHere && snap.call === "active" && !peerQuiet ? " live" : "")}>{peer ? peerName : ""}{callHere && snap.call === "active" ? (snap.peer_deafened ? " · deafened" : snap.peer_muted ? " · muted" : "") : ""}</span>
        </div>

        {callHere && snap.call === "active" && stats && (
          <p className="num packets" title="Voice packets sent / received">
            ↑ {fmt(stats.sent_voice)} <span className={silent ? "bad" : ""}>↓ {fmt(stats.recv_voice)}</span>
          </p>
        )}
        {callHere && snap.call === "active" && peerQuiet && <p className="packets">{peerName} {snap.peer_deafened ? "deafened: they can't hear you and their mic is off" : "muted their mic"}.</p>}
        {silent && callHere && <p className="warn" role="alert">No audio is arriving from {peerName}. Windows Firewall is probably blocking Audix: allow it in Windows Security, or reinstall with the latest installer.</p>}

        <div className="stage-actions">
          {!callHere && (
            <button className="btn primary" onClick={() => run("call", { peer })} disabled={!canCall}>
              <Icon name="phone" /> {peer ? (sel && !sel.online ? `${peerName} is offline` : `Call ${peerName}`) : "Choose a machine below"}
            </button>
          )}
          {snap.call === "idle" && (
            <button
              className={"btn glass talk" + (talking ? " on" : "")}
              disabled={!canCall}
              aria-label={`Hold to send a voice message to ${peerName}`}
              title="Hold to talk"
              aria-pressed={!!talking}
              onPointerDown={(e) => { if (e.button === 0) { e.currentTarget.setPointerCapture(e.pointerId); startTalk(); } }}
              onPointerUp={stopTalk}
              onPointerCancel={stopTalk}
              onLostPointerCapture={stopTalk}
              onKeyDown={(e) => { if ((e.key === " " || e.key === "Enter") && !e.repeat) { e.preventDefault(); startTalk(); } }}
              onKeyUp={(e) => { if (e.key === " " || e.key === "Enter") stopTalk(); }}
              onContextMenu={(e) => e.preventDefault()}
            >
              <Icon name="mic" />
            </button>
          )}
          {callHere && snap.call === "outgoing" && <button className="btn danger" onClick={() => run("hangup")}><Icon name="hangup" /> Cancel</button>}
          {callHere && snap.call === "incoming" && (
            <>
              <button className="btn danger" onClick={() => run("hangup")}><Icon name="x" /> Decline</button>
              <button className="btn primary" onClick={() => run("accept")}><Icon name="phone" /> Accept</button>
            </>
          )}
          {callHere && snap.call === "active" && (
            <>
              <button className={"btn glass icon" + (snap.muted || snap.deafened ? " on" : "")} onClick={() => run("set_muted", { muted: !snap.muted })} disabled={snap.deafened} aria-pressed={snap.muted || snap.deafened} aria-label={snap.muted ? "Unmute" : "Mute"} title={snap.muted ? "Unmute" : "Mute"}>
                <Icon name={snap.muted || snap.deafened ? "micOff" : "mic"} />
              </button>
              <button className={"btn glass icon" + (snap.deafened ? " on" : "")} onClick={() => run("set_deafened", { on: !snap.deafened })} aria-pressed={snap.deafened} aria-label={snap.deafened ? "Undeafen" : "Deafen"} title={snap.deafened ? "Undeafen" : "Deafen"}>
                <Icon name={snap.deafened ? "speakerOff" : "speaker"} />
              </button>
              <button className="btn danger" onClick={() => run("hangup")}><Icon name="hangup" /> Hang up</button>
            </>
          )}
        </div>
      </section>

      <div className="pad">
        {otherCall && (
          <div className="notice">
            <span>In a call with <b>{nameOf(callIp)}</b></span>
            <button className="btn ghost sm" onClick={() => pick(callIp)}>Open</button>
          </div>
        )}

        <div className="group-head">
          <h2>Machines{ts?.tailnet ? <small> · {ts.tailnet}</small> : null}</h2>
          <button className="icon-btn sm" onClick={loadTs} aria-label="Refresh machines" title="Refresh"><Icon name="refresh" size={15} /></button>
        </div>
        <ul className="list">
          {peers.map((p) => {
            const inCall = snap.call !== "idle" && callIp === p.ip;
            const connected = inCall && snap.call === "active";
            return (
              <li key={p.ip}>
                <button className={"row pick" + (p.ip === peer ? " sel" : "") + (p.online ? "" : " off")} onClick={() => pick(p.ip)} aria-current={p.ip === peer ? "true" : undefined}>
                  <span className={"mark" + (connected ? " on" : p.online ? " avail" : "")} aria-hidden="true" />
                  <span className="r-main"><b>{p.name}</b><small>{statusOf(p)}</small></span>
                  {inCall && <span className={"tag" + (connected ? "" : " pending")}>{connected ? "On call" : snap.call === "incoming" ? "Calling you" : "Ringing"}</span>}
                </button>
              </li>
            );
          })}
          {!ts && !tsErr && <li className="hint list-empty">Loading machines…</li>}
          {ts && peers.length === 0 && <li className="hint list-empty">No other machines in your tailnet.</li>}
          {tsErr && <li className="hint list-empty">Tailscale isn't reachable. Enter the other PC's address below.</li>}
        </ul>
        <form className="ip-form" onSubmit={(e) => { e.preventDefault(); const ip = manualIp.trim(); if (ip) { pick(ip); setManualIp(""); } }}>
          <input value={manualIp} onChange={(e) => setManualIp(e.target.value)} placeholder="Or enter an IP, e.g. 100.64.0.2" spellCheck={false} aria-label="Peer IP address" />
          <button className="btn ghost sm" type="submit" disabled={!manualIp.trim()}>Use</button>
        </form>
      </div>
    </div>
  );

  // What the record player shows: what we send, else what we hear, else nothing (and it stops turning).
  const nowPlaying = snap.sending
    ? { title: streamingName, sub: `to ${named(streamingTo)}`, count: stats && `${fmt(stats.sent_app)} packets sent` }
    : snap.receiving
      ? { title: named(snap.receiving), sub: "Streaming to you", count: stats && `${fmt(stats.recv_app)} packets received` }
      : null;

  const streamView = (
    <div className="scroll">
      <section className={"deck" + (nowPlaying ? " playing" : "")} aria-label={nowPlaying ? `Now streaming ${nowPlaying.title}` : "Nothing streaming"}>
        <div className="platter" aria-hidden="true">
          <div className="record">
            {nowPlaying && (
              <svg className="groove-text" viewBox="0 0 150 150">
                <path id="groove" d="M75 75 m-50 0 a50 50 0 1 1 100 0 a50 50 0 1 1 -100 0" fill="none" />
                <text><textPath href="#groove" textLength="312" lengthAdjust="spacing">{ringText(nowPlaying.title)}</textPath></text>
              </svg>
            )}
            <span className="label" />
          </div>
          <svg className="arm" viewBox="0 0 60 140">
            <circle cx="44" cy="16" r="11" className="arm-base" />
            <path d="M44 16 L44 96 L30 120" className="arm-tube" />
            <rect x="22" y="114" width="14" height="20" rx="3" transform="rotate(30 29 124)" className="arm-head" />
            <circle cx="44" cy="16" r="4" className="arm-pin" />
          </svg>
        </div>
        <div className="deck-info">
          <span className="status"><span className={"mark" + (nowPlaying ? " on" : "")} aria-hidden="true" />{nowPlaying ? "Live" : "Stopped"}</span>
          <b>{nowPlaying ? nowPlaying.title : "Nothing playing"}</b>
          <small>{nowPlaying ? nowPlaying.sub : "Turn an app on below to stream it."}</small>
          {nowPlaying?.count && <small className="num deck-count">{nowPlaying.count}</small>}
          {snap.sending && <button className="btn glass sm" onClick={() => run("stop_stream")}>Stop</button>}
        </div>
      </section>

      <div className="pad">
      <div className={"dest" + (peer ? "" : " none")}>
        <span className={"mark" + (sel?.online ? " avail" : "")} aria-hidden="true" />
        <span className="r-main"><b>{peer ? `Sharing with ${peerName}` : "No machine chosen"}</b><small>{peer ? "Only the app you turn on is sent. Nothing else leaves this PC." : "Pick one on the Call tab first."}</small></span>
        <button className="btn ghost sm" onClick={() => setTab("call")}>Change</button>
      </div>

      <div className="group-head">
        <h2>Apps playing audio</h2>
        <button className="icon-btn sm" onClick={loadApps} aria-label="Refresh apps" title="Refresh"><Icon name="refresh" size={15} /></button>
      </div>
      <ul className="list">
        {apps.map((a) => {
          const on = streamingName === a.name;
          return (
            <li key={a.pid} className={"row" + (on ? " sel" : "")}>
              <span className={"mark" + (on ? " on" : a.playing ? " avail" : "")} aria-hidden="true" />
              <span className="r-main"><b>{a.name}</b><small>{on ? "Streaming now" : a.playing ? "Playing" : "Idle"}</small></span>
              <Switch on={on} live label={`Stream ${a.name}`} disabled={!peer} onChange={(v) => (v ? run("stream_app", { peer, pid: a.pid, name: a.name }) : run("stop_stream"))} />
            </li>
          );
        })}
        {apps.length === 0 && <li className="hint list-empty">No apps found. Start audio in an app, then refresh.</li>}
      </ul>
      </div>
    </div>
  );

  const settingsView = (
    <div className="scroll pad">
      <h2 className="group-title">Devices</h2>
      <div className="group">
        <DevicePicker label="Microphone" input />
        <DevicePicker label="Output" input={false} />
      </div>

      <h2 className="group-title">Voice processing</h2>
      <div className="group">
        <Row on={denoise} title="Noise cancellation" hint="Removes fans, keys and room noise (RNNoise)."><Switch on={denoise} onChange={setDenoise} label="Noise cancellation" /></Row>
        <Row on={auto} title="Auto level" hint="Keeps quiet voices at a steady level."><Switch on={auto} onChange={setAuto} label="Auto mic level" /></Row>
        <Slider label="Mic boost" value={boost} onChange={setBoost} />
      </div>

      <h2 className="group-title">What you hear</h2>
      <div className="group">
        <Slider label="Voice" value={voice} onChange={setVoice} />
        <Slider label="Streamed app" value={stream} onChange={setStream} />
      </div>

      <h2 className="group-title">Startup and privacy</h2>
      <div className="group">
        <Row on={autostart} title="Start with Windows" hint="Runs in the tray at sign-in, ready to receive calls."><Switch on={autostart} onChange={setAutostart} label="Start with Windows" /></Row>
        <Row on={privacy} title="Hide from screen share" hint="Invisible in Zoom, Meet, Discord and OBS, and off the taskbar (open it from the tray)."><Switch on={privacy} onChange={setPrivacy} label="Hide from screen share" /></Row>
      </div>

      {me && <p className="hint about">This PC: <span className="num">{me.name} · {me.ip}</span></p>}

      <footer className="credits">
        <span>Audix <span className="num">v{version}</span></span>
        <span aria-hidden="true">·</span>
        <button className="link" onClick={() => invoke("open_github").catch((e) => setErr(String(e)))}>Made by @0xramm on GitHub</button>
      </footer>
    </div>
  );

  const views: Record<Tab, ReactNode> = { call: callView, stream: streamView, settings: settingsView };
  const tabMeta: [Tab, IconName, string][] = [["call", "phone", "Call"], ["stream", "music", "Stream"], ["settings", "gear", "Settings"]];

  return (
    <div className="app">
      <TitleBar />
      {tab !== "call" && snap.call !== "idle" && (
        <div className="call-bar">
          <span className={"mark" + (snap.call === "active" ? " on" : " avail")} aria-hidden="true" />
          <b>{nameOf(callIp)}</b>
          <span className={"timer" + (snap.call === "active" ? " num" : "")}>{callLabel}</span>
          {snap.call === "active" && (
            <>
              <button className={"icon-btn sm on-panel" + (snap.muted || snap.deafened ? " on" : "")} onClick={() => run("set_muted", { muted: !snap.muted })} disabled={snap.deafened} aria-pressed={snap.muted || snap.deafened} aria-label={snap.muted ? "Unmute" : "Mute"} title={snap.muted ? "Unmute" : "Mute"}>
                <Icon name={snap.muted || snap.deafened ? "micOff" : "mic"} size={15} />
              </button>
              <button className={"icon-btn sm on-panel" + (snap.deafened ? " on" : "")} onClick={() => run("set_deafened", { on: !snap.deafened })} aria-pressed={snap.deafened} aria-label={snap.deafened ? "Undeafen" : "Deafen"} title={snap.deafened ? "Undeafen" : "Deafen"}>
                <Icon name={snap.deafened ? "speakerOff" : "speaker"} size={15} />
              </button>
            </>
          )}
          <button className="btn glass sm" onClick={() => pick(callIp)}>Open</button>
          <button className="icon-btn sm danger" onClick={() => run("hangup")} aria-label={snap.call === "incoming" ? "Decline" : "Hang up"} title="Hang up"><Icon name="hangup" size={15} /></button>
        </div>
      )}

      <main className="view">{views[tab]}</main>

      <nav className="tabs" aria-label="Sections">
        {tabMeta.map(([t, icon, label]) => (
          <button key={t} className={tab === t ? "on" : ""} onClick={() => setTab(t)} aria-current={tab === t ? "page" : undefined}>
            <span className="tab-icon">
              <Icon name={icon} size={19} />
              {t === "call" && snap.call !== "idle" && <span className={"dot" + (snap.call === "active" ? "" : " pending")} />}
              {t === "stream" && (snap.sending || snap.receiving) && <span className="dot" />}
            </span>
            {label}
          </button>
        ))}
      </nav>

      {ringElsewhere && (
        <div className="scrim">
          <div className="ring" role="alertdialog" aria-modal="true" aria-label={`Incoming call from ${nameOf(callIp)}`}>
            <h2>{nameOf(callIp)}</h2>
            <p className="pair calling"><span className="mark avail" aria-hidden="true" />is calling you</p>
            <div className="stage-actions">
              <button className="btn danger" onClick={() => run("hangup")}><Icon name="x" /> Decline</button>
              <button className="btn primary" autoFocus onClick={() => { pick(callIp); run("accept"); }}><Icon name="phone" /> Accept</button>
            </div>
          </div>
        </div>
      )}

      {err && (
        <div className="toast" role="alert">
          <span>{err}</span>
          <button className="icon-btn sm" onClick={() => setErr("")} aria-label="Dismiss"><Icon name="x" size={14} /></button>
        </div>
      )}
    </div>
  );
}
