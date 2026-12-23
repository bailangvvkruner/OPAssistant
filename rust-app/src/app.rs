use crate::api::{self, ClientData, HomeData, NetworkData, PortInfo, StatsDevice, User};
use crate::store::{
    load_devices, normalize_host, save_devices, validate_host, validate_name, validate_password,
    validate_port, validate_username, Device,
};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

pub type Job = Box<dyn FnOnce(&mut OpApp) + Send>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    DeviceList,
    Home,
    Statistics,
    Clients,
    Network,
    Apps,
    Processes,
    Startup,
    Routes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormField {
    Host,
    Username,
    Password,
    Port,
    Name,
}

#[derive(Clone, Debug)]
pub struct DeviceForm {
    pub host: String,
    pub port: String,
    pub username: String,
    pub password: String,
    pub name: String,
    pub use_https: bool,
}

impl DeviceForm {
    /// Toggle HTTPS and move the standard plain/secure port with it.
    /// Custom ports entered by the user are preserved.
    pub fn set_use_https(&mut self, enabled: bool) {
        if self.use_https == enabled {
            return;
        }
        self.use_https = enabled;
        if enabled {
            if self.port.trim().is_empty() || self.port.trim() == "80" {
                self.port = "443".to_string();
            }
        } else if self.port.trim() == "443" {
            self.port = "80".to_string();
        }
    }
}

impl Default for DeviceForm {
    fn default() -> Self {
        Self {
            host: String::new(),
            port: "80".to_string(),
            username: "root".to_string(),
            password: String::new(),
            name: "OpenWrt".to_string(),
            use_https: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct DeviceFormModal {
    pub editing_id: Option<String>,
    pub form: DeviceForm,
    pub active_field: Option<FormField>,
    pub focus_seq: u64,
    pub error: String,
}

impl DeviceFormModal {
    pub fn new_add() -> Self {
        Self {
            editing_id: None,
            form: DeviceForm::default(),
            active_field: None,
            focus_seq: 0,
            error: String::new(),
        }
    }

    pub fn new_edit(device: &Device) -> Self {
        Self {
            editing_id: Some(device.id.clone()),
            form: DeviceForm {
                host: normalize_host(&device.ip),
                port: device.port.clone(),
                username: device.username.clone(),
                password: device.password.clone(),
                name: device.name.clone(),
                use_https: device.use_https,
            },
            active_field: None,
            focus_seq: 0,
            error: String::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub enum Modal {
    None,
    DeviceForm(DeviceFormModal),
    AppMenu,
    DeviceMenu { device_id: String },
    DeleteConfirm { device_id: String },
    PortDetail(Box<PortInfo>),
    UserDetail(Box<User>),
    RebootConfirm,
    ResetConfirm,
    Message { title: String, lines: Vec<String> },
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SafeArea {
    pub top: f32,
    pub bottom: f32,
    pub left: f32,
    pub right: f32,
    pub ime: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Toast {
    pub text: String,
    pub at: Option<Instant>,
}

pub struct OpApp {
    pub page: Page,
    pub devices: Vec<Device>,
    pub data_dir: PathBuf,
    pub current: Option<Device>,
    pub session: String,
    pub modal: Modal,
    pub toast: Toast,
    pub safe: SafeArea,
    pub loading_login: Option<String>,

    pub home: Option<HomeData>,
    pub home_loading: bool,
    pub home_error: Option<String>,
    pub home_last_fetch: Instant,
    pub home_loaded: bool,

    pub stat_devices: Vec<StatsDevice>,
    pub stat_selected: Option<String>,
    pub stat_bw_points: Vec<[f64; 2]>,
    pub stat_load_points: Vec<[f64; 3]>,
    pub stat_error: Option<String>,
    pub stat_loading: bool,
    pub stat_last_fetch: Instant,
    pub stat_refresh_now: bool,
    pub stat_tab: usize,
    pub stat_loaded: bool,

    pub clients: ClientData,
    pub client_tab: usize,
    pub clients_loading: bool,
    pub clients_last_fetch: Instant,
    pub clients_loaded: bool,

    pub network: NetworkData,
    pub network_tab: usize,
    pub network_loading: bool,
    pub network_last_fetch: Instant,
    pub network_loaded: bool,
    pub network_error: Option<String>,

    pub proc_list: Vec<(String, String, String)>,
    pub proc_error: Option<String>,
    pub proc_loading: bool,
    pub startup_list: Vec<(String, bool, String)>,
    pub startup_error: Option<String>,
    pub startup_loading: bool,
    pub routes_text: String,
    pub routes_error: Option<String>,
    pub routes_loading: bool,
    pub sub_loaded: bool,

    pub reboot_working: bool,
    pub reset_working: bool,
    pub reboot_done: bool,

    tx: Sender<Job>,
    rx: Receiver<Job>,
}

impl OpApp {
    pub fn new(data_dir: PathBuf) -> Self {
        let devices = load_devices(&data_dir);
        let (tx, rx) = mpsc::channel();
        let old = Instant::now() - Duration::from_secs(60);
        Self {
            page: Page::DeviceList,
            devices,
            data_dir,
            current: None,
            session: String::new(),
            modal: Modal::None,
            toast: Toast::default(),
            safe: SafeArea::default(),
            loading_login: None,
            home: None,
            home_loading: false,
            home_error: None,
            home_last_fetch: old,
            home_loaded: false,
            stat_devices: Vec::new(),
            stat_selected: None,
            stat_bw_points: Vec::new(),
            stat_load_points: Vec::new(),
            stat_error: None,
            stat_loading: false,
            stat_last_fetch: old,
            stat_refresh_now: false,
            stat_tab: 0,
            stat_loaded: false,
            clients: ClientData::default(),
            client_tab: 0,
            clients_loading: false,
            clients_last_fetch: old,
            clients_loaded: false,
            network: NetworkData::default(),
            network_tab: 0,
            network_loading: false,
            network_last_fetch: old,
            network_loaded: false,
            network_error: None,
            proc_list: Vec::new(),
            proc_error: None,
            proc_loading: false,
            startup_list: Vec::new(),
            startup_error: None,
            startup_loading: false,
            routes_text: String::new(),
            routes_error: None,
            routes_loading: false,
            sub_loaded: false,
            reboot_working: false,
            reset_working: false,
            reboot_done: false,
            tx,
            rx,
        }
    }

    pub fn persist(&self) {
        save_devices(&self.data_dir, &self.devices);
    }

    pub fn toast(&mut self, text: impl Into<String>) {
        self.toast = Toast {
            text: text.into(),
            at: Some(Instant::now()),
        };
    }

    fn old_time() -> Instant {
        Instant::now() - Duration::from_secs(60)
    }

    pub fn spawn_job(
        &self,
        ctx: &egui::Context,
        job: impl FnOnce() -> Job + Send + 'static,
    ) {
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let apply = job();
            let _ = tx.send(apply);
            ctx.request_repaint();
        });
    }

    pub fn poll_jobs(&mut self) {
        while let Ok(job) = self.rx.try_recv() {
            job(self);
        }
    }

    pub fn open_add_device(&mut self) {
        self.modal = Modal::DeviceForm(DeviceFormModal::new_add());
    }

    pub fn open_edit_device(&mut self, id: &str) {
        if let Some(dev) = self.devices.iter().find(|d| d.id == id).cloned() {
            self.modal = Modal::DeviceForm(DeviceFormModal::new_edit(&dev));
        }
    }

    pub fn submit_device_form(&mut self) {
        let Modal::DeviceForm(ref mut modal) = self.modal else {
            return;
        };
        let form = modal.form.clone();
        let editing_id = modal.editing_id.clone();
        let host = normalize_host(&form.host);
        if host.is_empty() {
            modal.error = "Host address is required".to_string();
            return;
        }
        if !validate_host(&host) {
            modal.error = "Invalid host address".to_string();
            return;
        }
        if !validate_port(&form.port) {
            modal.error = "Port must be between 1 and 65535".to_string();
            return;
        }
        if !validate_username(&form.username) {
            modal.error = "Invalid username".to_string();
            return;
        }
        if let Err(e) = validate_password(&form.password) {
            modal.error = e;
            return;
        }
        if !validate_name(&form.name) {
            modal.error = "Remark is required (max 64 chars)".to_string();
            return;
        }
        if let Some(id) = editing_id {
            if let Some(dev) = self.devices.iter_mut().find(|d| d.id == id) {
                dev.name = form.name;
                dev.ip = host;
                dev.port = form.port.trim().to_string();
                dev.username = form.username;
                dev.password = form.password;
                dev.use_https = form.use_https;
                dev.sysauth = None;
                dev.online = false;
            }
            self.persist();
            self.modal = Modal::None;
            self.toast("Edit successful");
        } else {
            let dev = Device {
                id: Device::new_id(),
                name: form.name,
                ip: host,
                port: form.port.trim().to_string(),
                username: form.username,
                password: form.password,
                use_https: form.use_https,
                sysauth: None,
                support_parental_control: None,
                online: false,
            };
            self.devices.push(dev);
            self.persist();
            self.modal = Modal::None;
            self.toast("Add successful");
        }
    }

    pub fn delete_device(&mut self, id: &str) {
        self.devices.retain(|d| d.id != id);
        if self.current.as_ref().map(|d| d.id.as_str()) == Some(id) {
            self.current = None;
            self.page = Page::DeviceList;
        }
        self.persist();
        self.modal = Modal::None;
        self.toast("Deleted");
    }

    pub fn connect_device(&mut self, id: &str, ctx: &egui::Context) {
        if self.loading_login.is_some() {
            return;
        }
        let Some(dev) = self.devices.iter().find(|d| d.id == id).cloned() else {
            return;
        };
        self.loading_login = Some(id.to_string());
        let dev_for_job = dev.clone();
        self.spawn_job(ctx, move || {
            let result = api::login(&dev_for_job);
            Box::new(move |app: &mut OpApp| {
                app.on_login_result(dev_for_job, result);
            })
        });
    }

    fn on_login_result(&mut self, dev: Device, result: Result<String, String>) {
        self.loading_login = None;
        match result {
            Ok(session) => {
                if let Some(saved) = self.devices.iter_mut().find(|d| d.id == dev.id) {
                    saved.sysauth = Some(session.clone());
                    saved.online = true;
                }
                self.persist();
                self.current = Some(dev.clone());
                self.session = session;
                self.home = None;
                self.home_loaded = false;
                self.home_loading = false;
                self.home_last_fetch = Self::old_time();
                self.stat_devices.clear();
                self.stat_selected = None;
                self.stat_bw_points.clear();
                self.stat_load_points.clear();
                self.stat_loading = false;
                self.stat_loaded = false;
                self.stat_last_fetch = Self::old_time();
                self.clients = ClientData::default();
                self.clients_loaded = false;
                self.clients_loading = false;
                self.clients_last_fetch = Self::old_time();
                self.client_tab = 0;
                self.network = NetworkData::default();
                self.network_loaded = false;
                self.network_loading = false;
                self.network_last_fetch = Self::old_time();
                self.network_tab = 0;
                self.page = Page::Home;
                self.toast("Connection successful");
            }
            Err(err) => {
                self.modal = Modal::Message {
                    title: "Connection failed".to_string(),
                    lines: vec![err],
                };
            }
        }
    }

    /// Determine whether the router has the appfilter / parental-control module.
    pub fn request_oaf_status(&mut self, ctx: &egui::Context) {
        let Some(dev) = self.current.clone() else {
            return;
        };
        let session = self.session.clone();
        let id = dev.id.clone();
        self.spawn_job(ctx, move || {
            let ub = api::Ub::new(&dev, &session);
            let (supported, version) = match ub {
                Ok(ub) => match ub.call("appfilter", "get_oaf_status", serde_json::json!({})) {
                    Ok(payload) => {
                        let version = payload
                            .pointer("/data/version")
                            .and_then(|v| v.as_str())
                            .unwrap_or("--")
                            .to_string();
                        (true, Some(version))
                    }
                    Err(_) => (false, None),
                },
                Err(_) => (false, None),
            };
            Box::new(move |app: &mut OpApp| {
                if app.current.as_ref().map(|d| d.id.as_str()) == Some(id.as_str()) {
                    if let Some(device) = app.devices.iter_mut().find(|d| d.id == id) {
                        device.support_parental_control = Some(supported);
                    }
                    if let Some(device) = app.current.as_mut() {
                        device.support_parental_control = Some(supported);
                    }
                    if supported {
                        if let Some(v) = version {
                            app.clients.oaf_version = v;
                        }
                    }
                    app.persist();
                }
            })
        });
    }

    pub fn enter_page(&mut self, page: Page) {
        self.page = page;
        match page {
            Page::Home => {
                self.home_last_fetch = Self::old_time();
                if !self.home_loaded {
                    self.home_loading = false;
                }
            }
            Page::Statistics => {
                self.stat_last_fetch = Self::old_time();
                self.stat_loading = false;
                self.stat_refresh_now = true;
                if !self.stat_loaded {
                    self.stat_devices.clear();
                    self.stat_selected = None;
                    self.stat_bw_points.clear();
                    self.stat_load_points.clear();
                }
            }
            Page::Clients => {
                self.clients_last_fetch = Self::old_time();
                self.clients_loading = false;
                self.client_tab = 0;
            }
            Page::Network => {
                self.network_last_fetch = Self::old_time();
                self.network_loading = false;
                if !self.network_loaded {
                    self.network = NetworkData::default();
                }
            }
            Page::Processes | Page::Startup | Page::Routes => {
                self.sub_loaded = false;
                self.proc_loading = false;
                self.startup_loading = false;
                self.routes_loading = false;
                self.proc_error = None;
                self.startup_error = None;
                self.routes_error = None;
                self.proc_list.clear();
                self.startup_list.clear();
                self.routes_text.clear();
            }
            _ => {}
        }
    }

    pub fn go_device_list(&mut self) {
        self.page = Page::DeviceList;
        self.modal = Modal::None;
    }

    pub fn request_home(&mut self, ctx: &egui::Context) {
        if self.home_loading {
            return;
        }
        let Some(dev) = self.current.clone() else {
            return;
        };
        let session = self.session.clone();
        let id = dev.id.clone();
        self.home_loading = true;
        self.spawn_job(ctx, move || {
            let result = api::fetch_home(&dev, &session);
            Box::new(move |app: &mut OpApp| {
                if app.current.as_ref().map(|d| d.id.as_str()) != Some(id.as_str()) {
                    return;
                }
                app.home_loading = false;
                app.home_last_fetch = Instant::now();
                match result {
                    Ok(data) => {
                        app.home = Some(data);
                        app.home_error = None;
                        app.home_loaded = true;
                        if app.network.interfaces.is_empty() {
                            // ports data is part of home; no-op here
                        }
                    }
                    Err(e) => {
                        app.home_error = Some(e);
                        app.home_loaded = true;
                    }
                }
            })
        });
    }

    pub fn request_statistics(&mut self, ctx: &egui::Context) {
        if self.stat_loading {
            return;
        }
        let Some(dev) = self.current.clone() else {
            return;
        };
        let session = self.session.clone();
        let dev_id = dev.id.clone();
        let requested_iface = self.stat_selected.clone();
        self.stat_loading = true;
        self.stat_refresh_now = false;
        self.spawn_job(ctx, move || {
            let devices = api::fetch_stats_devices(&dev, &session);
            let iface = requested_iface
                .clone()
                .or_else(|| {
                    devices
                        .as_ref()
                        .ok()
                        .and_then(|list| list.first().map(|d| d.name.clone()))
                })
                .unwrap_or_else(|| "br-lan".to_string());
            let bw = api::fetch_realtime(&dev, &session, "interface", Some(&iface));
            let load = api::fetch_realtime(&dev, &session, "load", None);
            Box::new(move |app: &mut OpApp| {
                if app.current.as_ref().map(|d| d.id.as_str()) != Some(dev_id.as_str()) {
                    return;
                }
                app.stat_loading = false;
                app.stat_last_fetch = Instant::now();
                app.stat_loaded = true;
                if let Ok(list) = devices {
                    app.stat_devices = list;
                }
                if app.stat_selected.is_none()
                    && !app
                        .stat_devices
                        .iter()
                        .any(|d| d.name == app.stat_selected.clone().unwrap_or_default())
                {
                    app.stat_selected = Some(iface.clone());
                }
                if app.stat_selected.as_deref() == Some(iface.as_str()) {
                    match bw {
                        Ok(rows) => {
                            app.stat_bw_points = raw_rows_to_rates(&rows);
                            app.stat_error = None;
                        }
                        Err(e) => {
                            app.stat_error = Some(e);
                        }
                    }
                } else {
                    app.stat_refresh_now = true;
                }
                if let Ok(rows) = load {
                    app.stat_load_points = raw_rows_to_load(&rows);
                }
            })
        });
    }

    pub fn request_clients(&mut self, ctx: &egui::Context) {
        if self.clients_loading {
            return;
        }
        let Some(dev) = self.current.clone() else {
            return;
        };
        let session = self.session.clone();
        let id = dev.id.clone();
        let previous_support = dev.support_parental_control;
        self.clients_loading = true;
        self.spawn_job(ctx, move || {
            let result = api::fetch_clients(&dev, &session, previous_support);
            Box::new(move |app: &mut OpApp| {
                if app.current.as_ref().map(|d| d.id.as_str()) != Some(id.as_str()) {
                    return;
                }
                app.clients_loading = false;
                app.clients_last_fetch = Instant::now();
                app.clients_loaded = true;
                if let Ok(data) = result {
                    let support = data.support_parental;
                    app.clients = data;
                    if let Some(d) = app.current.as_mut() {
                        d.support_parental_control = Some(support);
                    }
                    if let Some(d) = app.devices.iter_mut().find(|d| d.id == id) {
                        d.support_parental_control = Some(support);
                    }
                    app.persist();
                }
            })
        });
    }

    pub fn request_network(&mut self, ctx: &egui::Context) {
        if self.network_loading {
            return;
        }
        let Some(dev) = self.current.clone() else {
            return;
        };
        let session = self.session.clone();
        let id = dev.id.clone();
        self.network_loading = true;
        self.spawn_job(ctx, move || {
            let result = api::fetch_network(&dev, &session);
            Box::new(move |app: &mut OpApp| {
                if app.current.as_ref().map(|d| d.id.as_str()) != Some(id.as_str()) {
                    return;
                }
                app.network_loading = false;
                app.network_last_fetch = Instant::now();
                app.network_loaded = true;
                match result {
                    Ok(data) => {
                        app.network = data;
                        app.network_error = None;
                    }
                    Err(e) => app.network_error = Some(e),
                }
            })
        });
    }

    fn request_app_subpage(&mut self, ctx: &egui::Context) {
        match self.page {
            Page::Processes => {
                if self.proc_loading {
                    return;
                }
                let Some(dev) = self.current.clone() else {
                    return;
                };
                let session = self.session.clone();
                let id = dev.id.clone();
                self.proc_loading = true;
                self.spawn_job(ctx, move || {
                    let result = api::fetch_processes(&dev, &session);
                    Box::new(move |app: &mut OpApp| {
                        if app.current.as_ref().map(|d| d.id.as_str()) != Some(id.as_str()) {
                            return;
                        }
                        app.proc_loading = false;
                        app.sub_loaded = true;
                        match result {
                            Ok(list) => {
                                app.proc_list = list;
                                app.proc_error = None;
                            }
                            Err(e) => app.proc_error = Some(e),
                        }
                    })
                });
            }
            Page::Startup => {
                if self.startup_loading {
                    return;
                }
                let Some(dev) = self.current.clone() else {
                    return;
                };
                let session = self.session.clone();
                let id = dev.id.clone();
                self.startup_loading = true;
                self.spawn_job(ctx, move || {
                    let result = api::fetch_startup(&dev, &session);
                    Box::new(move |app: &mut OpApp| {
                        if app.current.as_ref().map(|d| d.id.as_str()) != Some(id.as_str()) {
                            return;
                        }
                        app.startup_loading = false;
                        app.sub_loaded = true;
                        match result {
                            Ok(list) => {
                                app.startup_list = list;
                                app.startup_error = None;
                            }
                            Err(e) => app.startup_error = Some(e),
                        }
                    })
                });
            }
            Page::Routes => {
                if self.routes_loading {
                    return;
                }
                let Some(dev) = self.current.clone() else {
                    return;
                };
                let session = self.session.clone();
                let id = dev.id.clone();
                self.routes_loading = true;
                self.spawn_job(ctx, move || {
                    let result = api::fetch_routes(&dev, &session);
                    Box::new(move |app: &mut OpApp| {
                        if app.current.as_ref().map(|d| d.id.as_str()) != Some(id.as_str()) {
                            return;
                        }
                        app.routes_loading = false;
                        app.sub_loaded = true;
                        match result {
                            Ok(text) => {
                                app.routes_text = text;
                                app.routes_error = None;
                            }
                            Err(e) => app.routes_error = Some(e),
                        }
                    })
                });
            }
            _ => {}
        }
    }

    pub fn do_reboot(&mut self, ctx: &egui::Context) {
        if self.reboot_working {
            return;
        }
        let Some(dev) = self.current.clone() else {
            return;
        };
        let session = self.session.clone();
        self.reboot_working = true;
        self.modal = Modal::None;
        self.spawn_job(ctx, move || {
            let result = api::reboot(&dev, &session);
            Box::new(move |app: &mut OpApp| {
                app.reboot_working = false;
                match result {
                    Ok(()) => {
                        app.reboot_done = true;
                        app.toast("Reboot command sent");
                        app.modal = Modal::Message {
                            title: "Rebooting".to_string(),
                            lines: vec![
                                "The device is rebooting.".to_string(),
                                "Please wait about 60 seconds before reconnecting.".to_string(),
                            ],
                        };
                    }
                    Err(e) => {
                        app.modal = Modal::Message {
                            title: "Reboot failed".to_string(),
                            lines: vec![e],
                        };
                    }
                }
            })
        });
    }

    pub fn do_factory_reset(&mut self, ctx: &egui::Context) {
        if self.reset_working {
            return;
        }
        let Some(dev) = self.current.clone() else {
            return;
        };
        let session = self.session.clone();
        self.reset_working = true;
        self.modal = Modal::None;
        self.spawn_job(ctx, move || {
            let result = api::factory_reset(&dev, &session);
            Box::new(move |app: &mut OpApp| {
                app.reset_working = false;
                match result {
                    Ok(()) => {
                        app.modal = Modal::Message {
                            title: "Factory reset".to_string(),
                            lines: vec![
                                "Factory reset was started.".to_string(),
                                "The device will reboot into its default configuration.".to_string(),
                            ],
                        };
                    }
                    Err(e) => {
                        app.modal = Modal::Message {
                            title: "Factory reset failed".to_string(),
                            lines: vec![e],
                        };
                    }
                }
            })
        });
    }

    pub fn tick(&mut self, ctx: &egui::Context) {
        match self.page {
            Page::Home => {
                if !self.home_loading
                    && (self.home.is_none() || self.home_last_fetch.elapsed() >= Duration::from_secs(3))
                {
                    self.request_home(ctx);
                }
            }
            Page::Statistics => {
                if !self.stat_loading
                    && (self.stat_refresh_now
                        || !self.stat_loaded
                        || self.stat_last_fetch.elapsed() >= Duration::from_secs(3))
                {
                    self.request_statistics(ctx);
                }
            }
            Page::Clients => {
                if !self.clients_loading
                    && (!self.clients_loaded
                        || self.clients_last_fetch.elapsed() >= Duration::from_secs(3))
                {
                    self.request_clients(ctx);
                }
            }
            Page::Network => {
                if !self.network_loading
                    && (!self.network_loaded
                        || self.network_last_fetch.elapsed() >= Duration::from_secs(5))
                {
                    self.request_network(ctx);
                }
            }
            Page::Processes | Page::Startup | Page::Routes => {
                if !self.sub_loaded
                    && !self.proc_loading
                    && !self.startup_loading
                    && !self.routes_loading
                {
                    self.request_app_subpage(ctx);
                }
            }
            _ => {}
        }
    }

    pub fn active_form_field(&self) -> Option<FormField> {
        match &self.modal {
            Modal::DeviceForm(m) => m.active_field,
            _ => None,
        }
    }

    pub fn form_field_value(&self, field: FormField) -> String {
        let Modal::DeviceForm(modal) = &self.modal else {
            return String::new();
        };
        match field {
            FormField::Host => modal.form.host.clone(),
            FormField::Username => modal.form.username.clone(),
            FormField::Password => modal.form.password.clone(),
            FormField::Port => modal.form.port.clone(),
            FormField::Name => modal.form.name.clone(),
        }
    }

    pub fn set_form_field_text(&mut self, field: FormField, raw: &str) {
        let Modal::DeviceForm(ref mut modal) = self.modal else {
            return;
        };
        if modal.active_field != Some(field) {
            return;
        }
        let clean = sanitize_form_field(field, raw);
        match field {
            FormField::Host => modal.form.host = clean,
            FormField::Username => modal.form.username = clean,
            FormField::Password => modal.form.password = clean,
            FormField::Port => modal.form.port = clean,
            FormField::Name => modal.form.name = clean,
        }
        modal.error.clear();
    }

    pub fn toggle_device_https(&mut self) {
        if let Modal::DeviceForm(ref mut modal) = self.modal {
            let enabled = !modal.form.use_https;
            modal.form.set_use_https(enabled);
            modal.error.clear();
        }
    }

    pub fn add_form_char(&mut self, ch: char) {
        let Modal::DeviceForm(ref mut modal) = self.modal else {
            return;
        };
        let Some(field) = modal.active_field else {
            return;
        };
        let target = match field {
            FormField::Host => &mut modal.form.host,
            FormField::Username => &mut modal.form.username,
            FormField::Password => &mut modal.form.password,
            FormField::Port => &mut modal.form.port,
            FormField::Name => &mut modal.form.name,
        };
        if accept_form_char(field, target, ch) {
            target.push(ch);
            modal.error.clear();
        }
    }

    pub fn pop_form_char(&mut self) {
        let Modal::DeviceForm(ref mut modal) = self.modal else {
            return;
        };
        let Some(field) = modal.active_field else {
            return;
        };
        let target = match field {
            FormField::Host => &mut modal.form.host,
            FormField::Username => &mut modal.form.username,
            FormField::Password => &mut modal.form.password,
            FormField::Port => &mut modal.form.port,
            FormField::Name => &mut modal.form.name,
        };
        target.pop();
        modal.error.clear();
    }

    pub fn set_field(&mut self, field: FormField) {
        let Modal::DeviceForm(ref mut modal) = self.modal else {
            return;
        };
        modal.active_field = Some(field);
        modal.focus_seq = modal.focus_seq.wrapping_add(1);
    }

    pub fn close_keyboard(&mut self) {
        if let Modal::DeviceForm(ref mut modal) = self.modal {
            modal.active_field = None;
        }
    }
}

pub fn accept_form_char(field: FormField, current: &str, ch: char) -> bool {
    let len = current.chars().count();
    match field {
        FormField::Port => ch.is_ascii_digit() && len < 5,
        FormField::Host => {
            (ch.is_ascii_alphanumeric() || matches!(ch, ':' | '.' | '%' | '-' | '[' | ']' | '_'))
                && len < 64
        }
        FormField::Username => (ch.is_ascii_alphanumeric() || "._-@".contains(ch)) && len < 64,
        FormField::Password => ch.is_ascii_graphic() && len < 64,
        FormField::Name => !ch.is_control() && len < 64,
    }
}

pub fn sanitize_form_field(field: FormField, raw: &str) -> String {
    let mut out = String::new();
    for ch in raw.chars() {
        if accept_form_char(field, &out, ch) {
            out.push(ch);
        }
    }
    out
}

pub fn raw_rows_to_rates(rows: &[[f64; 4]]) -> Vec<[f64; 2]> {
    let mut out = Vec::new();
    for pair in rows.windows(2) {
        let prev = pair[0];
        let cur = pair[1];
        let dt = cur[0] - prev[0];
        if dt > 0.0 {
            let rx = ((cur[1] - prev[1]) / dt).max(0.0);
            let tx = ((cur[3] - prev[3]) / dt).max(0.0);
            out.push([rx, tx]);
        }
    }
    if out.len() > 60 {
        out.drain(0..out.len() - 60);
    }
    out
}

pub fn raw_rows_to_load(rows: &[[f64; 4]]) -> Vec<[f64; 3]> {
    let mut out: Vec<[f64; 3]> = rows
        .iter()
        .map(|r| [r[1] / 100.0, r[2] / 100.0, r[3] / 100.0])
        .collect();
    if out.len() > 60 {
        out.drain(0..out.len() - 60);
    }
    out
}
