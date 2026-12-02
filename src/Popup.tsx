import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

/** The privacy-mode notification: its own small window, excluded from screen capture like the main one. */
type Note = { kind: "call" | "info"; title: string; body: string };

export default function Popup() {
  const [note, setNote] = useState<Note | null>(null);

  useEffect(() => {
    invoke<Note | null>("popup_pending").then(setNote).catch(() => {});
    const un = listen<Note>("popup", (e) => setNote(e.payload));
    return () => { un.then((f) => f()); };
  }, []);

  // Info notes close themselves; a ringing call stays until answered or the caller gives up.
  useEffect(() => {
    if (!note || note.kind === "call") return;
    const t = setTimeout(() => invoke("popup_hide"), 7000);
    return () => clearTimeout(t);
  }, [note]);

  if (!note) return null;
  const hide = () => invoke("popup_hide");
  const open = () => { invoke("show_window"); hide(); };

  return (
    <div className={"popup" + (note.kind === "call" ? " ringing" : "")} role={note.kind === "call" ? "alertdialog" : "status"} aria-label={note.title}>
      <button className="popup-main" onClick={open} title="Open Audix">
        <span className={"mark" + (note.kind === "call" ? " avail" : "")} aria-hidden="true" />
        <span className="popup-text">
          <b>{note.title}</b>
          <small>{note.body}</small>
        </span>
      </button>
      {note.kind === "call" ? (
        <div className="popup-actions">
          <button className="btn danger sm" onClick={() => { invoke("hangup"); hide(); }}>Decline</button>
          <button className="btn primary sm" onClick={() => { invoke("accept"); open(); }}>Accept</button>
        </div>
      ) : (
        <button className="icon-btn sm popup-close" onClick={hide} aria-label="Dismiss">
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" aria-hidden="true"><path d="M18 6 6 18M6 6l12 12" /></svg>
        </button>
      )}
    </div>
  );
}
