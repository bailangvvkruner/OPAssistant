use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Device {
    #[serde(default)]
    pub id: String,
    #[serde(default = "default_name")]
    pub name: String,
    #[serde(default)]
    pub ip: String,
    #[serde(default = "default_port")]
    pub port: String,
    #[serde(default = "default_user")]
    pub username: String,
    #[serde(default)]
    pub password: String,
    #[serde(default)]
    pub use_https: bool,
    #[serde(default)]
    pub sysauth: Option<String>,
    #[serde(default)]
    pub support_parental_control: Option<bool>,
    #[serde(default)]
    pub online: bool,
}

fn default_name() -> String {
    "OpenWrt".to_string()
}
fn default_port() -> String {
    "80".to_string()
}
fn default_user() -> String {
    "root".to_string()
}

impl Device {
    pub fn new_id() -> String {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        format!("dev{:x}", nanos)
    }

    pub fn ubus_url(&self) -> String {
        let scheme = if self.use_https { "https" } else { "http" };
        let host = format_host_for_url(&self.ip);
        let port = self.port.trim();
        if port.is_empty() {
            format!("{}://{}/ubus", scheme, host)
        } else {
            format!("{}://{}:{}/ubus", scheme, host, port)
        }
    }
}

/// Trim whitespace and brackets around an IPv6 address.
pub fn normalize_host(input: &str) -> String {
    let mut s = input.trim().to_string();
    if s.starts_with('[') && s.ends_with(']') && s.len() > 2 {
        s = s[1..s.len() - 1].to_string();
    }
    // If a user pasted `%25` from a URL, keep a single zone separator.
    s = s.replace("%25", "%");
    s
}

/// Format a host for use inside a URL. IPv6 literals and zone ids need special
/// handling: brackets around the address and `%` percent-encoded as `%25`.
pub fn format_host_for_url(host: &str) -> String {
    let normalized = normalize_host(host);
    if normalized.contains(':') {
        let encoded = normalized.replace('%', "%25");
        let inner = encoded
            .trim_start_matches('[')
            .trim_end_matches(']')
            .to_string();
        format!("[{}]", inner)
    } else {
        normalized
    }
}

/// Validate host/domain/IP address the same way as the original app.
pub fn validate_host(host: &str) -> bool {
    let normalized = normalize_host(host);
    if normalized.is_empty() || normalized.len() > 64 {
        return false;
    }
    if normalized.contains(':') {
        let mut parts = normalized.split('%');
        let address = parts.next().unwrap_or("");
        let zone = parts.next();
        if parts.next().is_some() {
            return false;
        }
        if address.is_empty() || address.matches(':').count() < 2 {
            return false;
        }
        if !address
            .chars()
            .all(|c| c.is_ascii_hexdigit() || c == ':' || c == '.')
        {
            return false;
        }
        if let Some(z) = zone {
            if z.is_empty()
                || !z
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '-')
            {
                return false;
            }
        }
        true
    } else {
        let all_ipv4 = normalized
            .chars()
            .all(|c| c.is_ascii_digit() || c == '.')
            && normalized.split('.').count() == 4
            && normalized.split('.').all(|p| {
                !p.is_empty() && p.len() <= 3 && p.parse::<u16>().map(|n| n <= 255).unwrap_or(false)
            });
        if all_ipv4 {
            return true;
        }
        // Domain name
        if normalized.starts_with('.') || normalized.ends_with('.') || normalized.contains("..") {
            return false;
        }
        normalized
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
    }
}

pub fn validate_port(port: &str) -> bool {
    match port.trim().parse::<u32>() {
        Ok(p) => (1..=65535).contains(&p),
        Err(_) => false,
    }
}

pub fn validate_username(username: &str) -> bool {
    !username.is_empty()
        && username
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-@".contains(c))
}

pub fn validate_password(password: &str) -> Result<(), String> {
    if password.is_empty() {
        return Ok(());
    }
    if password.len() > 64 {
        return Err("Password must be 64 characters or fewer".to_string());
    }
    if password.contains(' ') || password.contains('\n') || password.contains('\r') {
        return Err("Password cannot contain spaces".to_string());
    }
    if !password.chars().all(|c| c.is_ascii_graphic()) {
        return Err("Password contains unsupported characters".to_string());
    }
    Ok(())
}

pub fn validate_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 64
}

pub fn devices_file(dir: &Path) -> PathBuf {
    dir.join("devices.json")
}

pub fn load_devices(dir: &Path) -> Vec<Device> {
    let path = devices_file(dir);
    match std::fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str::<Vec<Device>>(&text).unwrap_or_default(),
        Err(_) => Vec::new(),
    }
}

pub fn save_devices(dir: &Path, devices: &[Device]) {
    let path = devices_file(dir);
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_string_pretty(devices) {
        let _ = std::fs::write(path, text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ipv6_url_formatting() {
        assert_eq!(
            format_host_for_url("2409:8a55:1:2::1"),
            "[2409:8a55:1:2::1]"
        );
        assert_eq!(
            format_host_for_url("[fe80::1%wan]"),
            "[fe80::1%25wan]"
        );
        assert_eq!(format_host_for_url("192.168.1.1"), "192.168.1.1");
        assert_eq!(format_host_for_url("router.lan"), "router.lan");
    }

    #[test]
    fn host_validation() {
        assert!(validate_host("2409:8a55:1:2::1"));
        assert!(validate_host("fe80::1%25lan"));
        assert!(validate_host("192.168.1.1"));
        assert!(validate_host("ipv6.zipimg.cn"));
        assert!(!validate_host(""));
        assert!(!validate_host("bad host"));
        assert!(!validate_host("999.1.1.1"));
        assert!(!validate_host("foo..bar"));
    }

    #[test]
    fn port_and_password_validation() {
        assert!(validate_port("80"));
        assert!(validate_port("65535"));
        assert!(!validate_port("0"));
        assert!(!validate_port("70000"));
        assert!(!validate_port("abc"));
        assert!(validate_password("").is_ok());
        assert!(validate_password("p@ssw0rd!").is_ok());
        assert!(validate_password("bad pass").is_err());
    }
}
