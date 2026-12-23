use crate::store::Device;
use reqwest::blocking::Client;
use serde_json::{json, Value};
use std::time::Duration;

const TIMEOUT_SECS: u64 = 8;

#[derive(Clone)]
pub struct Ub {
    client: Client,
    url: String,
    pub session: String,
}

impl Ub {
    pub fn new(device: &Device, session: &str) -> Result<Self, String> {
        let client = Client::builder()
            .danger_accept_invalid_certs(true)
            .timeout(Duration::from_secs(TIMEOUT_SECS))
            .user_agent("OPAssistant-Rust/1.1")
            .build()
            .map_err(|e| format!("HTTP client error: {e}"))?;
        Ok(Self {
            client,
            url: device.ubus_url(),
            session: session.to_string(),
        })
    }

    fn post_json(&self, body: &Value) -> Result<Value, String> {
        let resp = self
            .client
            .post(&self.url)
            .header("Content-Type", "application/json;charset=UTF-8")
            .header("x-uniauth", "true")
            .json(body)
            .send()
            .map_err(|e| {
                if e.is_timeout() {
                    "Network timeout".to_string()
                } else if e.is_connect() {
                    "Network connection failed".to_string()
                } else {
                    format!("Network error: {e}")
                }
            })?;
        let status = resp.status();
        if !status.is_success() {
            return Err(format!("HTTP error {}", status.as_u16()));
        }
        resp.json::<Value>()
            .map_err(|e| format!("Invalid response: {e}"))
    }

    pub fn call(&self, object: &str, method: &str, args: Value) -> Result<Value, String> {
        let req = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "call",
            "params": [self.session, object, method, args]
        });
        let data = self.post_json(&req)?;
        parse_rpc_response(&data, method)
    }

    pub fn batch(&self, calls: &[(&str, &str, Value)]) -> Vec<Result<Value, String>> {
        let req: Vec<Value> = calls
            .iter()
            .enumerate()
            .map(|(i, (object, method, args))| {
                json!({
                    "jsonrpc": "2.0",
                    "id": (i + 1) as i64,
                    "method": "call",
                    "params": [self.session, object, method, args]
                })
            })
            .collect();
        match self.post_json(&Value::Array(req)) {
            Ok(Value::Array(items)) => {
                let mut out: Vec<Result<Value, String>> = (0..calls.len())
                    .map(|_| Err("Missing RPC response".to_string()))
                    .collect();
                for (idx, item) in items.iter().enumerate() {
                    let id = item
                        .get("id")
                        .and_then(|v| v.as_u64())
                        .map(|n| n as usize)
                        .unwrap_or(idx);
                    if id >= 1 && id <= out.len() {
                        out[id - 1] =
                            parse_rpc_response(item, calls[id - 1].1);
                    }
                }
                out
            }
            Ok(_) => vec![Err("Unexpected RPC response".to_string()); calls.len()],
            Err(e) => vec![Err(e); calls.len()],
        }
    }
}

fn parse_rpc_response(data: &Value, method: &str) -> Result<Value, String> {
    let result = data
        .get("result")
        .and_then(|v| v.as_array())
        .ok_or_else(|| format!("Invalid RPC response for {method}"))?;
    let code = result
        .first()
        .and_then(|v| v.as_i64())
        .unwrap_or(-1);
    if code == 0 {
        Ok(result.get(1).cloned().unwrap_or(Value::Null))
    } else {
        let payload = result
            .get(1)
            .map(|v| match v {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            })
            .unwrap_or_else(|| "Unknown error".to_string());
        Err(format!("{} (code {})", payload, code))
    }
}

pub fn login(device: &Device) -> Result<String, String> {
    let ub = Ub::new(device, "00000000000000000000000000000000")?;
    let args = json!({
        "username": device.username,
        "password": device.password
    });
    let payload = ub
        .call("session", "login", args)
        .map_err(|e| {
            if e.contains("code 6") || e.to_lowercase().contains("permission") || e.to_lowercase().contains("denied") {
                "Invalid username or password".to_string()
            } else {
                e
            }
        })?;
    payload
        .get("ubus_rpc_session")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .ok_or_else(|| "Login failed: missing session".to_string())
}

fn at(responses: &[Result<Value, String>], idx: usize) -> Value {
    responses
        .get(idx)
        .and_then(|r| r.as_ref().ok())
        .cloned()
        .unwrap_or(Value::Null)
}

fn s(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn f(v: &Value) -> f64 {
    match v {
        Value::Number(n) => n.as_f64().unwrap_or(0.0),
        Value::String(s) => s.trim().parse::<f64>().unwrap_or(0.0),
        _ => 0.0,
    }
}

fn get<'a>(v: &'a Value, key: &str) -> &'a Value {
    v.get(key).unwrap_or(&Value::Null)
}

pub fn fmt_bytes(bytes: f64) -> String {
    if bytes <= 0.0 {
        return "0 B".to_string();
    }
    let units = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes;
    let mut idx = 0;
    while value >= 1024.0 && idx < units.len() - 1 {
        value /= 1024.0;
        idx += 1;
    }
    if idx == 0 {
        format!("{:.0} B", value)
    } else {
        format!("{:.1} {}", value, units[idx])
    }
}

pub fn fmt_rate(bytes_per_sec: f64) -> String {
    if bytes_per_sec <= 0.0 || !bytes_per_sec.is_finite() {
        return "0 B/s".to_string();
    }
    let units = ["B/s", "KB/s", "MB/s", "GB/s"];
    let mut value = bytes_per_sec;
    let mut idx = 0;
    while value >= 1024.0 && idx < units.len() - 1 {
        value /= 1024.0;
        idx += 1;
    }
    if idx <= 1 {
        format!("{:.0} {}", value, units[idx])
    } else {
        format!("{:.1} {}", value, units[idx])
    }
}

pub fn fmt_speed_kb(v: f64) -> String {
    if v <= 0.0 {
        return "0 KB/s".to_string();
    }
    if v >= 1024.0 * 1024.0 {
        format!("{:.1} GB/s", v / 1024.0 / 1024.0)
    } else if v >= 1024.0 {
        format!("{:.1} MB/s", v / 1024.0)
    } else {
        format!("{:.0} KB/s", v)
    }
}

pub fn fmt_uptime(secs: f64) -> String {
    let total = secs.max(0.0) as u64;
    let days = total / 86400;
    let hours = (total % 86400) / 3600;
    let mins = (total % 3600) / 60;
    let s = total % 60;
    let mut out = String::new();
    if days > 0 {
        out.push_str(&format!("{}d ", days));
    }
    if hours > 0 || days > 0 {
        out.push_str(&format!("{}h ", hours));
    }
    if mins > 0 || hours > 0 || days > 0 {
        out.push_str(&format!("{}m ", mins));
    }
    out.push_str(&format!("{}s", s));
    out
}

#[derive(Clone, Debug, Default)]
pub struct PortInfo {
    pub name: String,
    pub label: String,
    pub role: String,
    pub carrier: bool,
    pub up: bool,
    pub mac: String,
    pub speed: f64,
    pub duplex: String,
    pub rx_bytes: f64,
    pub tx_bytes: f64,
    pub rx_packets: f64,
    pub tx_packets: f64,
    pub rx_errors: f64,
    pub tx_errors: f64,
}

#[derive(Clone, Debug, Default)]
pub struct HomeData {
    pub model: String,
    pub version: String,
    pub hostname: String,
    pub architecture: String,
    pub kernel: String,
    pub target: String,
    pub temperature: String,
    pub uptime: String,
    pub cpu_load: String,
    pub cpu_usage: String,
    pub memory_usage: String,
    pub memory_detail: String,
    pub memory_cache: String,
    pub disk_used: String,
    pub disk_total: String,
    pub disk_percent: f64,
    pub online_users: String,
    pub connections: String,
    pub connections_detail: String,
    pub connections_percent: f64,
    pub wan_ip: String,
    pub lan_ip: String,
    pub gateway: String,
    pub dns: String,
    pub ports: Vec<PortInfo>,
    pub bw_timestamps: Vec<f64>,
    pub bw_rx: Vec<f64>,
    pub bw_tx: Vec<f64>,
}

fn parse_cpu_usage(value: &Value) -> String {
    match value {
        Value::Number(n) => {
            let pct = n.as_f64().unwrap_or(0.0);
            let pct = if pct <= 1.0 { pct * 100.0 } else { pct };
            format!("{:.0}%", pct.clamp(0.0, 100.0))
        }
        Value::String(text) => {
            let trimmed = text.trim();
            if let Some(idx) = trimmed.find('%') {
                let before = &trimmed[..idx];
                let digits: String = before
                    .chars()
                    .rev()
                    .take_while(|c| c.is_ascii_digit() || *c == '.')
                    .collect::<String>()
                    .chars()
                    .rev()
                    .collect();
                if let Ok(n) = digits.parse::<f64>() {
                    return format!("{:.0}%", n.clamp(0.0, 100.0));
                }
            }
            if let Ok(n) = trimmed.parse::<f64>() {
                let pct = if n <= 1.0 { n * 100.0 } else { n };
                return format!("{:.0}%", pct.clamp(0.0, 100.0));
            }
            "0%".to_string()
        }
        _ => "0%".to_string(),
    }
}

fn parse_bandwidth_points(payload: &Value) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
    let mut ts = Vec::new();
    let mut rx = Vec::new();
    let mut tx = Vec::new();
    let rows = payload
        .get("result")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let mut prev: Option<(f64, f64, f64)> = None;
    for row in rows {
        let arr = match row.as_array() {
            Some(a) if a.len() >= 4 => a,
            _ => continue,
        };
        let t = f(&arr[0]).max(0.0);
        let rx_b = f(&arr[1]);
        let tx_b = f(&arr[3]);
        if let Some((pt, prx, ptx)) = prev {
            let dt = t - pt;
            if dt > 0.0 {
                ts.push(t);
                rx.push(((rx_b - prx) / dt).max(0.0));
                tx.push(((tx_b - ptx) / dt).max(0.0));
            }
        }
        prev = Some((t, rx_b, tx_b));
    }
    (ts, rx, tx)
}

pub fn fetch_home(device: &Device, session: &str) -> Result<HomeData, String> {
    let ub = Ub::new(device, session)?;
    let calls = vec![
        ("system", "board", json!({})),
        ("system", "info", json!({})),
        ("luci", "getCPUUsage", json!({})),
        ("luci", "getOnlineUsers", json!({})),
        ("file", "read", json!({"path": "/proc/sys/net/netfilter/nf_conntrack_count"})),
        ("file", "read", json!({"path": "/proc/sys/net/netfilter/nf_conntrack_max"})),
        ("network.interface", "dump", json!({})),
        ("luci", "getTempInfo", json!({})),
        ("luci", "getMountPoints", json!({})),
        ("luci-rpc", "getBoardJSON", json!({})),
        ("luci-rpc", "getNetworkDevices", json!({})),
    ];
    let responses = ub.batch(&calls);
    if responses.first().map(|r| r.is_err()).unwrap_or(true) {
        let msg = responses
            .first()
            .and_then(|r| r.as_ref().err().cloned())
            .unwrap_or_else(|| "Failed to read device status".to_string());
        return Err(msg);
    }

    let mut out = HomeData::default();
    let board = at(&responses, 0);
    out.model = {
        let m = s(get(&board, "model"));
        if m.is_empty() { "OpenWrt".to_string() } else { m }
    };
    out.hostname = {
        let h = s(get(&board, "hostname"));
        if h.is_empty() { "--".to_string() } else { h }
    };
    out.architecture = {
        let a = s(get(&board, "system"));
        if a.is_empty() { "--".to_string() } else { a }
    };
    out.kernel = {
        let k = s(get(&board, "kernel"));
        if k.is_empty() { "--".to_string() } else { k }
    };
    let release = get(&board, "release");
    let dist = {
        let d = s(get(release, "distribution"));
        if d.is_empty() { "OpenWrt".to_string() } else { d }
    };
    let ver = s(get(release, "version"));
    out.version = if ver.is_empty() {
        format!("{} ({})", dist, out.kernel)
    } else {
        format!("{} {} ({})", dist, ver, out.kernel)
    };
    out.target = s(get(release, "target")).if_empty("--");

    let info = at(&responses, 1);
    let memory = get(&info, "memory");
    let total = f(get(memory, "total"));
    let available = f(get(memory, "available"));
    if total > 0.0 {
        let used = (total - available).max(0.0);
        let pct = ((used / total) * 100.0).round();
        out.memory_usage = format!("{:.0}%", pct);
        out.memory_detail = format!("{} / {}", fmt_bytes(used), fmt_bytes(total));
        let cached = f(get(memory, "cached"));
        if cached > 0.0 {
            out.memory_cache = fmt_bytes(cached);
        }
    } else {
        out.memory_usage = "0%".to_string();
        out.memory_detail = "0 MB / 0 MB".to_string();
    }
    if let Some(load) = get(&info, "load").as_array() {
        if load.len() >= 3 {
            out.cpu_load = format!(
                "{:.2} {:.2} {:.2}",
                f(&load[0]) / 65536.0,
                f(&load[1]) / 65536.0,
                f(&load[2]) / 65536.0
            );
        }
    } else {
        out.cpu_load = "0.00 0.00 0.00".to_string();
    }
    out.uptime = fmt_uptime(f(get(&info, "uptime")));
    out.cpu_usage = parse_cpu_usage(get(&at(&responses, 2), "cpuusage"));
    out.online_users = s(get(&at(&responses, 3), "onlineusers")).if_empty("0");
    let conn_count = s(get(&at(&responses, 4), "data")).if_empty("0");
    let conn_max = s(get(&at(&responses, 5), "data")).if_empty("0");
    out.connections = conn_count.clone();
    out.connections_detail = format!("{} / {}", conn_count, conn_max);
    let cnum = conn_count.parse::<f64>().unwrap_or(0.0);
    let cmax = conn_max.parse::<f64>().unwrap_or(0.0);
    out.connections_percent = if cmax > 0.0 {
        ((cnum / cmax) * 100.0).round().clamp(0.0, 100.0)
    } else {
        0.0
    };

    let ifaces = get(&at(&responses, 6), "interface")
        .as_array()
        .cloned()
        .unwrap_or_default();
    let mut target_device = "br-lan".to_string();
    for iface in &ifaces {
        let name = s(get(iface, "interface"));
        if name == "wan" {
            if let Some(addr) = get(iface, "ipv4-address").as_array().and_then(|a| a.first()) {
                out.wan_ip = format!("{}/{}", s(get(addr, "address")), s(get(addr, "mask")));
            }
            if let Some(routes) = get(iface, "route").as_array() {
                for route in routes {
                    if s(get(route, "target")) == "0.0.0.0" && f(get(route, "mask")) == 0.0 {
                        out.gateway = s(get(route, "nexthop"));
                    }
                }
            }
            if let Some(dns) = get(iface, "dns-server").as_array() {
                out.dns = dns
                    .iter()
                    .take(3)
                    .map(|v| s(v))
                    .collect::<Vec<_>>()
                    .join(", ");
            }
            let dev = s(get(iface, "l3_device"));
            let dev2 = s(get(iface, "device"));
            target_device = if !dev.is_empty() {
                dev
            } else if !dev2.is_empty() {
                dev2
            } else {
                "br-lan".to_string()
            };
        } else if name == "lan" {
            if let Some(addr) = get(iface, "ipv4-address").as_array().and_then(|a| a.first()) {
                out.lan_ip = format!("{}/{}", s(get(addr, "address")), s(get(addr, "mask")));
            }
        }
    }
    if out.wan_ip.is_empty() {
        out.wan_ip = "--".to_string();
    }
    if out.lan_ip.is_empty() {
        out.lan_ip = "--".to_string();
    }
    if out.gateway.is_empty() {
        out.gateway = "--".to_string();
    }
    if out.dns.is_empty() {
        out.dns = "--".to_string();
    }

    out.temperature = s(get(&at(&responses, 7), "tempinfo")).if_empty("--");

    let mounts = get(&at(&responses, 8), "result")
        .as_array()
        .cloned()
        .unwrap_or_default();
    if let Some(overlay) = mounts
        .iter()
        .find(|m| s(get(m, "mount")) == "/overlay")
    {
        let total = f(get(overlay, "size"));
        let free = f(get(overlay, "free"));
        let used = (total - free).max(0.0);
        out.disk_used = fmt_bytes(used);
        out.disk_total = fmt_bytes(total);
        out.disk_percent = if total > 0.0 {
            ((used / total) * 100.0).round().clamp(0.0, 100.0)
        } else {
            0.0
        };
    }
    if out.disk_total.is_empty() {
        out.disk_total = "0 MB".to_string();
        out.disk_used = "0 MB".to_string();
    }

    let board_json = at(&responses, 9);
    let net_devs = at(&responses, 10);
    out.ports = parse_ports(&board_json, &net_devs);

    if let Ok(stats) = ub.call(
        "luci",
        "getRealtimeStats",
        json!({"mode": "interface", "device": target_device}),
    ) {
        let (ts, rx, tx) = parse_bandwidth_points(&stats);
        out.bw_timestamps = ts;
        out.bw_rx = rx;
        out.bw_tx = tx;
    }

    Ok(out)
}

fn parse_ports(board: &Value, devices: &Value) -> Vec<PortInfo> {
    let mut defs: Vec<(String, String, String)> = Vec::new();
    let network = get(board, "network");
    let mut used_structured = false;
    if network.is_object() {
        let wan = s(get(get(network, "wan"), "device"));
        let lan_ports = get(get(network, "lan"), "ports")
            .as_array()
            .cloned()
            .unwrap_or_default();
        if !wan.is_empty() || !lan_ports.is_empty() {
            used_structured = true;
        }
        if !wan.is_empty() && devices.get(&wan).is_some() {
            defs.push((wan, "wan".to_string(), "WAN".to_string()));
        }
        for p in lan_ports {
            let name = s(&p);
            if devices.get(&name).is_some() {
                defs.push((name.clone(), "lan".to_string(), name));
            }
        }
    }
    if !used_structured {
        if let Some(map) = devices.as_object() {
            for (name, dev) in map {
                let devtype = s(get(dev, "devtype"));
                let wireless = get(dev, "wireless").as_bool().unwrap_or(false)
                    || devtype == "wireless";
                let loopback = get(get(dev, "flags"), "loopback")
                    .as_bool()
                    .unwrap_or(false)
                    || name == "lo";
                if wireless || loopback || name.starts_with("dummy") {
                    continue;
                }
                if devtype == "ethernet" || devtype == "dsa" {
                    let role = if name.to_lowercase().contains("wan") { "wan" } else { "lan" };
                    defs.push((name.clone(), role.to_string(), name.to_uppercase()));
                }
            }
        }
        defs.sort_by(|a, b| {
            if a.1 != b.1 {
                if a.1 == "wan" {
                    std::cmp::Ordering::Less
                } else {
                    std::cmp::Ordering::Greater
                }
            } else {
                a.0.cmp(&b.0)
            }
        });
    }
    defs.into_iter()
        .map(|(name, role, label)| {
            let dev = devices.get(&name).cloned().unwrap_or(Value::Null);
            let link = get(&dev, "link");
            let stats = get(&dev, "stats");
            PortInfo {
                name: name.clone(),
                label,
                role,
                carrier: get(link, "carrier").as_bool().unwrap_or(false),
                up: get(&dev, "up").as_bool().unwrap_or(false),
                mac: s(get(&dev, "mac")).if_empty("--"),
                speed: f(get(link, "speed")),
                duplex: s(get(link, "duplex")).if_empty("unknown"),
                rx_bytes: f(get(stats, "rx_bytes")),
                tx_bytes: f(get(stats, "tx_bytes")),
                rx_packets: f(get(stats, "rx_packets")),
                tx_packets: f(get(stats, "tx_packets")),
                rx_errors: f(get(stats, "rx_errors")),
                tx_errors: f(get(stats, "tx_errors")),
            }
        })
        .collect()
}

trait IfEmpty {
    fn if_empty(self, fallback: &str) -> String;
}
impl IfEmpty for String {
    fn if_empty(self, fallback: &str) -> String {
        if self.is_empty() {
            fallback.to_string()
        } else {
            self
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Iface {
    pub name: String,
    pub proto: String,
    pub l3_device: String,
    pub mac: String,
    pub uptime: f64,
    pub rx_bytes: f64,
    pub tx_bytes: f64,
    pub rx_packets: f64,
    pub tx_packets: f64,
    pub ipv4: String,
    pub ipv6: Vec<String>,
    pub ipv6_pd: Vec<String>,
    pub ipv6_pd_assign: Vec<String>,
    pub gateway: String,
    pub dns: Vec<String>,
    pub up: bool,
}

#[derive(Clone, Debug, Default)]
pub struct NetDevice {
    pub name: String,
    pub devtype: String,
    pub up: bool,
    pub carrier: bool,
    pub mac: String,
    pub mtu: f64,
    pub speed: f64,
    pub rx_bytes: f64,
    pub tx_bytes: f64,
    pub rx_packets: f64,
    pub tx_packets: f64,
}

#[derive(Clone, Debug, Default)]
pub struct WirelessIface {
    pub ifname: String,
    pub ssid: String,
    pub bssid: String,
    pub mode: String,
    pub signal: String,
    pub noise: String,
    pub bitrate: String,
    pub encryption: String,
}

#[derive(Clone, Debug, Default)]
pub struct Radio {
    pub name: String,
    pub chip: String,
    pub band: String,
    pub channel: String,
    pub protocols: String,
    pub interfaces: Vec<WirelessIface>,
}

#[derive(Clone, Debug, Default)]
pub struct NetworkData {
    pub interfaces: Vec<Iface>,
    pub devices: Vec<NetDevice>,
    pub radios: Vec<Radio>,
}

pub fn fetch_network(device: &Device, session: &str) -> Result<NetworkData, String> {
    let ub = Ub::new(device, session)?;
    let calls = vec![
        ("network.interface", "dump", json!({})),
        ("luci-rpc", "getNetworkDevices", json!({})),
        ("network.device", "status", json!({})),
        ("luci-rpc", "getWirelessDevices", json!({})),
    ];
    let responses = ub.batch(&calls);
    let iface_res = at(&responses, 0);
    if !iface_res.is_object() && !iface_res.is_null() {
        return Err("Failed to load network interfaces".to_string());
    }
    let dev_map = at(&responses, 1);
    let status_list = get(&at(&responses, 2), "device")
        .as_array()
        .cloned()
        .unwrap_or_default();
    let wireless = at(&responses, 3);
    if iface_res.is_null() && dev_map.is_null() && wireless.is_null() {
        let msg = responses
            .first()
            .and_then(|r| r.as_ref().err().cloned())
            .unwrap_or_else(|| "Failed to load network data".to_string());
        return Err(msg);
    }

    let mut interfaces = Vec::new();
    if let Some(list) = get(&iface_res, "interface").as_array() {
        for item in list {
            let name = s(get(item, "interface"));
            let l3 = {
                let v = s(get(item, "l3_device"));
                if v.is_empty() { s(get(item, "device")) } else { v }
            };
            let dev = dev_map.get(&l3).cloned().unwrap_or(Value::Null);
            let mut ipv6 = Vec::new();
            if let Some(arr) = get(item, "ipv6-address").as_array() {
                for addr in arr {
                    ipv6.push(format!("{}/{}", s(get(addr, "address")), s(get(addr, "mask"))));
                }
            }
            let mut ipv6_pd = Vec::new();
            if let Some(arr) = get(item, "ipv6-prefix").as_array() {
                for p in arr {
                    ipv6_pd.push(format!("{}/{}", s(get(p, "address")), s(get(p, "mask"))));
                }
            }
            let mut ipv6_pd_assign = Vec::new();
            if let Some(arr) = get(item, "ipv6-prefix-assignment").as_array() {
                for p in arr {
                    let local = get(p, "local-address");
                    let address = if !s(get(local, "address")).is_empty() {
                        s(get(local, "address"))
                    } else {
                        s(get(p, "address"))
                    };
                    let mask = if !s(get(local, "mask")).is_empty() {
                        s(get(local, "mask"))
                    } else {
                        s(get(p, "mask"))
                    };
                    if !address.is_empty() {
                        ipv6_pd_assign.push(format!("{}/{}", address, mask));
                    }
                }
            }
            let ipv4 = get(item, "ipv4-address")
                .as_array()
                .and_then(|a| a.first())
                .map(|a| format!("{}/{}", s(get(a, "address")), s(get(a, "mask"))))
                .unwrap_or_default();
            let mut gateway = String::new();
            if let Some(routes) = get(item, "route").as_array() {
                for r in routes {
                    if s(get(r, "target")) == "0.0.0.0" && f(get(r, "mask")) == 0.0 {
                        let nh = s(get(r, "nexthop"));
                        if !nh.is_empty() {
                            gateway = nh;
                        }
                    }
                }
            }
            let dns = get(item, "dns-server")
                .as_array()
                .map(|arr| arr.iter().map(|v| s(v)).collect::<Vec<_>>())
                .unwrap_or_default();
            let stats = get(&dev, "stats");
            interfaces.push(Iface {
                name,
                proto: s(get(item, "proto")),
                l3_device: l3,
                mac: s(get(&dev, "mac")).if_empty("-"),
                uptime: f(get(item, "uptime")),
                rx_bytes: f(get(stats, "rx_bytes")),
                tx_bytes: f(get(stats, "tx_bytes")),
                rx_packets: f(get(stats, "rx_packets")),
                tx_packets: f(get(stats, "tx_packets")),
                ipv4,
                ipv6,
                ipv6_pd,
                ipv6_pd_assign,
                gateway,
                dns,
                up: get(item, "up").as_bool().unwrap_or(true),
            });
        }
    }

    let mut devices = Vec::new();
    if let Some(map) = dev_map.as_object() {
        for (name, base) in map {
            let status = status_list
                .iter()
                .find(|st| s(get(st, "name")) == *name)
                .cloned()
                .unwrap_or(Value::Null);
            let link = get(base, "link");
            let stats = get(base, "stats");
            let devtype = s(get(base, "devtype"));
            let up = get(&status, "up")
                .as_bool()
                .or_else(|| get(base, "up").as_bool())
                .unwrap_or(false);
            let mac = {
                let m = s(get(base, "mac"));
                if m.is_empty() { s(get(&status, "macaddr")) } else { m }
            };
            devices.push(NetDevice {
                name: name.clone(),
                devtype: if devtype.is_empty() {
                    "other".to_string()
                } else {
                    devtype
                },
                up,
                carrier: get(link, "carrier").as_bool().unwrap_or(up),
                mac: mac.if_empty("-"),
                mtu: if !get(&status, "mtu").is_null() {
                    f(get(&status, "mtu"))
                } else {
                    f(get(base, "mtu"))
                },
                speed: if !get(link, "speed").is_null() {
                    f(get(link, "speed"))
                } else {
                    f(get(&status, "speed"))
                },
                rx_bytes: if !get(stats, "rx_bytes").is_null() {
                    f(get(stats, "rx_bytes"))
                } else {
                    f(get(&status, "rx_bytes"))
                },
                tx_bytes: if !get(stats, "tx_bytes").is_null() {
                    f(get(stats, "tx_bytes"))
                } else {
                    f(get(&status, "tx_bytes"))
                },
                rx_packets: if !get(stats, "rx_packets").is_null() {
                    f(get(stats, "rx_packets"))
                } else {
                    f(get(&status, "rx_packets"))
                },
                tx_packets: if !get(stats, "tx_packets").is_null() {
                    f(get(stats, "tx_packets"))
                } else {
                    f(get(&status, "tx_packets"))
                },
            });
        }
        devices.sort_by(|a, b| {
            let rank = |t: &str| match t {
                "bridge" => 0,
                "ethernet" | "dsa" => 1,
                "wireless" => 2,
                "vlan" => 3,
                "tunnel" => 4,
                _ => 5,
            };
            rank(&a.devtype)
                .cmp(&rank(&b.devtype))
                .then_with(|| a.name.cmp(&b.name))
        });
    }

    let radios = parse_radios(&wireless);
    Ok(NetworkData {
        interfaces,
        devices,
        radios,
    })
}

pub fn parse_radios(wireless: &Value) -> Vec<Radio> {
    let mut radios = Vec::new();
    if let Some(map) = wireless.as_object() {
        for (name, value) in map {
            let iw = get(value, "iwinfo");
            let config = get(value, "config");
            let chip = s(get(get(iw, "hardware"), "name")).if_empty("-");
            let band = s(get(config, "band")).to_uppercase();
            let channel = {
                let c = s(get(iw, "channel"));
                if c.is_empty() {
                    s(get(config, "channel"))
                } else {
                    c
                }
            };
            let protocols = {
                let text = s(get(iw, "hwmodes_text"));
                if !text.is_empty() {
                    text
                } else if let Some(arr) = get(iw, "hwmodes").as_array() {
                    arr.iter().map(|v| s(v)).collect::<Vec<_>>().join("/")
                } else {
                    "-".to_string()
                }
            };
            let mut interfaces = Vec::new();
            if let Some(list) = get(value, "interfaces").as_array() {
                for iface in list {
                    let ifi = get(iface, "iwinfo");
                    let encryption = {
                        let enc = get(ifi, "encryption");
                        if get(enc, "enabled").as_bool().unwrap_or(false) {
                            let mut bits = Vec::new();
                            if let Some(wpa) = get(enc, "wpa").as_array() {
                                let names: Vec<String> = wpa
                                    .iter()
                                    .map(|v| match v.as_i64().unwrap_or(0) {
                                        1 => "WPA".to_string(),
                                        2 => "WPA2".to_string(),
                                        3 => "WPA3".to_string(),
                                        _ => s(v),
                                    })
                                    .collect();
                                if !names.is_empty() {
                                    bits.push(names.join("+"));
                                }
                            }
                            if let Some(auth) = get(enc, "authentication").as_array() {
                                let names: Vec<String> = auth
                                    .iter()
                                    .map(|v| s(v).to_uppercase())
                                    .collect();
                                if !names.is_empty() {
                                    bits.push(names.join("+"));
                                }
                            }
                            let mut text = bits.join(" ");
                            if let Some(ciphers) = get(enc, "ciphers").as_array() {
                                let c: Vec<String> = ciphers
                                    .iter()
                                    .map(|v| s(v).to_uppercase())
                                    .collect();
                                if !c.is_empty() {
                                    text = format!("{} ({})", text, c.join("/"));
                                }
                            }
                            if text.trim().is_empty() {
                                "Encrypted".to_string()
                            } else {
                                text
                            }
                        } else {
                            "No encryption".to_string()
                        }
                    };
                    let bitrate = {
                        let b = f(get(ifi, "bitrate"));
                        if b > 0.0 {
                            format!("{:.1} Mbit/s", b / 1000.0)
                        } else {
                            "-".to_string()
                        }
                    };
                    let signal = {
                        let val = get(ifi, "signal");
                        if val.is_null() {
                            "-".to_string()
                        } else {
                            format!("{} dBm", s(val))
                        }
                    };
                    let noise = {
                        let val = get(ifi, "noise");
                        if val.is_null() {
                            "-".to_string()
                        } else {
                            format!("{} dBm", s(val))
                        }
                    };
                    interfaces.push(WirelessIface {
                        ifname: s(get(iface, "ifname")).if_empty("-"),
                        ssid: s(get(ifi, "ssid")).if_empty("-"),
                        bssid: s(get(ifi, "bssid")).if_empty("-"),
                        mode: {
                            let m = s(get(ifi, "mode"));
                            if m.is_empty() {
                                s(get(get(iface, "config"), "mode")).if_empty("-")
                            } else {
                                m
                            }
                        },
                        signal,
                        noise,
                        bitrate,
                        encryption,
                    });
                }
            }
            radios.push(Radio {
                name: name.clone(),
                chip,
                band: band.if_empty("-"),
                channel: channel.if_empty("-"),
                protocols,
                interfaces,
            });
        }
    }
    radios
}

#[derive(Clone, Debug, Default)]
pub struct User {
    pub mac: String,
    pub ip: String,
    pub hostname: String,
    pub nickname: String,
    pub online_code: u8,
    pub up_speed: f64,
    pub down_speed: f64,
    pub today_minutes: Option<f64>,
    pub up_flow: Option<f64>,
    pub down_flow: Option<f64>,
    pub app: String,
    pub applist: Vec<String>,
    pub url: String,
}

impl User {
    pub fn display_name(&self) -> String {
        if !self.nickname.is_empty() {
            self.nickname.clone()
        } else if !self.hostname.is_empty() {
            self.hostname.clone()
        } else if !self.mac.is_empty() {
            self.mac.clone()
        } else {
            "--".to_string()
        }
    }
    pub fn status_text(&self) -> &'static str {
        match self.online_code {
            2 => "Active",
            1 => "Online",
            _ => "Offline",
        }
    }
    pub fn has_today_duration(&self) -> Option<f64> {
        self.today_minutes
    }
}

#[derive(Clone, Debug, Default)]
pub struct WifiClient {
    pub mac: String,
    pub hostname: String,
    pub band: String,
    pub ifname: String,
    pub signal: f64,
    pub connected_time: f64,
    pub rx_rate: f64,
    pub rx_mhz: f64,
    pub rx_mcs: Option<f64>,
    pub rx_mode: String,
    pub tx_rate: f64,
    pub tx_mhz: f64,
    pub tx_mcs: Option<f64>,
    pub tx_mode: String,
}

impl WifiClient {
    pub fn display_name(&self) -> String {
        if !self.hostname.is_empty() {
            self.hostname.clone()
        } else {
            self.mac.clone()
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Lease {
    pub hostname: String,
    pub mac: String,
    pub ip: String,
    pub expires: f64,
    pub active: bool,
}

#[derive(Clone, Debug, Default)]
pub struct ClientData {
    pub support_parental: bool,
    pub oaf_version: String,
    pub users: Vec<User>,
    pub wireless: Vec<WifiClient>,
    pub dhcp4: Vec<Lease>,
    pub dhcp6: Vec<Lease>,
}

fn parse_users(payload: &Value) -> Vec<User> {
    let mut out = Vec::new();
    let list = get(get(payload, "data"), "list")
        .as_array()
        .cloned()
        .unwrap_or_default();
    for u in list {
        let online_raw = get(&u, "online");
        let online_code = match online_raw {
            Value::Number(n) => n.as_u64().unwrap_or(0) as u8,
            Value::String(text) => text.parse::<u8>().unwrap_or(0),
            Value::Bool(b) => {
                if *b {
                    1
                } else {
                    0
                }
            }
            _ => 0,
        };
        let up_speed = {
            let v = get(&u, "up_speed");
            if v.is_null() {
                f(get(&u, "tx_speed"))
            } else {
                f(v)
            }
        };
        let down_speed = {
            let v = get(&u, "down_speed");
            if v.is_null() {
                f(get(&u, "rx_speed"))
            } else {
                f(v)
            }
        };
        let am = get(&u, "today_am_active_time");
        let pm = get(&u, "today_pm_active_time");
        let today_minutes = if am.is_null() && pm.is_null() {
            None
        } else {
            Some(f(am) + f(pm))
        };
        let up_flow = if get(&u, "today_up_flow").is_null() {
            None
        } else {
            Some(f(get(&u, "today_up_flow")))
        };
        let down_flow = if get(&u, "today_down_flow").is_null() {
            None
        } else {
            Some(f(get(&u, "today_down_flow")))
        };
        let mut applist = Vec::new();
        if let Some(apps) = get(&u, "applist").as_array() {
            for a in apps {
                let name = s(get(a, "name"));
                if !name.is_empty() {
                    applist.push(name);
                }
            }
        }
        out.push(User {
            mac: s(get(&u, "mac")),
            ip: s(get(&u, "ip")),
            hostname: s(get(&u, "hostname")),
            nickname: s(get(&u, "nickname")),
            online_code,
            up_speed,
            down_speed,
            today_minutes,
            up_flow,
            down_flow,
            app: s(get(&u, "app")),
            applist,
            url: s(get(&u, "url")),
        });
    }
    out
}

fn parse_leases(payload: &Value) -> (Vec<Lease>, Vec<Lease>) {
    let parse = |key: &str, v6: bool| -> Vec<Lease> {
        get(payload, key)
            .as_array()
            .map(|arr| {
                arr.iter()
                    .map(|item| Lease {
                        hostname: s(get(item, "hostname")),
                        mac: s(get(item, "macaddr")),
                        ip: if v6 {
                            s(get(item, "ip6addr"))
                        } else {
                            s(get(item, "ipaddr"))
                        },
                        expires: f(get(item, "expires")),
                        active: get(item, "active").as_bool().unwrap_or(true),
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    (parse("dhcp_leases", false), parse("dhcp6_leases", true))
}

pub fn fetch_clients(device: &Device, session: &str, previous_support: Option<bool>) -> Result<ClientData, String> {
    let ub = Ub::new(device, session)?;
    let mut out = ClientData::default();
    let oaf = ub.call("appfilter", "get_oaf_status", json!({}));
    match oaf {
        Ok(payload) => {
            out.support_parental = true;
            out.oaf_version = s(get(get(&payload, "data"), "version")).if_empty("--");
        }
        Err(_) => {
            out.support_parental = previous_support.unwrap_or(false);
        }
    }
    if out.support_parental {
        if let Ok(payload) = ub.call("appfilter", "get_all_users", json!({"flag": 3})) {
            out.users = parse_users(&payload);
        }
    }
    let leases_payload = ub
        .call("luci-rpc", "getDHCPLeases", json!({}))
        .unwrap_or(Value::Null);
    let (v4, v6) = parse_leases(&leases_payload);
    out.dhcp4 = v4;
    out.dhcp6 = v6;

    let wireless = ub
        .call("luci-rpc", "getWirelessDevices", json!({}))
        .unwrap_or(Value::Null);
    let radios = parse_radios(&wireless);
    let mut ifaces: Vec<(String, String)> = Vec::new();
    for r in &radios {
        for i in &r.interfaces {
            if !i.ifname.is_empty() && i.ifname != "-" {
                ifaces.push((i.ifname.clone(), r.band.clone()));
            }
        }
    }
    let mut hostname_by_mac = std::collections::HashMap::new();
    for l in out.dhcp4.iter().chain(out.dhcp6.iter()) {
        if !l.mac.is_empty() && !l.hostname.is_empty() {
            hostname_by_mac.insert(l.mac.to_uppercase(), l.hostname.clone());
        }
    }
    for (ifname, band) in ifaces {
        let payload = ub
            .call("iwinfo", "assoclist", json!({"device": ifname}))
            .unwrap_or(Value::Null);
        let results = get(&payload, "results")
            .as_array()
            .cloned()
            .unwrap_or_default();
        for c in results {
            let mac = s(get(&c, "mac"));
            let hostname = hostname_by_mac
                .get(&mac.to_uppercase())
                .cloned()
                .unwrap_or_default();
            let rx = get(&c, "rx");
            let tx = get(&c, "tx");
            let rate_mode = |info: &Value| -> String {
                if get(info, "eht").as_bool().unwrap_or(false) {
                    "eht".to_string()
                } else if get(info, "he").as_bool().unwrap_or(false) {
                    "he".to_string()
                } else if get(info, "vht").as_bool().unwrap_or(false) {
                    "vht".to_string()
                } else if get(info, "ht").as_bool().unwrap_or(false) {
                    "ht".to_string()
                } else {
                    String::new()
                }
            };
            out.wireless.push(WifiClient {
                mac: mac.clone(),
                hostname,
                band: band.clone(),
                ifname: ifname.clone(),
                signal: f(get(&c, "signal")),
                connected_time: f(get(&c, "connected_time")),
                rx_rate: f(get(rx, "rate")),
                rx_mhz: f(get(rx, "mhz")),
                rx_mcs: get(rx, "mcs").as_f64(),
                rx_mode: rate_mode(rx),
                tx_rate: f(get(tx, "rate")),
                tx_mhz: f(get(tx, "mhz")),
                tx_mcs: get(tx, "mcs").as_f64(),
                tx_mode: rate_mode(tx),
            });
        }
    }
    Ok(out)
}

#[derive(Clone, Debug, Default)]
pub struct StatsDevice {
    pub name: String,
    pub devtype: String,
    pub mac: String,
}

pub fn fetch_stats_devices(device: &Device, session: &str) -> Result<Vec<StatsDevice>, String> {
    let ub = Ub::new(device, session)?;
    let payload = ub.call("luci-rpc", "getNetworkDevices", json!({}))?;
    let mut list = Vec::new();
    if let Some(map) = payload.as_object() {
        for (name, dev) in map {
            if name == "lo" || get(dev, "up").as_bool() == Some(false) {
                continue;
            }
            list.push(StatsDevice {
                name: name.clone(),
                devtype: s(get(dev, "devtype")),
                mac: s(get(dev, "mac")),
            });
        }
    }
    list.sort_by(|a, b| {
        if a.name == "br-lan" {
            std::cmp::Ordering::Less
        } else if b.name == "br-lan" {
            std::cmp::Ordering::Greater
        } else {
            a.name.cmp(&b.name)
        }
    });
    Ok(list)
}

/// Fetch realtime stats raw rows: `[time, a, b, c]`.
/// For `mode=interface`: a = rx_bytes, c = tx_bytes.
/// For `mode=load`: a/b/c = 1/5/15 minute load values * 100.
pub fn fetch_realtime(
    device: &Device,
    session: &str,
    mode: &str,
    iface: Option<&str>,
) -> Result<Vec<[f64; 4]>, String> {
    let ub = Ub::new(device, session)?;
    let args = match mode {
        "load" => json!({"mode": "load"}),
        _ => json!({"mode": "interface", "device": iface.unwrap_or("br-lan")}),
    };
    let payload = ub.call("luci", "getRealtimeStats", args)?;
    let rows = get(&payload, "result")
        .as_array()
        .cloned()
        .unwrap_or_default();
    let mut out = Vec::new();
    for row in rows {
        if let Some(a) = row.as_array() {
            if a.len() >= 4 {
                out.push([f(&a[0]), f(&a[1]), f(&a[2]), f(&a[3])]);
            }
        }
    }
    Ok(out)
}

pub fn fetch_processes(device: &Device, session: &str) -> Result<Vec<(String, String, String)>, String> {
    let ub = Ub::new(device, session)?;
    let payload = ub.call("luci", "getProcessList", json!({}))?;
    let list = payload
        .get("result")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let mut out = Vec::new();
    for p in list {
        let pid = s(get(&p, "PID"));
        let user = s(get(&p, "USER"));
        let command = s(get(&p, "COMMAND"));
        if !command.is_empty() {
            out.push((pid, user, command));
        }
    }
    Ok(out)
}

pub fn fetch_startup(device: &Device, session: &str) -> Result<Vec<(String, bool, String)>, String> {
    let ub = Ub::new(device, session)?;
    let payload = ub.call("rc", "list", json!({}))?;
    let mut out = Vec::new();
    if let Some(map) = payload.as_object() {
        for (name, value) in map {
            let enabled = get(value, "enabled").as_bool().unwrap_or(false);
            let running = get(value, "running").as_bool().unwrap_or(false);
            out.push((name.clone(), enabled, if running { "running".into() } else { "stopped".into() }));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
}

pub fn fetch_routes(device: &Device, session: &str) -> Result<String, String> {
    let ub = Ub::new(device, session)?;
    let payload = ub.call(
        "file",
        "exec",
        json!({"command": "/sbin/ip", "params": ["-4", "route", "show", "table", "all"], "env": null}),
    )?;
    Ok(s(get(&payload, "stdout")))
}

pub fn reboot(device: &Device, session: &str) -> Result<(), String> {
    let ub = Ub::new(device, session)?;
    match ub.call("system", "reboot", json!({})) {
        Ok(_) => Ok(()),
        Err(e) => {
            // Routers often drop the connection while rebooting; treat a
            // network error after sending the command as accepted.
            if e.contains("Network") || e.contains("Invalid response") || e.contains("timeout") {
                Ok(())
            } else {
                Err(e)
            }
        }
    }
}

pub fn factory_reset(device: &Device, session: &str) -> Result<(), String> {
    let ub = Ub::new(device, session)?;
    match ub.call(
        "file",
        "exec",
        json!({"command": "/sbin/firstboot", "params": ["-r", "-y"], "env": null}),
    ) {
        Ok(_) => Ok(()),
        Err(e) => {
            if e.contains("Network") || e.contains("Invalid response") || e.contains("timeout") {
                Ok(())
            } else {
                Err(e)
            }
        }
    }
}
