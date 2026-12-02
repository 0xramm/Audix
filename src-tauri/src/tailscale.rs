//! Reads the local Tailscale client via its CLI (`tailscale status --json`, `tailscale ping`).
use serde::Serialize;
use serde_json::Value;
use std::net::IpAddr;
use std::os::windows::process::CommandExt;
use std::process::Command;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Serialize, Clone)]
pub struct Peer {
    /// Machine name as shown in the admin console (first label of the MagicDNS name).
    pub name: String,
    pub ip: String,
    pub os: String,
    pub owner: String,
    pub online: bool,
    /// Direct UDP path established (vs. relayed via DERP).
    pub direct: bool,
    /// DERP region code, e.g. "bom".
    pub relay: String,
}

#[derive(Serialize)]
pub struct Status {
    pub state: String,
    pub tailnet: String,
    pub me: Option<Peer>,
    pub peers: Vec<Peer>,
}

fn cli(args: &[&str]) -> Result<String, String> {
    // Not on PATH for a default install, so fall back to the install dir.
    let run = |exe: &str| Command::new(exe).args(args).creation_flags(CREATE_NO_WINDOW).output();
    let out = run("tailscale")
        .or_else(|_| run(r"C:\Program Files\Tailscale\tailscale.exe"))
        .map_err(|_| "Tailscale not found. Install it from tailscale.com/download".to_string())?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    if !out.status.success() && text.trim().is_empty() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(text)
}

pub fn status() -> Result<Status, String> {
    parse(&cli(&["status", "--json"])?)
}

fn parse(json: &str) -> Result<Status, String> {
    let d: Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let owner = |n: &Value| {
        let id = n["UserID"].as_u64().unwrap_or(0).to_string();
        let u = &d["User"][&id];
        u["DisplayName"].as_str().or(u["LoginName"].as_str()).unwrap_or("").to_string()
    };
    let peer = |n: &Value| Peer {
        name: n["DNSName"]
            .as_str()
            .and_then(|s| s.split('.').next())
            .filter(|s| !s.is_empty())
            .or(n["HostName"].as_str())
            .unwrap_or("?")
            .to_string(),
        ip: n["TailscaleIPs"][0].as_str().unwrap_or("").to_string(),
        os: n["OS"].as_str().unwrap_or("").to_string(),
        owner: owner(n),
        online: n["Online"].as_bool().unwrap_or(false),
        direct: !n["CurAddr"].as_str().unwrap_or("").is_empty(),
        relay: n["Relay"].as_str().unwrap_or("").to_string(),
    };
    let mut peers: Vec<Peer> = d["Peer"].as_object().map(|m| m.values().map(peer).collect()).unwrap_or_default();
    peers.sort_by_key(|p| (!p.online, p.name.clone()));
    Ok(Status {
        state: d["BackendState"].as_str().unwrap_or("Unknown").to_string(),
        tailnet: d["CurrentTailnet"]["Name"].as_str().unwrap_or("").to_string(),
        me: d.get("Self").map(peer),
        peers,
    })
}

/// Machine name for a tailnet IP, if Tailscale knows it.
pub fn name_of(ip: IpAddr) -> Option<String> {
    let ip = ip.to_string();
    status().ok()?.peers.into_iter().find(|p| p.ip == ip).map(|p| p.name)
}

/// One `tailscale ping`, e.g. "via DERP(bom) in 101ms" or "via 1.2.3.4:41641 in 18ms".
pub fn ping(ip: &str) -> Result<String, String> {
    ip.parse::<IpAddr>().map_err(|_| format!("bad ip {ip}"))?; // never pass arbitrary text to the CLI
    let out = cli(&["ping", "-c", "1", "--timeout", "5s", ip])?;
    let line = out.lines().find(|l| l.starts_with("pong")).ok_or_else(|| out.trim().to_string())?;
    Ok(line.split_once(" via ").map(|(_, r)| format!("via {r}")).unwrap_or_else(|| line.to_string()))
}

#[cfg(test)]
mod tests {
    #[test]
    fn parses_status() {
        let j = r#"{"BackendState":"Running","CurrentTailnet":{"Name":"me@x"},
          "Self":{"HostName":"DESKTOP-1","DNSName":"desktop-1.tail.ts.net.","TailscaleIPs":["100.1.1.1"],"OS":"windows","Online":true,"UserID":1,"CurAddr":"","Relay":"bom"},
          "Peer":{"k":{"HostName":"Nobi","DNSName":"nobi.tail.ts.net.","TailscaleIPs":["100.2.2.2","fd7a::1"],"OS":"windows","Online":true,"UserID":2,"CurAddr":"1.2.3.4:41641","Relay":"bom"}},
          "User":{"1":{"LoginName":"me@x","DisplayName":"Me"},"2":{"LoginName":"nobi@x","DisplayName":"Nobi K"}}}"#;
        let s = super::parse(j).unwrap();
        assert_eq!(s.me.as_ref().unwrap().name, "desktop-1");
        let p = &s.peers[0];
        assert_eq!((p.name.as_str(), p.ip.as_str(), p.owner.as_str(), p.direct), ("nobi", "100.2.2.2", "Nobi K", true));
    }
}
