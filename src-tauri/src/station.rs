// What this PC is in the shop, kept in config.json in the app data folder (see README.md):
// "server" keeps the database and serves the others, "client" (a till or the office) uses the server's API.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;
use std::sync::OnceLock;
use std::time::Duration;

pub const CONFIG_FILE: &str = "config.json";

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Server,
    Client,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StationConfig {
    /// None until the first-launch choice.
    pub role: Option<Role>,
    /// Client role: the server, "192.168.1.10" or "192.168.1.10:3000".
    pub server: Option<String>,
    /// Client role: "till" or "office".
    pub kind: Option<String>,
    /// Server role: HTTP port (also the UDP port of the LAN discovery, on both roles).
    pub http_port: u16,
    /// Server role: HTTPS for the phones' camera.
    pub https: bool,
    pub https_port: u16,
    /// Stable id of this PC, sent to the server when it asks to be accepted.
    pub device_id: String,
}

impl Default for StationConfig {
    fn default() -> Self {
        StationConfig {
            role: None,
            server: None,
            kind: None,
            http_port: 3000,
            https: true,
            https_port: 3443,
            device_id: String::new(),
        }
    }
}

fn new_device_id() -> String {
    let mut bytes = [0u8; 16];
    let _ = getrandom::fill(&mut bytes);
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Reads config.json (defaults when missing or unreadable) and gives it a device id once.
pub fn load(dir: &Path) -> StationConfig {
    let path = dir.join(CONFIG_FILE);
    let mut config: StationConfig =
        std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    if config.device_id.is_empty() {
        config.device_id = new_device_id();
        let _ = save(dir, &config);
    }
    config
}

pub fn save(dir: &Path, config: &StationConfig) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let text = serde_json::to_string_pretty(config).map_err(std::io::Error::other)?;
    let tmp = dir.join("config.json.tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(tmp, dir.join(CONFIG_FILE))
}

/// "192.168.1.10", "192.168.1.10:3000" or "http://192.168.1.10:3000/" → "http://192.168.1.10:3000".
pub fn base_url(server: &str, default_port: u16) -> Option<String> {
    let s = server.trim().trim_end_matches('/');
    let s = s.strip_prefix("http://").unwrap_or(s);
    if s.is_empty() || s.contains('/') || s.contains(' ') || s.starts_with("https://") {
        return None;
    }
    let has_port = s.rsplit_once(':').is_some_and(|(_, p)| p.parse::<u16>().is_ok());
    Some(if has_port { format!("http://{s}") } else { format!("http://{s}:{default_port}") })
}

fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_connect(Some(Duration::from_secs(3)))
            // Imports and demo filling can take a while on the server.
            .timeout_global(Some(Duration::from_secs(300)))
            .build()
            .into()
    })
}

/// Sends one API call to the server, like the browser does. Errors are the API's codes, or
/// "server_unreachable" (the screens retry and show the "server unreachable" page).
pub fn forward(base: &str, token: Option<&str>, cmd: &str, args: &Value) -> Result<Value, String> {
    let mut req = agent().post(&format!("{base}/api/{cmd}"));
    if let Some(token) = token {
        req = req.header("Authorization", &format!("Bearer {token}"));
    }
    let mut res = req.send_json(args).map_err(|_| "server_unreachable".to_string())?;
    let ok = res.status().is_success();
    let body: Value = res
        .body_mut()
        .with_config()
        .limit(256 * 1024 * 1024)
        .read_json()
        .map_err(|_| "server_unreachable".to_string())?;
    if ok {
        Ok(body)
    } else {
        Err(body["error"].as_str().unwrap_or("server_error").to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_gets_a_stable_device_id_and_round_trips() {
        let dir = std::env::temp_dir().join(format!("supermarche-station-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let first = load(&dir);
        assert_eq!(first.role, None);
        assert_eq!(first.device_id.len(), 32);
        let mut changed = first.clone();
        changed.role = Some(Role::Client);
        changed.server = Some("192.168.1.10".into());
        save(&dir, &changed).unwrap();
        assert_eq!(load(&dir), changed);
        let text = std::fs::read_to_string(dir.join(CONFIG_FILE)).unwrap();
        assert!(text.contains("\"role\": \"client\""), "{text}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn server_address_forms() {
        assert_eq!(base_url("192.168.1.10", 3000).as_deref(), Some("http://192.168.1.10:3000"));
        assert_eq!(base_url(" 192.168.1.10:3170 ", 3000).as_deref(), Some("http://192.168.1.10:3170"));
        assert_eq!(base_url("http://caisse-pc:3000/", 3000).as_deref(), Some("http://caisse-pc:3000"));
        assert_eq!(base_url("", 3000), None);
        assert_eq!(base_url("https://x", 3000), None);
    }

    #[test]
    fn unreachable_server_is_reported_as_such() {
        // Port 9 (discard) is closed on test machines.
        assert_eq!(forward("http://127.0.0.1:9", None, "setup_status", &Value::Null), Err("server_unreachable".into()));
    }
}
