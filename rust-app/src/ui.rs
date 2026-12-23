mod modals;

use crate::api::{
    self, ClientData, HomeData, NetworkData, PortInfo, User,
};
use crate::app::{FormField, Modal, OpApp, Page};
use crate::store::Device;
use egui::{
    Align, Align2, Color32, Context, CornerRadius, FontFamily, FontId, Frame, Id, Label, Layout,
    Margin, Order, Pos2, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, Vec2,
};
use std::time::Duration;

pub const WHITE: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
pub const BG: Color32 = Color32::from_rgb(0xF3, 0xF5, 0xF9);
pub const SOFT_BG: Color32 = Color32::from_rgb(0xF8, 0xFA, 0xFC);
pub const TEXT: Color32 = Color32::from_rgb(0x1F, 0x29, 0x37);
pub const MUTED: Color32 = Color32::from_rgb(0x6B, 0x72, 0x80);
pub const BORDER: Color32 = Color32::from_rgb(0xE5, 0xE7, 0xEB);
pub const PRIMARY: Color32 = Color32::from_rgb(0x25, 0x63, 0xEB);
pub const PRIMARY_SOFT: Color32 = Color32::from_rgb(0xEF, 0xF6, 0xFF);
pub const GREEN: Color32 = Color32::from_rgb(0x10, 0xB9, 0x81);
pub const GREEN_SOFT: Color32 = Color32::from_rgb(0xD1, 0xFA, 0xE5);
pub const RED: Color32 = Color32::from_rgb(0xEF, 0x44, 0x44);
pub const RED_SOFT: Color32 = Color32::from_rgb(0xFE, 0xE2, 0xE2);
pub const ORANGE: Color32 = Color32::from_rgb(0xF5, 0x9E, 0x0B);
pub const ORANGE_SOFT: Color32 = Color32::from_rgb(0xFE, 0xF3, 0xC7);
pub const BLUE_CHART: Color32 = Color32::from_rgb(0x4F, 0xAC, 0xFE);
pub const TEAL_CHART: Color32 = Color32::from_rgb(0x00, 0xC4, 0xCC);
pub const INDIGO_CHART: Color32 = Color32::from_rgb(0x63, 0x66, 0xF1);
pub const PURPLE_CHART: Color32 = Color32::from_rgb(0xA8, 0x55, 0xF7);
pub const HOVER: Color32 = Color32::from_rgb(0xF3, 0xF4, 0xF6);
pub const CODE_BG: Color32 = Color32::from_rgb(0xDD, 0xE3, 0xEE);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavIcon {
    Home,
    Chart,
    User,
    Network,
    Apps,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppIcon {
    Shield,
    Route,
    Process,
    Startup,
    Reboot,
    Reset,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HeaderIcon {
    Menu,
    Back,
    Plus,
}

pub fn card() -> Frame {
    Frame::new()
        .fill(WHITE)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(14)
        .inner_margin(Margin::same(16))
}

pub fn card_tight() -> Frame {
    Frame::new()
        .fill(WHITE)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(14)
        .inner_margin(Margin::same(12))
}

pub fn soft_box() -> Frame {
    Frame::new()
        .fill(SOFT_BG)
        .corner_radius(10)
        .inner_margin(Margin::same(10))
}

pub fn has_bottom_nav(page: Page) -> bool {
    matches!(
        page,
        Page::Home | Page::Statistics | Page::Clients | Page::Network | Page::Apps
    )
}

impl OpApp {
    pub fn header_title(&self, page: Page) -> String {
    match page {
        Page::DeviceList => "Device List".to_string(),
        Page::Home => {
            if let Some(h) = &self.home {
                if !h.model.is_empty() {
                    return h.model.clone();
                }
            }
            self.current
                .as_ref()
                .map(|d| d.name.clone())
                .unwrap_or_else(|| "OpenWrt".to_string())
        }
        Page::Statistics => "Statistics".to_string(),
        Page::Clients => "Clients".to_string(),
        Page::Network => "Network".to_string(),
        Page::Apps => "App Center".to_string(),
        Page::Processes => "Processes".to_string(),
        Page::Startup => "Startup Items".to_string(),
        Page::Routes => "Routing Table".to_string(),
    }
    }
}

impl OpApp {
    pub fn ui(&mut self, root_ui: &mut Ui) {
        let ctx = root_ui.ctx().clone();
        if !ctx.memory(|m| m.data.get_temp::<bool>(Id::new("style_ready")).unwrap_or(false)) {
            let mut visuals = egui::Visuals::light();
            visuals.panel_fill = BG;
            visuals.window_fill = WHITE;
            visuals.override_text_color = Some(TEXT);
            visuals.selection.bg_fill = PRIMARY_SOFT;
            visuals.selection.stroke = Stroke::new(1.0, PRIMARY);
            visuals.widgets.noninteractive.bg_stroke = Stroke::NONE;
            visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER);
            visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
            visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, PRIMARY);
            visuals.widgets.active.bg_stroke = Stroke::new(1.0, PRIMARY);
            visuals.window_corner_radius = CornerRadius::same(14);
            ctx.set_visuals(visuals);
            ctx.all_styles_mut(|style| {
                style.spacing.item_spacing = egui::vec2(8.0, 10.0);
                style.spacing.button_padding = egui::vec2(12.0, 8.0);
                style.animation_time = 0.08;
            });
            ctx.memory_mut(|m| m.data.insert_temp(Id::new("style_ready"), true));
        }

        self.poll_jobs();
        self.handle_keyboard_events(&ctx);
        if let Some(at) = self.toast.at {
            if at.elapsed() > Duration::from_secs(2) {
                self.toast.at = None;
            }
        }
        self.tick(&ctx);

        let page = self.page;
        let safe = self.safe;
        let modal_was_open = !matches!(self.modal, Modal::None);
        let surface = root_ui.max_rect();
        {
            let p = root_ui.painter().with_clip_rect(surface);
            p.rect_filled(surface, 0, BG);
            if safe.top > 0.0 {
                let r = Rect::from_min_max(
                    surface.left_top(),
                    Pos2::new(surface.right(), surface.top() + safe.top),
                );
                p.rect_filled(r, 0, WHITE);
            }
            if safe.bottom > 0.0 {
                let r = Rect::from_min_max(
                    Pos2::new(surface.left(), surface.bottom() - safe.bottom),
                    surface.right_bottom(),
                );
                p.rect_filled(r, 0, if has_bottom_nav(page) { WHITE } else { BG });
            }
        }
        let safe_rect = Rect::from_min_max(
            Pos2::new(surface.left() + safe.left, surface.top() + safe.top),
            Pos2::new(surface.right() - safe.right, surface.bottom() - safe.bottom),
        );
        let safe_rect = if safe_rect.width() > 80.0 && safe_rect.height() > 80.0 {
            safe_rect
        } else {
            surface
        };
        let mut safe_ui = root_ui.new_child(
            egui::UiBuilder::new()
                .max_rect(safe_rect)
                .layout(Layout::top_down(Align::Min)),
        );
        safe_ui.shrink_clip_rect(safe_rect);

        egui::Panel::top("header_panel")
            .resizable(false)
            .exact_size(56.0)
            .frame(Frame::new().fill(WHITE).inner_margin(Margin::ZERO))
            .show(&mut safe_ui, |ui| self.draw_header(ui, &ctx));

        if has_bottom_nav(page) {
            egui::Panel::bottom("nav_panel")
                .resizable(false)
                .exact_size(62.0)
                .frame(Frame::new().fill(WHITE).inner_margin(Margin::ZERO))
                .show(&mut safe_ui, |ui| self.draw_bottom_nav(ui, &ctx));
        }

        egui::CentralPanel::default()
            .frame(Frame::new().fill(BG).inner_margin(Margin::ZERO))
            .show(&mut safe_ui, |ui| {
                let scroll_id = format!("page_scroll_{page:?}");
                ScrollArea::vertical()
                    .id_salt(scroll_id)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        Frame::new()
                            .inner_margin(Margin {
                                left: 12,
                                right: 12,
                                top: 12,
                                bottom: 20,
                            })
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                match page {
                                    Page::DeviceList => self.draw_device_list(ui, &ctx),
                                    Page::Home => self.draw_home(ui, &ctx),
                                    Page::Statistics => self.draw_statistics(ui, &ctx),
                                    Page::Clients => self.draw_clients(ui, &ctx),
                                    Page::Network => self.draw_network(ui, &ctx),
                                    Page::Apps => self.draw_apps(ui, &ctx),
                                    Page::Processes => self.draw_processes(ui, &ctx),
                                    Page::Startup => self.draw_startup(ui, &ctx),
                                    Page::Routes => self.draw_routes(ui, &ctx),
                                }
                            });
                    });
            });

        self.draw_modals(&ctx, modal_was_open);
        self.draw_toast(&ctx);
        ctx.request_repaint_after(Duration::from_millis(80));
    }

    fn draw_header(&mut self, ui: &mut Ui, _ctx: &Context) {
        let rect = ui.max_rect();
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 0, WHITE);
        p.line_segment(
            [
                Pos2::new(rect.left(), rect.bottom() - 0.5),
                Pos2::new(rect.right(), rect.bottom() - 0.5),
            ],
            Stroke::new(1.0, BORDER),
        );

        let page = self.page;
        let left_icon = if page == Page::DeviceList {
            Some(HeaderIcon::Menu)
        } else {
            Some(HeaderIcon::Back)
        };
        if let Some(icon) = left_icon {
            let r = Rect::from_center_size(
                Pos2::new(rect.left() + 28.0, rect.center().y),
                egui::vec2(40.0, 40.0),
            );
            let resp = ui.interact(r, ui.id().with("header-left"), Sense::click());
            if resp.hovered() {
                p.circle_filled(r.center(), 20.0, HOVER);
            }
            match icon {
                HeaderIcon::Menu => draw_menu_icon(&p, r.shrink(10.0), TEXT),
                HeaderIcon::Back => draw_back_icon(&p, r.shrink(10.0), TEXT),
                HeaderIcon::Plus => {}
            }
            if resp.clicked() {
                match page {
                    Page::DeviceList => self.modal = Modal::AppMenu,
                    Page::Processes | Page::Startup | Page::Routes => {
                        self.enter_page(Page::Apps);
                    }
                    _ => self.go_device_list(),
                }
            }
        }

        if page == Page::DeviceList {
            let r = Rect::from_center_size(
                Pos2::new(rect.right() - 28.0, rect.center().y),
                egui::vec2(40.0, 40.0),
            );
            let resp = ui.interact(r, ui.id().with("header-add"), Sense::click());
            if resp.hovered() {
                p.circle_filled(r.center(), 20.0, HOVER);
            }
            draw_plus_icon(&p, r.shrink(10.0), PRIMARY);
            if resp.clicked() {
                self.open_add_device();
            }
        }

        let title = self.header_title(page);
        p.text(
            Pos2::new(rect.center().x, rect.center().y),
            Align2::CENTER_CENTER,
            title,
            FontId::new(19.0, FontFamily::Proportional),
            TEXT,
        );
    }

    fn draw_bottom_nav(&mut self, ui: &mut Ui, _ctx: &Context) {
        let rect = ui.max_rect();
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 0, WHITE);
        p.line_segment(
            [
                Pos2::new(rect.left(), rect.top() + 0.5),
                Pos2::new(rect.right(), rect.top() + 0.5),
            ],
            Stroke::new(1.0, BORDER),
        );
        let items = [
            (Page::Home, "Home", NavIcon::Home),
            (Page::Statistics, "Statistics", NavIcon::Chart),
            (Page::Clients, "Clients", NavIcon::User),
            (Page::Network, "Network", NavIcon::Network),
            (Page::Apps, "Apps", NavIcon::Apps),
        ];
        let w = rect.width() / items.len() as f32;
        for (i, (target, label, icon)) in items.iter().enumerate() {
            let cell = Rect::from_min_size(
                Pos2::new(rect.left() + i as f32 * w, rect.top()),
                egui::vec2(w, rect.height()),
            );
            let resp = ui.interact(cell, ui.id().with(("nav", i)), Sense::click());
            let selected = self.page == *target;
            let color = if selected { PRIMARY } else { MUTED };
            if resp.hovered() && !selected {
                p.rect_filled(cell.shrink(4.0), 12, HOVER);
            }
            let icon_rect = Rect::from_center_size(
                Pos2::new(cell.center().x, cell.top() + 21.0),
                egui::vec2(24.0, 24.0),
            );
            draw_nav_icon(&p, icon_rect, *icon, color, selected);
            p.text(
                Pos2::new(cell.center().x, cell.top() + 44.0),
                Align2::CENTER_CENTER,
                *label,
                FontId::proportional(11.0),
                color,
            );
            if resp.clicked() && self.page != *target {
                self.enter_page(*target);
            }
        }
    }

    fn draw_device_list(&mut self, ui: &mut Ui, _ctx: &Context) {
        if self.devices.is_empty() {
            ui.add_space(90.0);
            let (rect, _) =
                ui.allocate_exact_size(egui::vec2(ui.available_width(), 200.0), Sense::hover());
            let p = ui.painter_at(rect);
            let center = Pos2::new(rect.center().x, rect.top() + 62.0);
            p.circle_filled(center, 48.0, PRIMARY_SOFT);
            let icon_rect = Rect::from_center_size(center, egui::vec2(42.0, 42.0));
            draw_router_glyph(&p, icon_rect, PRIMARY, 3.0);
            p.text(
                Pos2::new(rect.center().x, rect.top() + 134.0),
                Align2::CENTER_CENTER,
                "No devices yet",
                FontId::proportional(17.0),
                TEXT,
            );
            p.text(
                Pos2::new(rect.center().x, rect.top() + 160.0),
                Align2::CENTER_CENTER,
                "Tap + to add your OpenWrt router",
                FontId::proportional(13.0),
                MUTED,
            );
            return;
        }

        ui.label(
            RichText::new(format!(
                "{} saved device{}",
                self.devices.len(),
                if self.devices.len() == 1 { "" } else { "s" }
            ))
            .size(12.0)
            .color(MUTED),
        );
        ui.add_space(2.0);

        let mut clicked_card: Option<String> = None;
        let mut clicked_more: Option<String> = None;
        let loading_id = self.loading_login.clone();

        for dev in &self.devices {
            let id = dev.id.clone();
            let is_loading = loading_id.as_deref() == Some(id.as_str());
            let dev_clone = dev.clone();
            let mut more_rect: Option<Rect> = None;
            let inner = card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (badge_rect, _) =
                        ui.allocate_exact_size(egui::vec2(46.0, 46.0), Sense::hover());
                    draw_router_badge(ui.painter_at(badge_rect), badge_rect);
                    ui.add_space(2.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 3.0;
                        ui.label(
                            RichText::new(&dev_clone.name)
                                .size(16.0)
                                .strong()
                                .color(TEXT),
                        );
                        let host = display_host(&dev_clone);
                        let port = if dev_clone.port.trim().is_empty() {
                            "80"
                        } else {
                            dev_clone.port.as_str()
                        };
                        ui.label(
                            RichText::new(format!("{host}:{port}")).size(13.0).color(MUTED),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let more = ui.add(
                            egui::Button::new(RichText::new("...").size(17.0).color(MUTED))
                                .frame(false)
                                .min_size(egui::vec2(34.0, 36.0)),
                        );
                        more_rect = Some(more.rect);
                        if more.clicked() {
                            clicked_more = Some(id.clone());
                        }
                        if is_loading {
                            ui.add(egui::Spinner::new().size(16.0).color(PRIMARY));
                        } else if dev_clone.online {
                            ui.label(
                                RichText::new("Online")
                                    .size(11.0)
                                    .strong()
                                    .color(GREEN),
                            );
                        }
                    });
                });
            });
            let resp = ui.interact(
                inner.response.rect,
                ui.id().with(("devcard", id.as_str())),
                Sense::click(),
            );
            if resp.hovered() && !is_loading {
                ui.painter().rect_stroke(
                    inner.response.rect,
                    14,
                    Stroke::new(1.0, Color32::from_rgb(0xBF, 0xDB, 0xFE)),
                    StrokeKind::Inside,
                );
            }
            if resp.clicked() && !is_loading {
                let pointer = ui.ctx().input(|i| i.pointer.interact_pos());
                let on_more = match (more_rect, pointer) {
                    (Some(r), Some(pos)) => r.expand(6.0).contains(pos),
                    _ => false,
                };
                if on_more {
                    clicked_more = Some(id.clone());
                } else if clicked_more.as_deref() != Some(id.as_str()) {
                    clicked_card = Some(id.clone());
                }
            }
            ui.add_space(2.0);
        }

        if let Some(id) = clicked_more {
            self.modal = Modal::DeviceMenu { device_id: id };
        } else if let Some(id) = clicked_card {
            self.connect_device(&id, _ctx);
        }
    }

    fn draw_home(&mut self, ui: &mut Ui, _ctx: &Context) {
        let data = self.home.clone();
        let error = self.home_error.clone();

        if let Some(h) = data {
            self.draw_home_content(ui, &h);
            if let Some(err) = error {
                ui.add_space(6.0);
                ui.label(
                    RichText::new(format!("Refresh failed: {err}"))
                        .size(11.0)
                        .color(RED),
                );
            }
            return;
        }
        if let Some(err) = error {
            let mut retry = false;
            card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.vertical_centered(|ui| {
                    ui.add_space(4.0);
                    ui.label(RichText::new("Unable to load data").size(16.0).strong());
                    ui.add_space(4.0);
                    ui.label(RichText::new(err).size(13.0).color(MUTED));
                    ui.add_space(10.0);
                    retry = primary_button(ui, "Retry").clicked();
                });
            });
            if retry {
                self.home_error = None;
                self.home_loaded = false;
                self.home_loading = false;
                self.home_last_fetch = OpApp::old_time_public();
                _ctx.request_repaint();
            }
            return;
        }
        self.loading_card(ui, "Loading device information...");
    }

    fn draw_home_content(&mut self, ui: &mut Ui, h: &HomeData) {
        ui.spacing_mut().item_spacing.y = 10.0;
        let model = if h.model.is_empty() {
            self.current
                .as_ref()
                .map(|d| d.name.clone())
                .unwrap_or_else(|| "OpenWrt".to_string())
        } else {
            h.model.clone()
        };

        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (badge, _) = ui.allocate_exact_size(egui::vec2(48.0, 48.0), Sense::hover());
                draw_router_badge(ui.painter_at(badge), badge);
                ui.add_space(2.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(RichText::new(model).size(18.0).strong().color(TEXT));
                    ui.label(
                        RichText::new(format!(
                            "{}  |  {}",
                            if h.hostname.is_empty() { "--" } else { h.hostname.as_str() },
                            if h.architecture.is_empty() { "OpenWrt" } else { h.architecture.as_str() }
                        ))
                        .size(12.0)
                        .color(MUTED),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    chip(ui, "Online", GREEN_SOFT, GREEN);
                });
            });
            ui.add_space(10.0);
            divider(ui);
            ui.add_space(6.0);
            kv_row(ui, "Firmware", &h.version);
            kv_row(ui, "Kernel", &h.kernel);
            kv_row(ui, "Architecture", &h.architecture);
            kv_row(ui, "Target", &h.target);
            kv_row(ui, "Uptime", &h.uptime);
        });

        // Traffic
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("Traffic Statistics").size(15.0).strong().color(TEXT));
            ui.add_space(8.0);
            let rx_now = h.bw_rx.last().copied().unwrap_or(0.0);
            let tx_now = h.bw_tx.last().copied().unwrap_or(0.0);
            let metric_gap = 10.0;
            let metric_w = (ui.available_width() - metric_gap) / 2.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = metric_gap;
                traffic_metric(ui, metric_w, true, "Download", &api::fmt_rate(rx_now), BLUE_CHART);
                traffic_metric(ui, metric_w, false, "Upload", &api::fmt_rate(tx_now), TEAL_CHART);
            });
            ui.add_space(8.0);
            if h.bw_rx.len() >= 2 {
                let series = [(&h.bw_rx[..], BLUE_CHART), (&h.bw_tx[..], TEAL_CHART)];
                draw_chart(ui, 96.0, &series, api::fmt_rate as fn(f64) -> String);
                ui.add_space(2.0);
                chart_legend(
                    ui,
                    &[("Download", BLUE_CHART), ("Upload", TEAL_CHART)],
                );
            } else {
                small_empty(ui, "Collecting bandwidth data...", 80.0);
            }
        });

        // System status
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("System Status").size(15.0).strong().color(TEXT));
            ui.add_space(10.0);
            let gap = 8.0;
            let tile_w = (ui.available_width() - gap) / 2.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                stat_tile(
                    ui,
                    tile_w,
                    "CPU Usage",
                    &h.cpu_usage,
                    &format!("Load {}", h.cpu_load),
                    PRIMARY,
                );
                stat_tile(
                    ui,
                    tile_w,
                    "Memory",
                    &h.memory_usage,
                    &h.memory_detail,
                    GREEN,
                );
            });
            ui.add_space(gap);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                stat_tile(
                    ui,
                    tile_w,
                    "Temperature",
                    if h.temperature.is_empty() { "--" } else { &h.temperature },
                    "CPU sensor",
                    ORANGE,
                );
                stat_tile(
                    ui,
                    tile_w,
                    "Connections",
                    &h.connections,
                    &h.connections_detail,
                    INDIGO_CHART,
                );
            });
            ui.add_space(10.0);
            divider(ui);
            ui.add_space(6.0);
            let disk_label = format!(
                "{} / {} ({:.0}%)",
                h.disk_used, h.disk_total, h.disk_percent
            );
            kv_row(ui, "Disk", &disk_label);
            progress_bar(ui, ((h.disk_percent / 100.0).clamp(0.0, 1.0)) as f32, PRIMARY);
            ui.add_space(2.0);
            kv_row(
                ui,
                "Online users",
                if h.online_users.is_empty() { "--" } else { &h.online_users },
            );
        });

        // Network addresses
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("Network").size(15.0).strong().color(TEXT));
            ui.add_space(8.0);
            kv_row(
                ui,
                "WAN IP",
                if h.wan_ip.is_empty() { "--" } else { &h.wan_ip },
            );
            kv_row(
                ui,
                "LAN IP",
                if h.lan_ip.is_empty() { "--" } else { &h.lan_ip },
            );
            kv_row(
                ui,
                "Gateway",
                if h.gateway.is_empty() { "--" } else { &h.gateway },
            );
            kv_row(ui, "DNS", if h.dns.is_empty() { "--" } else { &h.dns });
        });

        // Ports
        if !h.ports.is_empty() {
            let mut port_clicked: Option<PortInfo> = None;
            card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("Network Ports").size(15.0).strong().color(TEXT));
                ui.add_space(4.0);
                for (i, port) in h.ports.iter().enumerate() {
                    let (rect, resp) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 48.0),
                        Sense::click(),
                    );
                    let p = ui.painter_at(rect);
                    if resp.hovered() {
                        p.rect_filled(rect, 8, SOFT_BG);
                    }
                    let link_up = port.carrier && port.up;
                    let dot = if link_up { GREEN } else { MUTED };
                    p.circle_filled(Pos2::new(rect.left() + 10.0, rect.center().y), 4.0, dot);
                    let label = if port.label.is_empty() {
                        port.name.clone()
                    } else {
                        port.label.clone()
                    };
                    p.text(
                        Pos2::new(rect.left() + 24.0, rect.center().y),
                        Align2::LEFT_CENTER,
                        label,
                        FontId::proportional(14.0),
                        TEXT,
                    );
                    let role = port.role.to_uppercase();
                    if !role.is_empty() {
                        p.text(
                            Pos2::new(rect.left() + 82.0, rect.center().y),
                            Align2::LEFT_CENTER,
                            role,
                            FontId::proportional(11.0),
                            MUTED,
                        );
                    }
                    let right_text = if link_up && port.speed > 0.0 {
                        format!("{:.0} Mbps", port.speed)
                    } else if link_up {
                        "Connected".to_string()
                    } else {
                        "Link down".to_string()
                    };
                    p.text(
                        Pos2::new(rect.right() - 6.0, rect.center().y),
                        Align2::RIGHT_CENTER,
                        right_text,
                        FontId::proportional(12.0),
                        if link_up { GREEN } else { MUTED },
                    );
                    if i + 1 < h.ports.len() {
                        p.line_segment(
                            [
                                Pos2::new(rect.left() + 8.0, rect.bottom()),
                                Pos2::new(rect.right(), rect.bottom()),
                            ],
                            Stroke::new(1.0, BORDER),
                        );
                    }
                    if resp.clicked() {
                        port_clicked = Some(port.clone());
                    }
                }
            });
            if let Some(port) = port_clicked {
                self.modal = Modal::PortDetail(Box::new(port));
            }
        }
    }

    fn draw_statistics(&mut self, ui: &mut Ui, _ctx: &Context) {
        let devices = self.stat_devices.clone();
        let selected = self.stat_selected.clone();
        let bw = self.stat_bw_points.clone();
        let load = self.stat_load_points.clone();
        let tab = self.stat_tab;
        let error = self.stat_error.clone();
        let loaded = self.stat_loaded;

        ui.spacing_mut().item_spacing.y = 10.0;
        ui.label(
            RichText::new("Select Interface")
                .size(13.0)
                .strong()
                .color(TEXT),
        );
        if devices.is_empty() {
            card_tight().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.add(egui::Spinner::new().size(16.0).color(PRIMARY));
                    ui.label(RichText::new("Loading interfaces...").size(13.0).color(MUTED));
                });
            });
        } else {
            ScrollArea::horizontal()
                .id_salt("stat_devices_scroll")
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        for dev in &devices {
                            let is_sel = selected.as_deref() == Some(dev.name.as_str());
                            let btn = egui::Button::new(
                                RichText::new(&dev.name)
                                    .size(13.0)
                                    .color(if is_sel { PRIMARY } else { MUTED }),
                            )
                            .fill(if is_sel { PRIMARY_SOFT } else { WHITE })
                            .stroke(Stroke::new(
                                1.0,
                                if is_sel { PRIMARY } else { BORDER },
                            ))
                            .corner_radius(16);
                            if ui.add(btn).clicked() && !is_sel {
                                self.stat_selected = Some(dev.name.clone());
                                self.stat_bw_points.clear();
                                self.stat_load_points.clear();
                                self.stat_refresh_now = true;
                                self.stat_loaded = false;
                                self.stat_last_fetch = OpApp::old_time_public();
                                if !self.stat_loading {
                                    self.request_statistics(_ctx);
                                }
                            }
                        }
                    });
                });
        }

        ui.add_space(2.0);
        let tabs = ["Bandwidth", "System Load"];
        if let Some(idx) = draw_tabs(ui, &tabs, tab) {
            self.stat_tab = idx;
        }

        if let Some(err) = error {
            card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(format!("Data error: {err}")).size(13.0).color(RED));
            });
        }

        if tab == 0 {
            let iface = selected.unwrap_or_else(|| "br-lan".to_string());
            card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("{iface} Bandwidth"))
                            .size(15.0)
                            .strong()
                            .color(TEXT),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if !bw.is_empty() {
                            ui.label(
                                RichText::new(format!("{} pts", bw.len()))
                                    .size(11.0)
                                    .color(MUTED),
                            );
                        }
                    });
                });
                ui.add_space(10.0);
                let last = bw.last().copied().unwrap_or([0.0, 0.0]);
                let avg_rx = if bw.is_empty() {
                    0.0
                } else {
                    bw.iter().map(|p| p[0]).sum::<f64>() / bw.len() as f64
                };
                let avg_tx = if bw.is_empty() {
                    0.0
                } else {
                    bw.iter().map(|p| p[1]).sum::<f64>() / bw.len() as f64
                };
                let peak_rx = bw.iter().map(|p| p[0]).fold(0.0_f64, f64::max);
                let peak_tx = bw.iter().map(|p| p[1]).fold(0.0_f64, f64::max);

                let metric_gap = 10.0;
                let metric_w = (ui.available_width() - metric_gap) / 2.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = metric_gap;
                    traffic_metric(ui, metric_w, true, "Download", &api::fmt_rate(last[0]), BLUE_CHART);
                    traffic_metric(ui, metric_w, false, "Upload", &api::fmt_rate(last[1]), TEAL_CHART);
                });
                ui.add_space(8.0);
                if bw.len() >= 2 {
                    let rx: Vec<f64> = bw.iter().map(|p| p[0]).collect();
                    let tx: Vec<f64> = bw.iter().map(|p| p[1]).collect();
                    let series = [(&rx[..], BLUE_CHART), (&tx[..], TEAL_CHART)];
                    draw_chart(ui, 180.0, &series, api::fmt_rate as fn(f64) -> String);
                    ui.add_space(4.0);
                    chart_legend(ui, &[("Inbound", BLUE_CHART), ("Outbound", TEAL_CHART)]);
                } else if loaded {
                    small_empty(ui, "Collecting bandwidth data...", 150.0);
                } else {
                    small_empty(ui, "Loading bandwidth data...", 150.0);
                }
                ui.add_space(8.0);
                divider(ui);
                ui.add_space(6.0);
                kv_row(
                    ui,
                    "Average",
                    &format!(
                        "Down {}  /  Up {}",
                        api::fmt_rate(avg_rx),
                        api::fmt_rate(avg_tx)
                    ),
                );
                kv_row(
                    ui,
                    "Peak",
                    &format!(
                        "Down {}  /  Up {}",
                        api::fmt_rate(peak_rx),
                        api::fmt_rate(peak_tx)
                    ),
                );
            });
        } else {
            card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("System Load").size(15.0).strong().color(TEXT));
                ui.label(
                    RichText::new("Average system load (1 / 5 / 15 min)")
                        .size(12.0)
                        .color(MUTED),
                );
                ui.add_space(10.0);
                let last = load.last().copied().unwrap_or([0.0, 0.0, 0.0]);
                let gap = 8.0;
                let w = (ui.available_width() - gap * 2.0) / 3.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    load_metric(ui, w, "1 min", last[0], INDIGO_CHART);
                    load_metric(ui, w, "5 min", last[1], BLUE_CHART);
                    load_metric(ui, w, "15 min", last[2], TEAL_CHART);
                });
                ui.add_space(10.0);
                if load.len() >= 2 {
                    let l1: Vec<f64> = load.iter().map(|p| p[0]).collect();
                    let l5: Vec<f64> = load.iter().map(|p| p[1]).collect();
                    let l15: Vec<f64> = load.iter().map(|p| p[2]).collect();
                    let series = [
                        (&l1[..], INDIGO_CHART),
                        (&l5[..], BLUE_CHART),
                        (&l15[..], TEAL_CHART),
                    ];
                    draw_chart(ui, 180.0, &series, fmt_load_value as fn(f64) -> String);
                    ui.add_space(4.0);
                    chart_legend(
                        ui,
                        &[
                            ("1 min", INDIGO_CHART),
                            ("5 min", BLUE_CHART),
                            ("15 min", TEAL_CHART),
                        ],
                    );
                } else {
                    small_empty(ui, "Loading load data...", 150.0);
                }
                let avg = |idx: usize| -> f64 {
                    if load.is_empty() {
                        0.0
                    } else {
                        load.iter().map(|p| p[idx]).sum::<f64>() / load.len() as f64
                    }
                };
                let peak = |idx: usize| -> f64 {
                    load.iter().map(|p| p[idx]).fold(0.0_f64, f64::max)
                };
                ui.add_space(8.0);
                divider(ui);
                ui.add_space(6.0);
                kv_row(
                    ui,
                    "Average",
                    &format!(
                        "{:.2} / {:.2} / {:.2}",
                        avg(0),
                        avg(1),
                        avg(2)
                    ),
                );
                kv_row(
                    ui,
                    "Peak",
                    &format!(
                        "{:.2} / {:.2} / {:.2}",
                        peak(0),
                        peak(1),
                        peak(2)
                    ),
                );
            });
        }
    }

    fn draw_clients(&mut self, ui: &mut Ui, ctx: &Context) {
        let support = self
            .current
            .as_ref()
            .and_then(|d| d.support_parental_control)
            .unwrap_or(false)
            || self.clients.support_parental;
        let data = self.clients.clone();
        let tab = self.client_tab;
        let tabs: Vec<&str> = if support {
            vec!["User List", "Wireless Clients"]
        } else {
            vec!["Wireless Clients", "DHCPv4", "DHCPv6"]
        };
        let tab = tab.min(tabs.len().saturating_sub(1));

        ui.spacing_mut().item_spacing.y = 10.0;
        if let Some(idx) = draw_tabs(ui, &tabs, tab) {
            self.client_tab = idx;
        }

        if !self.clients_loaded && !self.clients_loading {
            self.request_clients(ctx);
        }
        if !self.clients_loaded {
            self.loading_card(ui, "Loading clients...");
            return;
        }

        if support {
            if tab == 0 {
                if data.users.is_empty() {
                    empty_state(ui, "No users", "Parental control has no managed users.");
                } else {
                    let count = data.users.len();
                    ui.label(
                        RichText::new(format!("{count} managed user{}", if count == 1 { "" } else { "s" }))
                            .size(12.0)
                            .color(MUTED),
                    );
                    for user in &data.users {
                        let clicked = draw_user_card(ui, user);
                        if clicked {
                            self.modal = Modal::UserDetail(Box::new(user.clone()));
                        }
                    }
                }
            } else {
                if data.wireless.is_empty() {
                    empty_state(ui, "No wireless clients", "No devices are associated with Wi-Fi.");
                } else {
                    for c in &data.wireless {
                        draw_wireless_card(ui, c);
                    }
                }
            }
        } else {
            match tab {
                0 => {
                    if data.wireless.is_empty() {
                        empty_state(ui, "No wireless clients", "No devices are associated with Wi-Fi.");
                    } else {
                        for c in &data.wireless {
                            draw_wireless_card(ui, c);
                        }
                    }
                }
                1 => lease_list(ui, &data.dhcp4, "No DHCPv4 leases", "No IPv4 DHCP allocations."),
                _ => lease_list(ui, &data.dhcp6, "No DHCPv6 leases", "No IPv6 DHCP allocations."),
            }
        }
    }

    fn draw_network(&mut self, ui: &mut Ui, ctx: &Context) {
        let data = self.network.clone();
        let tab = self.network_tab;
        let loaded = self.network_loaded;
        let error = self.network_error.clone();
        ui.spacing_mut().item_spacing.y = 10.0;
        let tabs = ["Interfaces", "Devices", "Wireless"];
        if let Some(idx) = draw_tabs(ui, &tabs, tab) {
            self.network_tab = idx;
        }
        if !loaded {
            if let Some(err) = error {
                let mut retry = false;
                card().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new("Unable to load network").size(15.0).strong());
                        ui.add_space(4.0);
                        ui.label(RichText::new(err).size(13.0).color(MUTED));
                        ui.add_space(8.0);
                        retry = primary_button(ui, "Retry").clicked();
                    });
                });
                if retry {
                    self.network_error = None;
                    self.network_loaded = false;
                    self.network_loading = false;
                    self.network_last_fetch = OpApp::old_time_public();
                    ctx.request_repaint();
                }
            } else {
                self.loading_card(ui, "Loading network data...");
            }
            return;
        }

        match tab {
            0 => {
                if data.interfaces.is_empty() {
                    empty_state(ui, "No interfaces", "No network interfaces were found.");
                }
                for iface in &data.interfaces {
                    card().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(iface.name.to_uppercase())
                                    .size(16.0)
                                    .strong()
                                    .color(TEXT),
                            );
                            if !iface.proto.is_empty() {
                                chip(ui, &iface.proto, PRIMARY_SOFT, PRIMARY);
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if iface.up {
                                    chip(ui, "Up", GREEN_SOFT, GREEN);
                                } else {
                                    chip(ui, "Down", RED_SOFT, RED);
                                }
                            });
                        });
                        ui.add_space(8.0);
                        kv_row(ui, "Device", if iface.l3_device.is_empty() { "--" } else { &iface.l3_device });
                        kv_row(ui, "IPv4", if iface.ipv4.is_empty() { "--" } else { &iface.ipv4 });
                        if iface.ipv6.is_empty() {
                            kv_row(ui, "IPv6", "--");
                        } else {
                            for a in &iface.ipv6 {
                                kv_row(ui, "IPv6", a);
                            }
                        }
                        for a in &iface.ipv6_pd {
                            kv_row(ui, "IPv6-PD", a);
                        }
                        for a in &iface.ipv6_pd_assign {
                            kv_row(ui, "IPv6 assign", a);
                        }
                        kv_row(ui, "Gateway", if iface.gateway.is_empty() { "--" } else { &iface.gateway });
                        let dns = if iface.dns.is_empty() {
                            "--".to_string()
                        } else {
                            iface.dns.join(", ")
                        };
                        kv_row(ui, "DNS", &dns);
                        kv_row(ui, "MAC", if iface.mac.is_empty() { "--" } else { &iface.mac });
                        kv_row(
                            ui,
                            "Traffic",
                            &format!(
                                "RX {}  /  TX {}",
                                api::fmt_bytes(iface.rx_bytes),
                                api::fmt_bytes(iface.tx_bytes)
                            ),
                        );
                        kv_row(ui, "Uptime", &api::fmt_uptime(iface.uptime));
                    });
                }
            }
            1 => {
                if data.devices.is_empty() {
                    empty_state(ui, "No devices", "No network devices were found.");
                }
                for dev in &data.devices {
                    card_tight().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&dev.name).size(15.0).strong().color(TEXT));
                            if !dev.devtype.is_empty() {
                                chip(ui, &dev.devtype, SOFT_BG, MUTED);
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if dev.carrier {
                                    chip(ui, "Carrier", GREEN_SOFT, GREEN);
                                } else {
                                    chip(ui, "No carrier", SOFT_BG, MUTED);
                                }
                            });
                        });
                        ui.add_space(8.0);
                        kv_row(ui, "MAC", if dev.mac.is_empty() { "--" } else { &dev.mac });
                        kv_row(
                            ui,
                            "Status",
                            if dev.up { "Up" } else { "Down" },
                        );
                        let speed = if dev.speed > 0.0 {
                            format!("{:.0} Mbps", dev.speed)
                        } else {
                            "--".to_string()
                        };
                        kv_row(ui, "Speed", &speed);
                        kv_row(ui, "MTU", &format!("{:.0}", dev.mtu));
                        kv_row(
                            ui,
                            "Traffic",
                            &format!(
                                "RX {}  /  TX {}",
                                api::fmt_bytes(dev.rx_bytes),
                                api::fmt_bytes(dev.tx_bytes)
                            ),
                        );
                        kv_row(
                            ui,
                            "Packets",
                            &format!(
                                "RX {:.0}  /  TX {:.0}",
                                dev.rx_packets, dev.tx_packets
                            ),
                        );
                    });
                }
            }
            _ => {
                if data.radios.is_empty() {
                    empty_state(ui, "No wireless radios", "No Wi-Fi hardware was detected.");
                }
                for radio in &data.radios {
                    card().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&radio.name).size(15.0).strong().color(TEXT));
                            if !radio.band.is_empty() {
                                chip(ui, &radio.band, PRIMARY_SOFT, PRIMARY);
                            }
                            if !radio.channel.is_empty() {
                                chip(ui, &format!("Ch {}", radio.channel), SOFT_BG, MUTED);
                            }
                        });
                        if !radio.chip.is_empty() {
                            ui.add_space(4.0);
                            ui.label(RichText::new(&radio.chip).size(11.0).color(MUTED));
                        }
                        if !radio.protocols.is_empty() {
                            ui.label(RichText::new(&radio.protocols).size(11.0).color(MUTED));
                        }
                        if radio.interfaces.is_empty() {
                            ui.add_space(6.0);
                            ui.label(RichText::new("No active SSIDs").size(12.0).color(MUTED));
                        }
                        for iface in &radio.interfaces {
                            ui.add_space(8.0);
                            soft_box().show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(if iface.ssid.is_empty() { "--" } else { &iface.ssid })
                                            .size(14.0)
                                            .strong()
                                            .color(TEXT),
                                    );
                                    if !iface.mode.is_empty() {
                                        chip(ui, &iface.mode, WHITE, MUTED);
                                    }
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if !iface.signal.is_empty() {
                                            ui.label(
                                                RichText::new(iface.signal.clone())
                                                    .size(11.0)
                                                    .color(GREEN),
                                            );
                                        }
                                    });
                                });
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new(format!(
                                        "{}  |  {}{}",
                                        if iface.ifname.is_empty() { "--" } else { &iface.ifname },
                                        if iface.encryption.is_empty() { "open" } else { &iface.encryption },
                                        if iface.bitrate.is_empty() {
                                            String::new()
                                        } else {
                                            format!("  |  {}", iface.bitrate)
                                        }
                                    ))
                                    .size(11.0)
                                    .color(MUTED),
                                );
                                if !iface.bssid.is_empty() {
                                    ui.label(
                                        RichText::new(format!("BSSID {}", iface.bssid))
                                            .size(10.0)
                                            .color(MUTED),
                                    );
                                }
                            });
                        }
                    });
                }
            }
        }
    }

    fn draw_apps(&mut self, ui: &mut Ui, _ctx: &Context) {
        let has_parental = self
            .current
            .as_ref()
            .and_then(|d| d.support_parental_control)
            .unwrap_or(false);
        let mut action: Option<AppAction> = None;
        let apps: [(&str, AppIcon, AppAction); 6] = [
            ("Parental Control", AppIcon::Shield, AppAction::Parental),
            ("Routing Table", AppIcon::Route, AppAction::Routes),
            ("Processes", AppIcon::Process, AppAction::Processes),
            ("Startup Items", AppIcon::Startup, AppAction::Startup),
            ("Reboot", AppIcon::Reboot, AppAction::Reboot),
            ("Factory Reset", AppIcon::Reset, AppAction::FactoryReset),
        ];

        ui.spacing_mut().item_spacing.y = 12.0;
        let gap = 10.0;
        let cell_w = ((ui.available_width() - gap * 2.0) / 3.0).max(60.0);
        let cell_h = 108.0;
        for row in apps.chunks(3) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (label, icon, act) in row {
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(cell_w, cell_h), Sense::hover());
                    let resp = ui.interact(
                        rect,
                        ui.id().with(("app_tile", *label)),
                        Sense::click(),
                    );
                    let p = ui.painter_at(rect);
                    let fill = if resp.hovered() { HOVER } else { WHITE };
                    let border = if resp.hovered() {
                        Color32::from_rgb(0xBF, 0xDB, 0xFE)
                    } else {
                        BORDER
                    };
                    p.rect(
                        rect,
                        14,
                        fill,
                        Stroke::new(1.0, border),
                        StrokeKind::Inside,
                    );
                    let icon_rect = Rect::from_center_size(
                        Pos2::new(rect.center().x, rect.top() + 42.0),
                        egui::vec2(46.0, 46.0),
                    );
                    let icon_fill = match act {
                        AppAction::FactoryReset => RED,
                        AppAction::Reboot => ORANGE,
                        AppAction::Parental if !has_parental => Color32::from_rgb(0x94, 0xA3, 0xB8),
                        _ => PRIMARY,
                    };
                    p.rect_filled(icon_rect, 13, icon_fill);
                    draw_app_icon(&p, icon_rect.shrink(10.0), *icon, WHITE);
                    p.text(
                        Pos2::new(rect.center().x, rect.bottom() - 20.0),
                        Align2::CENTER_CENTER,
                        *label,
                        FontId::proportional(12.5),
                        TEXT,
                    );
                    if resp.clicked() {
                        action = Some(*act);
                    }
                }
            });
        }

        if let Some(act) = action {
            match act {
                AppAction::Parental => {
                    if !has_parental {
                        self.modal = Modal::Message {
                            title: "Parental Control".to_string(),
                            lines: vec![
                                "Parental control plugin is not installed on this router."
                                    .to_string(),
                                "Install appfilter / OAF to manage users and time limits."
                                    .to_string(),
                            ],
                        };
                    } else {
                        let version = if self.clients.oaf_version.is_empty() {
                            "--".to_string()
                        } else {
                            self.clients.oaf_version.clone()
                        };
                        let users = self.clients.users.len();
                        self.modal = Modal::Message {
                            title: "Parental Control".to_string(),
                            lines: vec![
                                format!("Plugin version: {version}"),
                                format!("Managed users: {users}"),
                                "Open Clients > User List to view managed users and their activity."
                                    .to_string(),
                            ],
                        };
                    }
                }
                AppAction::Routes => self.enter_page(Page::Routes),
                AppAction::Processes => self.enter_page(Page::Processes),
                AppAction::Startup => self.enter_page(Page::Startup),
                AppAction::Reboot => self.modal = Modal::RebootConfirm,
                AppAction::FactoryReset => self.modal = Modal::ResetConfirm,
            }
        }
    }

    fn draw_processes(&mut self, ui: &mut Ui, _ctx: &Context) {
        let list = self.proc_list.clone();
        let error = self.proc_error.clone();
        if let Some(err) = error {
            self.sub_error_card(ui, "Unable to load processes", &err, _ctx);
            return;
        }
        if list.is_empty() {
            if self.proc_loading || !self.sub_loaded {
                self.loading_card(ui, "Loading processes...");
            } else {
                empty_state(ui, "No processes", "No processes were returned by the router.");
            }
            return;
        }
        card_tight().show(ui, |ui| {
            ui.set_width(ui.available_width());
            for (i, (pid, user, command)) in list.iter().enumerate() {
                if i > 0 {
                    divider(ui);
                }
                ui.horizontal(|ui| {
                    let badge = Frame::new()
                        .fill(PRIMARY_SOFT)
                        .corner_radius(6)
                        .inner_margin(Margin {
                            left: 6,
                            right: 6,
                            top: 2,
                            bottom: 2,
                        })
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(format!("#{pid}"))
                                    .size(11.0)
                                    .monospace()
                                    .color(PRIMARY),
                            );
                        });
                    let _ = badge;
                    ui.label(RichText::new(user).size(11.0).color(MUTED));
                });
                ui.add(
                    Label::new(RichText::new(command).size(12.0).monospace().color(TEXT)).wrap(),
                );
                ui.add_space(4.0);
            }
        });
    }

    fn draw_startup(&mut self, ui: &mut Ui, _ctx: &Context) {
        let list = self.startup_list.clone();
        let error = self.startup_error.clone();
        if let Some(err) = error {
            self.sub_error_card(ui, "Unable to load startup items", &err, _ctx);
            return;
        }
        if list.is_empty() {
            if self.startup_loading || !self.sub_loaded {
                self.loading_card(ui, "Loading startup items...");
            } else {
                empty_state(ui, "No startup items", "No init services were returned.");
            }
            return;
        }
        card_tight().show(ui, |ui| {
            ui.set_width(ui.available_width());
            for (i, (name, enabled, state)) in list.iter().enumerate() {
                if i > 0 {
                    divider(ui);
                }
                ui.horizontal(|ui| {
                    ui.label(RichText::new(name).size(14.0).strong().color(TEXT));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if *enabled {
                            chip(ui, "Enabled", GREEN_SOFT, GREEN);
                        } else {
                            chip(ui, "Disabled", SOFT_BG, MUTED);
                        }
                        if state == "running" {
                            chip(ui, "Running", PRIMARY_SOFT, PRIMARY);
                        } else {
                            chip(ui, "Stopped", SOFT_BG, MUTED);
                        }
                    });
                });
                ui.add_space(4.0);
            }
        });
    }

    fn draw_routes(&mut self, ui: &mut Ui, _ctx: &Context) {
        let text = self.routes_text.clone();
        let error = self.routes_error.clone();
        if let Some(err) = error {
            self.sub_error_card(ui, "Unable to load routing table", &err, _ctx);
            return;
        }
        if text.trim().is_empty() {
            if self.routes_loading || !self.sub_loaded {
                self.loading_card(ui, "Loading routing table...");
            } else {
                empty_state(ui, "No routes", "The routing table is empty.");
            }
            return;
        }
        card_tight().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(Label::new(RichText::new(&text).size(11.0).monospace().color(TEXT)).wrap());
        });
    }

    fn loading_card(&self, ui: &mut Ui, text: &str) {
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.add_space(4.0);
                ui.add(egui::Spinner::new().size(20.0).color(PRIMARY));
                ui.add_space(4.0);
                ui.label(RichText::new(text).size(13.0).color(MUTED));
            });
        });
    }

    fn sub_error_card(&mut self, ui: &mut Ui, title: &str, err: &str, ctx: &Context) {
        let mut retry = false;
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical_centered(|ui| {
                ui.add_space(4.0);
                ui.label(RichText::new(title).size(15.0).strong());
                ui.add_space(4.0);
                ui.label(RichText::new(err).size(13.0).color(MUTED));
                ui.add_space(8.0);
                retry = primary_button(ui, "Retry").clicked();
            });
        });
        if retry {
            self.sub_loaded = false;
            self.proc_loading = false;
            self.startup_loading = false;
            self.routes_loading = false;
            self.proc_error = None;
            self.startup_error = None;
            self.routes_error = None;
            ctx.request_repaint();
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AppAction {
    Parental,
    Routes,
    Processes,
    Startup,
    Reboot,
    FactoryReset,
}

impl OpApp {
    pub(crate) fn old_time_public() -> std::time::Instant {
        std::time::Instant::now() - Duration::from_secs(60)
    }
}

fn display_host(dev: &Device) -> String {
    let host = crate::store::normalize_host(&dev.ip);
    if host.is_empty() {
        "--".to_string()
    } else {
        host
    }
}

pub fn chip(ui: &mut Ui, text: &str, bg: Color32, fg: Color32) -> egui::Response {
    Frame::new()
        .fill(bg)
        .corner_radius(10)
        .inner_margin(Margin {
            left: 8,
            right: 8,
            top: 3,
            bottom: 3,
        })
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.0).strong().color(fg));
        })
        .response
}

pub fn divider(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter()
        .line_segment([rect.left_center(), rect.right_center()], Stroke::new(1.0, BORDER));
}

pub fn kv_row(ui: &mut Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(92.0, 19.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.label(RichText::new(label).size(12.0).color(MUTED));
            },
        );
        ui.add(
            Label::new(RichText::new(if value.trim().is_empty() { "--" } else { value }).size(13.0).color(TEXT))
                .wrap(),
        );
    });
}

pub fn primary_button(ui: &mut Ui, text: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(text).size(14.0).strong().color(WHITE))
            .fill(PRIMARY)
            .stroke(Stroke::NONE)
            .corner_radius(10)
            .min_size(egui::vec2(88.0, 38.0)),
    )
}

pub fn primary_button_wide(ui: &mut Ui, text: &str) -> egui::Response {
    let w = ui.available_width();
    ui.add(
        egui::Button::new(RichText::new(text).size(14.0).strong().color(WHITE))
            .fill(PRIMARY)
            .stroke(Stroke::NONE)
            .corner_radius(10)
            .min_size(egui::vec2(w, 42.0)),
    )
}

pub fn secondary_button(ui: &mut Ui, text: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(text).size(14.0).strong().color(TEXT))
            .fill(SOFT_BG)
            .stroke(Stroke::new(1.0, BORDER))
            .corner_radius(10)
            .min_size(egui::vec2(88.0, 38.0)),
    )
}

pub fn danger_button(ui: &mut Ui, text: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(text).size(14.0).strong().color(WHITE))
            .fill(RED)
            .stroke(Stroke::NONE)
            .corner_radius(10)
            .min_size(egui::vec2(88.0, 38.0)),
    )
}

fn traffic_metric(ui: &mut Ui, w: f32, down: bool, label: &str, value: &str, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 44.0), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 10, SOFT_BG);
    let icon_rect = Rect::from_center_size(
        Pos2::new(rect.left() + 20.0, rect.center().y),
        egui::vec2(18.0, 18.0),
    );
    draw_arrow_glyph(&p, icon_rect, down, color);
    p.text(
        Pos2::new(rect.left() + 38.0, rect.top() + 13.0),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(11.0),
        MUTED,
    );
    p.text(
        Pos2::new(rect.left() + 38.0, rect.top() + 30.0),
        Align2::LEFT_CENTER,
        value,
        FontId::new(14.0, FontFamily::Proportional),
        TEXT,
    );
}

fn load_metric(ui: &mut Ui, w: f32, label: &str, value: f64, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 68.0), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 10, SOFT_BG);
    p.text(
        Pos2::new(rect.center().x, rect.top() + 15.0),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(11.0),
        MUTED,
    );
    p.text(
        Pos2::new(rect.center().x, rect.top() + 39.0),
        Align2::CENTER_CENTER,
        format!("{value:.2}"),
        FontId::new(20.0, FontFamily::Proportional),
        color,
    );
    p.text(
        Pos2::new(rect.center().x, rect.top() + 56.0),
        Align2::CENTER_CENTER,
        "load",
        FontId::proportional(10.0),
        MUTED,
    );
}

fn stat_tile(ui: &mut Ui, w: f32, label: &str, value: &str, sub: &str, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 70.0), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 10, SOFT_BG);
    p.text(
        Pos2::new(rect.left() + 12.0, rect.top() + 13.0),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(11.0),
        MUTED,
    );
    p.text(
        Pos2::new(rect.left() + 12.0, rect.top() + 36.0),
        Align2::LEFT_CENTER,
        if value.is_empty() { "--" } else { value },
        FontId::new(18.0, FontFamily::Proportional),
        color,
    );
    let clip = p.with_clip_rect(rect.shrink(4.0));
    clip.text(
        Pos2::new(rect.left() + 12.0, rect.top() + 56.0),
        Align2::LEFT_CENTER,
        sub,
        FontId::proportional(10.0),
        MUTED,
    );
}

fn progress_bar(ui: &mut Ui, frac: f32, color: Color32) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 8.0), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 4, Color32::from_rgb(0xE8, 0xEB, 0xF0));
    let fill_w = (w * frac.clamp(0.0, 1.0)).max(0.0);
    if fill_w > 0.5 {
        let fill_rect = Rect::from_min_size(rect.min, egui::vec2(fill_w, rect.height()));
        p.rect_filled(fill_rect, 4, color);
    }
}

fn small_empty(ui: &mut Ui, text: &str, height: f32) {
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), height), Sense::hover());
    let p = ui.painter_at(rect);
    p.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        FontId::proportional(12.0),
        MUTED,
    );
}

fn empty_state(ui: &mut Ui, title: &str, sub: &str) {
    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.vertical_centered(|ui| {
            ui.add_space(10.0);
            ui.label(RichText::new(title).size(15.0).strong().color(TEXT));
            ui.add_space(4.0);
            ui.label(RichText::new(sub).size(12.0).color(MUTED));
            ui.add_space(10.0);
        });
    });
}

fn draw_tabs(ui: &mut Ui, tabs: &[&str], selected: usize) -> Option<usize> {
    let mut clicked = None;
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 46.0), Sense::hover());
    let p = ui.painter_at(rect);
    p.line_segment(
        [
            Pos2::new(rect.left(), rect.bottom() - 0.5),
            Pos2::new(rect.right(), rect.bottom() - 0.5),
        ],
        Stroke::new(1.0, BORDER),
    );
    let n = tabs.len().max(1) as f32;
    let cell_w = w / n;
    for (i, label) in tabs.iter().enumerate() {
        let cell = Rect::from_min_size(
            Pos2::new(rect.left() + i as f32 * cell_w, rect.top()),
            egui::vec2(cell_w, rect.height()),
        );
        let resp = ui.interact(cell, ui.id().with(("tab", label)), Sense::click());
        let is_sel = i == selected;
        p.text(
            Pos2::new(cell.center().x, cell.top() + 20.0),
            Align2::CENTER_CENTER,
            *label,
            FontId::proportional(if is_sel { 14.0 } else { 13.0 }),
            if is_sel { PRIMARY } else { MUTED },
        );
        if is_sel {
            p.rect_filled(
                Rect::from_center_size(
                    Pos2::new(cell.center().x, rect.bottom() - 2.0),
                    egui::vec2(cell_w * 0.55, 3.0),
                ),
                2,
                PRIMARY,
            );
        }
        if resp.clicked() && !is_sel {
            clicked = Some(i);
        }
    }
    clicked
}

fn chart_legend(ui: &mut Ui, items: &[(&str, Color32)]) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 14.0;
        for (label, color) in items {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 3.0), Sense::hover());
            ui.painter().rect_filled(rect, 2, *color);
            ui.label(RichText::new(*label).size(11.0).color(MUTED));
        }
    });
}

fn fmt_load_value(v: f64) -> String {
    format!("{v:.2}")
}

pub fn draw_chart(
    ui: &mut Ui,
    height: f32,
    series: &[(&[f64], Color32)],
    fmt_y: fn(f64) -> String,
) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, height), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 10, Color32::from_rgb(0xFB, 0xFC, 0xFE));

    let plot = Rect::from_min_max(
        Pos2::new(rect.left() + 50.0, rect.top() + 10.0),
        Pos2::new(rect.right() - 8.0, rect.bottom() - 16.0),
    );
    if plot.width() < 20.0 || plot.height() < 20.0 {
        return;
    }
    let mut max_val = 0.0_f64;
    for (values, _) in series {
        for v in values.iter() {
            if v.is_finite() && *v > max_val {
                max_val = *v;
            }
        }
    }
    let y_max = if max_val <= 0.0 {
        1.0
    } else {
        max_val * 1.15
    };

    for i in 0..=4 {
        let frac = i as f32 / 4.0;
        let y = plot.bottom() - frac * plot.height();
        p.line_segment(
            [Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)],
            Stroke::new(1.0, Color32::from_rgb(0xF0, 0xF2, 0xF5)),
        );
        let value = y_max * frac as f64;
        p.text(
            Pos2::new(plot.left() - 6.0, y),
            Align2::RIGHT_CENTER,
            fmt_y(value),
            FontId::proportional(9.0),
            MUTED,
        );
    }

    p.text(
        Pos2::new(plot.right(), rect.bottom() - 5.0),
        Align2::RIGHT_CENTER,
        "now",
        FontId::proportional(9.0),
        MUTED,
    );
    p.text(
        Pos2::new(plot.left(), rect.bottom() - 5.0),
        Align2::LEFT_CENTER,
        "-60s",
        FontId::proportional(9.0),
        MUTED,
    );

    for (values, color) in series {
        if values.len() < 2 {
            continue;
        }
        let n = values.len();
        let points: Vec<Pos2> = values
            .iter()
            .enumerate()
            .map(|(i, value)| {
                let x = plot.left() + (i as f32 / (n - 1) as f32) * plot.width();
                let frac = if y_max > 0.0 {
                    (*value / y_max).clamp(0.0, 1.0) as f32
                } else {
                    0.0
                };
                Pos2::new(x, plot.bottom() - frac * plot.height())
            })
            .collect();

        // Soft area fill under the line.
        let mut mesh = egui::Mesh::default();
        let top_color = Color32::from_rgba_unmultiplied(
            color.r(),
            color.g(),
            color.b(),
            46,
        );
        let bottom_color =
            Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 4);
        for (i, point) in points.iter().enumerate() {
            mesh.colored_vertex(*point, top_color);
            mesh.colored_vertex(Pos2::new(point.x, plot.bottom()), bottom_color);
            if i > 0 {
                let base = ((i - 1) * 2) as u32;
                mesh.add_triangle(base, base + 1, base + 2);
                mesh.add_triangle(base + 1, base + 2, base + 3);
            }
        }
        p.add(egui::Shape::mesh(mesh));
        p.line(points, Stroke::new(2.0, *color));
    }
}

fn draw_arrow_glyph(p: &egui::Painter, rect: Rect, down: bool, color: Color32) {
    let c = rect.center();
    let s = rect.width();
    let stroke = Stroke::new(2.0, color);
    if down {
        p.line_segment(
            [
                Pos2::new(c.x, c.y - s * 0.35),
                Pos2::new(c.x, c.y + s * 0.32),
            ],
            stroke,
        );
        p.line(
            vec![
                Pos2::new(c.x - s * 0.25, c.y + s * 0.08),
                Pos2::new(c.x, c.y + s * 0.34),
                Pos2::new(c.x + s * 0.25, c.y + s * 0.08),
            ],
            stroke,
        );
    } else {
        p.line_segment(
            [
                Pos2::new(c.x, c.y + s * 0.35),
                Pos2::new(c.x, c.y - s * 0.32),
            ],
            stroke,
        );
        p.line(
            vec![
                Pos2::new(c.x - s * 0.25, c.y - s * 0.08),
                Pos2::new(c.x, c.y - s * 0.34),
                Pos2::new(c.x + s * 0.25, c.y - s * 0.08),
            ],
            stroke,
        );
    }
}

fn arc_points(center: Pos2, radius: f32, start_deg: f32, end_deg: f32, n: usize) -> Vec<Pos2> {
    let mut out = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let deg = start_deg + (end_deg - start_deg) * t;
        let rad = deg.to_radians();
        out.push(Pos2::new(
            center.x + radius * rad.cos(),
            center.y + radius * rad.sin(),
        ));
    }
    out
}

fn draw_router_badge(p: egui::Painter, rect: Rect) {
    p.rect_filled(rect, 13, PRIMARY);
    draw_router_glyph(&p, rect.shrink(9.0), WHITE, 1.9);
}

fn draw_router_glyph(p: &egui::Painter, rect: Rect, color: Color32, width: f32) {
    let c = rect.center();
    let w = rect.width();
    let h = rect.height();
    let stroke = Stroke::new(width, color);
    // Antennas
    p.line_segment(
        [
            Pos2::new(c.x - w * 0.26, c.y - h * 0.18),
            Pos2::new(c.x - w * 0.32, c.y - h * 0.42),
        ],
        stroke,
    );
    p.line_segment(
        [
            Pos2::new(c.x + w * 0.26, c.y - h * 0.18),
            Pos2::new(c.x + w * 0.32, c.y - h * 0.42),
        ],
        stroke,
    );
    // Body
    let body = Rect::from_center_size(
        Pos2::new(c.x, c.y + h * 0.06),
        egui::vec2(w * 0.72, h * 0.38),
    );
    p.rect(
        body,
        3,
        Color32::TRANSPARENT,
        stroke,
        StrokeKind::Inside,
    );
    p.circle_filled(
        Pos2::new(body.left() + body.width() * 0.24, body.center().y),
        (width * 0.8).max(1.4),
        color,
    );
    p.circle_filled(
        Pos2::new(body.left() + body.width() * 0.43, body.center().y),
        (width * 0.8).max(1.4),
        color,
    );
    p.line_segment(
        [
            Pos2::new(body.left() + body.width() * 0.62, body.center().y),
            Pos2::new(body.right() - body.width() * 0.12, body.center().y),
        ],
        stroke,
    );
}

fn draw_menu_icon(p: &egui::Painter, rect: Rect, color: Color32) {
    let stroke = Stroke::new(2.0, color);
    let l = rect.left();
    let r = rect.right();
    for i in 0..3 {
        let y = rect.top() + rect.height() * (0.2 + i as f32 * 0.3);
        p.line_segment([Pos2::new(l, y), Pos2::new(r, y)], stroke);
    }
}

fn draw_back_icon(p: &egui::Painter, rect: Rect, color: Color32) {
    let stroke = Stroke::new(2.0, color);
    let c = rect.center();
    let s = rect.width();
    p.line(
        vec![
            Pos2::new(c.x + s * 0.12, c.y - s * 0.34),
            Pos2::new(c.x - s * 0.22, c.y),
            Pos2::new(c.x + s * 0.12, c.y + s * 0.34),
        ],
        stroke,
    );
}

fn draw_plus_icon(p: &egui::Painter, rect: Rect, color: Color32) {
    let stroke = Stroke::new(2.2, color);
    let c = rect.center();
    let s = rect.width() * 0.36;
    p.line_segment(
        [Pos2::new(c.x - s, c.y), Pos2::new(c.x + s, c.y)],
        stroke,
    );
    p.line_segment(
        [Pos2::new(c.x, c.y - s), Pos2::new(c.x, c.y + s)],
        stroke,
    );
}

pub fn draw_nav_icon(
    p: &egui::Painter,
    rect: Rect,
    icon: NavIcon,
    color: Color32,
    selected: bool,
) {
    let c = rect.center();
    let s = rect.width();
    let stroke = Stroke::new(2.0, color);
    let sw = if selected { 2.3 } else { 1.8 };
    let stroke = Stroke::new(sw, color);
    match icon {
        NavIcon::Home => {
            p.line(
                vec![
                    Pos2::new(c.x - s * 0.42, c.y - s * 0.02),
                    Pos2::new(c.x, c.y - s * 0.4),
                    Pos2::new(c.x + s * 0.42, c.y - s * 0.02),
                ],
                stroke,
            );
            p.line(
                vec![
                    Pos2::new(c.x - s * 0.3, c.y - s * 0.08),
                    Pos2::new(c.x - s * 0.3, c.y + s * 0.36),
                    Pos2::new(c.x + s * 0.3, c.y + s * 0.36),
                    Pos2::new(c.x + s * 0.3, c.y - s * 0.08),
                ],
                stroke,
            );
            p.line_segment(
                [
                    Pos2::new(c.x, c.y + s * 0.36),
                    Pos2::new(c.x, c.y + s * 0.06),
                ],
                stroke,
            );
        }
        NavIcon::Chart => {
            let base_y = c.y + s * 0.34;
            for (i, height) in [0.3_f32, 0.58, 0.44].into_iter().enumerate() {
                let x = c.x - s * 0.32 + i as f32 * s * 0.32;
                p.line_segment(
                    [
                        Pos2::new(x, base_y),
                        Pos2::new(x, base_y - s * height),
                    ],
                    stroke,
                );
            }
            p.line_segment(
                [
                    Pos2::new(c.x - s * 0.42, base_y + s * 0.12),
                    Pos2::new(c.x + s * 0.42, base_y + s * 0.12),
                ],
                Stroke::new(1.5, color),
            );
        }
        NavIcon::User => {
            p.circle_stroke(Pos2::new(c.x, c.y - s * 0.14), s * 0.17, stroke);
            let shoulders = arc_points(Pos2::new(c.x, c.y + s * 0.36), s * 0.34, 205.0, 335.0, 16);
            p.line(shoulders, stroke);
        }
        NavIcon::Network => {
            let top = Pos2::new(c.x, c.y - s * 0.28);
            let left = Pos2::new(c.x - s * 0.3, c.y + s * 0.24);
            let right = Pos2::new(c.x + s * 0.3, c.y + s * 0.24);
            p.line_segment([top, left], stroke);
            p.line_segment([top, right], stroke);
            p.line_segment([left, right], Stroke::new(1.5, color));
            for pt in [top, left, right] {
                p.circle_filled(pt, s * 0.1, color);
            }
        }
        NavIcon::Apps => {
            let r = s * 0.18;
            for (dx, dy) in [(-0.22_f32, -0.22_f32), (0.22, -0.22), (-0.22, 0.22), (0.22, 0.22)] {
                let rc = Rect::from_center_size(
                    Pos2::new(c.x + s * dx, c.y + s * dy),
                    egui::vec2(r * 2.0, r * 2.0),
                );
                p.rect(
                    rc,
                    3,
                    if selected { color } else { Color32::TRANSPARENT },
                    stroke,
                    StrokeKind::Inside,
                );
            }
        }
    }
}

fn draw_app_icon(p: &egui::Painter, rect: Rect, icon: AppIcon, color: Color32) {
    let c = rect.center();
    let s = rect.width();
    let stroke = Stroke::new(2.0, color);
    match icon {
        AppIcon::Shield => {
            let points = vec![
                Pos2::new(c.x, c.y - s * 0.44),
                Pos2::new(c.x + s * 0.34, c.y - s * 0.28),
                Pos2::new(c.x + s * 0.3, c.y + s * 0.16),
                Pos2::new(c.x, c.y + s * 0.44),
                Pos2::new(c.x - s * 0.3, c.y + s * 0.16),
                Pos2::new(c.x - s * 0.34, c.y - s * 0.28),
            ];
            p.add(egui::Shape::convex_polygon(
                points,
                Color32::from_rgba_unmultiplied(255, 255, 255, 34),
                stroke,
            ));
            p.line(
                vec![
                    Pos2::new(c.x - s * 0.12, c.y + s * 0.02),
                    Pos2::new(c.x - s * 0.02, c.y + s * 0.14),
                    Pos2::new(c.x + s * 0.16, c.y - s * 0.12),
                ],
                stroke,
            );
        }
        AppIcon::Route => {
            let left = Pos2::new(c.x - s * 0.32, c.y - s * 0.22);
            let right = Pos2::new(c.x + s * 0.32, c.y - s * 0.22);
            let mid = Pos2::new(c.x, c.y + s * 0.28);
            p.line(
                vec![left, Pos2::new(left.x, c.y + s * 0.02), mid],
                stroke,
            );
            p.line(
                vec![right, Pos2::new(right.x, c.y + s * 0.02), mid],
                stroke,
            );
            p.circle_filled(left, s * 0.09, color);
            p.circle_filled(right, s * 0.09, color);
            p.circle_filled(mid, s * 0.1, color);
        }
        AppIcon::Process => {
            let body = Rect::from_center_size(c, egui::vec2(s * 0.66, s * 0.72));
            p.rect(body, 4, Color32::TRANSPARENT, stroke, StrokeKind::Inside);
            for i in 0..3 {
                let y = body.top() + body.height() * (0.25 + i as f32 * 0.25);
                p.line_segment(
                    [
                        Pos2::new(body.left() + body.width() * 0.2, y),
                        Pos2::new(body.right() - body.width() * 0.2, y),
                    ],
                    Stroke::new(1.8, color),
                );
            }
        }
        AppIcon::Startup => {
            let box_rect = Rect::from_center_size(
                Pos2::new(c.x, c.y + s * 0.08),
                egui::vec2(s * 0.68, s * 0.52),
            );
            p.rect(box_rect, 4, Color32::TRANSPARENT, stroke, StrokeKind::Inside);
            p.line_segment(
                [
                    Pos2::new(c.x, c.y + s * 0.28),
                    Pos2::new(c.x, c.y - s * 0.36),
                ],
                stroke,
            );
            p.line(
                vec![
                    Pos2::new(c.x - s * 0.18, c.y - s * 0.18),
                    Pos2::new(c.x, c.y - s * 0.38),
                    Pos2::new(c.x + s * 0.18, c.y - s * 0.18),
                ],
                stroke,
            );
        }
        AppIcon::Reboot => {
            let arc = arc_points(c, s * 0.32, -60.0, 240.0, 20);
            p.line(arc, stroke);
            let tip = c + egui::vec2(s * 0.32 * 220.0_f32.to_radians().cos(), s * 0.32 * 220.0_f32.to_radians().sin());
            p.line(
                vec![
                    Pos2::new(tip.x - s * 0.16, tip.y - s * 0.06),
                    tip,
                    Pos2::new(tip.x - s * 0.02, tip.y - s * 0.2),
                ],
                stroke,
            );
            p.line(
                vec![
                    Pos2::new(c.x, c.y + s * 0.22),
                    Pos2::new(c.x, c.y - s * 0.14),
                ],
                stroke,
            );
        }
        AppIcon::Reset => {
            let arc = arc_points(c, s * 0.32, -50.0, 250.0, 20);
            p.line(arc, stroke);
            p.line(
                vec![
                    Pos2::new(c.x - s * 0.02, c.y - s * 0.42),
                    Pos2::new(c.x + s * 0.2, c.y - s * 0.34),
                    Pos2::new(c.x + s * 0.02, c.y - s * 0.16),
                ],
                stroke,
            );
            p.text(
                c,
                Align2::CENTER_CENTER,
                "!",
                FontId::new(20.0, FontFamily::Proportional),
                color,
            );
        }
    }
}

fn user_color(seed: &str) -> Color32 {
    const COLORS: [Color32; 6] = [
        Color32::from_rgb(0x3B, 0x82, 0xF6),
        Color32::from_rgb(0x8B, 0x5C, 0xF6),
        Color32::from_rgb(0x10, 0xB9, 0x81),
        Color32::from_rgb(0xF5, 0x9E, 0x0B),
        Color32::from_rgb(0xEC, 0x48, 0x99),
        Color32::from_rgb(0x06, 0xB6, 0xD4),
    ];
    let sum: usize = seed.bytes().map(|b| b as usize).sum();
    COLORS[sum % COLORS.len()]
}

fn avatar(ui: &mut Ui, name: &str, size: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), Sense::hover());
    let p = ui.painter_at(rect);
    let color = user_color(name);
    p.circle_filled(rect.center(), size / 2.0, color);
    let initial = name
        .chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "?".to_string());
    p.text(
        rect.center(),
        Align2::CENTER_CENTER,
        initial,
        FontId::new(size * 0.42, FontFamily::Proportional),
        WHITE,
    );
}

fn status_colors(code: u8) -> (Color32, Color32) {
    match code {
        2 => (GREEN_SOFT, GREEN),
        1 => (PRIMARY_SOFT, PRIMARY),
        _ => (SOFT_BG, MUTED),
    }
}

fn user_speed_text(v: f64) -> String {
    if v >= 1024.0 * 1024.0 {
        format!("{:.1} GB/s", v / 1024.0 / 1024.0)
    } else if v >= 1024.0 {
        format!("{:.1} MB/s", v / 1024.0)
    } else {
        format!("{:.0} KB/s", v.max(0.0))
    }
}

fn fmt_minutes(minutes: f64) -> String {
    let min = minutes.max(0.0).floor() as u64;
    if min == 0 {
        "0m".to_string()
    } else if min < 60 {
        format!("{min}m")
    } else {
        let h = min / 60;
        let rest = min % 60;
        if rest > 0 {
            format!("{h}h {rest}m")
        } else {
            format!("{h}h")
        }
    }
}

fn fmt_kb_flow(kb: f64) -> String {
    let n = kb.max(0.0);
    if n >= 1024.0 * 1024.0 * 1024.0 {
        format!("{:.2} TB", n / 1024.0 / 1024.0 / 1024.0)
    } else if n >= 1024.0 * 1024.0 {
        format!("{:.2} GB", n / 1024.0 / 1024.0)
    } else if n >= 1024.0 {
        format!("{:.2} MB", n / 1024.0)
    } else {
        format!("{:.0} KB", n)
    }
}

pub fn draw_user_card(ui: &mut Ui, user: &User) -> bool {
    let name = user.display_name();
    let mac = if user.mac.is_empty() { "--" } else { &user.mac };
    let ip = if user.ip.is_empty() { "--" } else { &user.ip };
    let (status_bg, status_fg) = status_colors(user.online_code);
    let inner = card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            avatar(ui, &name, 38.0);
            ui.add_space(2.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(RichText::new(&name).size(15.0).strong().color(TEXT));
                ui.label(
                    RichText::new(format!("{ip}  |  {mac}"))
                        .size(11.0)
                        .color(MUTED),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
                chip(ui, user.status_text(), status_bg, status_fg);
            });
        });
        ui.add_space(8.0);
        divider(ui);
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let speed = if user.online_code != 0 {
                format!(
                    "Down {}  Up {}",
                    user_speed_text(user.down_speed),
                    user_speed_text(user.up_speed)
                )
            } else {
                "Offline".to_string()
            };
            ui.label(RichText::new(speed).size(11.0).color(MUTED));
            if let Some(mins) = user.today_minutes {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("Today {}", fmt_minutes(mins)))
                            .size(11.0)
                            .color(MUTED),
                    );
                });
            }
        });
    });
    let resp = ui.interact(
        inner.response.rect,
        ui.id().with(("user_card", user.mac.as_str())),
        Sense::click(),
    );
    resp.clicked()
}

fn fmt_wifi_rate(rate: f64, mhz: f64, mode: &str, mcs: Option<f64>) -> String {
    let mut out = if rate > 0.0 {
        format!("{:.1} Mbit/s", rate / 1000.0)
    } else {
        "-".to_string()
    };
    if mhz > 0.0 {
        out.push_str(&format!(" {mhz:.0}MHz"));
    }
    if let Some(m) = mcs {
        if !mode.is_empty() {
            out.push_str(&format!(" {mode}-mcs{m:.0}"));
        }
    }
    out
}

fn signal_color(signal: f64) -> (Color32, Color32) {
    if signal >= -60.0 {
        (GREEN_SOFT, GREEN)
    } else if signal >= -75.0 {
        (ORANGE_SOFT, ORANGE)
    } else {
        (RED_SOFT, RED)
    }
}

pub fn draw_wireless_card(ui: &mut Ui, c: &api::WifiClient) {
    let name = c.display_name();
    let (sig_bg, sig_fg) = signal_color(c.signal);
    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            avatar(ui, &name, 38.0);
            ui.add_space(2.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(RichText::new(&name).size(15.0).strong().color(TEXT));
                if !c.hostname.is_empty() {
                    ui.label(RichText::new(&c.mac).size(11.0).color(MUTED));
                }
            });
            ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
                if !c.band.is_empty() {
                    chip(ui, &c.band, PRIMARY_SOFT, PRIMARY);
                }
            });
        });
        ui.add_space(8.0);
        divider(ui);
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Signal").size(12.0).color(MUTED));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                chip(ui, &format!("{:.0} dBm", c.signal), sig_bg, sig_fg);
            });
        });
        kv_row(ui, "Connected", &api::fmt_uptime(c.connected_time));
        kv_row(
            ui,
            "Receive",
            &fmt_wifi_rate(c.rx_rate, c.rx_mhz, &c.rx_mode, c.rx_mcs),
        );
        kv_row(
            ui,
            "Transmit",
            &fmt_wifi_rate(c.tx_rate, c.tx_mhz, &c.tx_mode, c.tx_mcs),
        );
        kv_row(ui, "Interface", if c.ifname.is_empty() { "--" } else { &c.ifname });
    });
}

fn lease_list(ui: &mut Ui, leases: &[api::Lease], title: &str, sub: &str) {
    if leases.is_empty() {
        empty_state(ui, title, sub);
        return;
    }
    for lease in leases {
        card_tight().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(if lease.hostname.is_empty() { "-" } else { &lease.hostname })
                        .size(14.0)
                        .strong()
                        .color(TEXT),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if lease.active {
                        chip(ui, "Active", GREEN_SOFT, GREEN);
                    } else {
                        chip(ui, "Inactive", SOFT_BG, MUTED);
                    }
                });
            });
            ui.add_space(6.0);
            kv_row(ui, "MAC", if lease.mac.is_empty() { "--" } else { &lease.mac });
            kv_row(ui, "IP", if lease.ip.is_empty() { "--" } else { &lease.ip });
            let expires = if lease.expires > 0.0 {
                api::fmt_uptime(lease.expires)
            } else {
                "--".to_string()
            };
            kv_row(ui, "Lease time", &expires);
        });
    }
}

pub(crate) fn device_form_field(
    ui: &mut Ui,
    label: &str,
    field: FormField,
    value: &str,
    placeholder: &str,
    active: bool,
    password: bool,
) -> bool {
    ui.label(RichText::new(label).size(12.0).color(MUTED));
    ui.add_space(4.0);
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 44.0), Sense::hover());
    let resp = ui.interact(rect, ui.id().with(("form_field", label)), Sense::click());
    let p = ui.painter_at(rect);
    let bg = if active {
        Color32::from_rgb(0xF8, 0xFB, 0xFF)
    } else {
        SOFT_BG
    };
    p.rect(
        rect,
        10,
        bg,
        Stroke::new(
            if active { 1.6 } else { 1.0 },
            if active { PRIMARY } else { BORDER },
        ),
        StrokeKind::Inside,
    );
    let show = if password {
        "*".repeat(value.chars().count())
    } else {
        value.to_string()
    };
    let text = if value.is_empty() {
        placeholder.to_string()
    } else {
        show
    };
    let color = if value.is_empty() { MUTED } else { TEXT };
    let clip = p.with_clip_rect(Rect::from_min_max(
        Pos2::new(rect.left() + 2.0, rect.top()),
        Pos2::new(rect.right() - 8.0, rect.bottom()),
    ));
    clip.text(
        Pos2::new(rect.left() + 12.0, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(15.0),
        color,
    );
    if active {
        let x = rect.left() + 13.0 + 8.0;
        let _ = x;
    }
    ui.add_space(4.0);
    resp.clicked()
}

pub(crate) fn form_switch(ui: &mut Ui, label: &str, sub: &str, on: bool) -> bool {
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 46.0), Sense::hover());
    let resp = ui.interact(rect, ui.id().with(("switch", label)), Sense::click());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 10, SOFT_BG);
    p.text(
        Pos2::new(rect.left() + 12.0, rect.top() + 16.0),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.0),
        TEXT,
    );
    p.text(
        Pos2::new(rect.left() + 12.0, rect.top() + 32.0),
        Align2::LEFT_CENTER,
        sub,
        FontId::proportional(10.0),
        MUTED,
    );
    let sw = Rect::from_center_size(
        Pos2::new(rect.right() - 32.0, rect.center().y),
        egui::vec2(44.0, 24.0),
    );
    p.rect_filled(sw, 12, if on { PRIMARY } else { Color32::from_rgb(0xCB, 0xD5, 0xE1) });
    let knob_x = if on { sw.right() - 12.0 } else { sw.left() + 12.0 };
    p.circle_filled(Pos2::new(knob_x, sw.center().y), 9.0, WHITE);
    resp.clicked()
}

pub(crate) fn user_detail_rows(ui: &mut Ui, user: &User) {
    let name = user.display_name();
    ui.horizontal(|ui| {
        avatar(ui, &name, 44.0);
        ui.add_space(2.0);
        ui.vertical(|ui| {
            ui.label(RichText::new(&name).size(17.0).strong().color(TEXT));
            let (bg, fg) = status_colors(user.online_code);
            chip(ui, user.status_text(), bg, fg);
        });
    });
    ui.add_space(8.0);
    divider(ui);
    ui.add_space(6.0);
    kv_row(ui, "IP", if user.ip.is_empty() { "--" } else { &user.ip });
    kv_row(ui, "MAC", if user.mac.is_empty() { "--" } else { &user.mac });
    kv_row(ui, "Hostname", if user.hostname.is_empty() { "--" } else { &user.hostname });
    kv_row(ui, "Nickname", if user.nickname.is_empty() { "--" } else { &user.nickname });
    kv_row(ui, "Download", &user_speed_text(user.down_speed));
    kv_row(ui, "Upload", &user_speed_text(user.up_speed));
    if let Some(m) = user.today_minutes {
        kv_row(ui, "Today time", &fmt_minutes(m));
    }
    if user.up_flow.is_some() || user.down_flow.is_some() {
        let up = user.up_flow.unwrap_or(0.0);
        let down = user.down_flow.unwrap_or(0.0);
        kv_row(
            ui,
            "Today flow",
            &format!("Up {}  Down {}", fmt_kb_flow(up), fmt_kb_flow(down)),
        );
    }
    if !user.app.is_empty() {
        kv_row(ui, "Current app", &user.app);
    }
    if !user.applist.is_empty() {
        kv_row(ui, "App list", &user.applist.join(", "));
    }
    if !user.url.is_empty() {
        kv_row(ui, "URL", &user.url);
    }
}

pub(crate) fn port_detail_rows(ui: &mut Ui, port: &PortInfo) {
    ui.horizontal(|ui| {
        let link_up = port.carrier && port.up;
        ui.label(
            RichText::new(if port.label.is_empty() { &port.name } else { &port.label })
                .size(18.0)
                .strong(),
        );
        if !port.role.is_empty() {
            let role = port.role.to_uppercase();
            chip(
                ui,
                &role,
                if role == "WAN" { ORANGE_SOFT } else { PRIMARY_SOFT },
                if role == "WAN" { ORANGE } else { PRIMARY },
            );
        }
        if link_up {
            chip(ui, "Connected", GREEN_SOFT, GREEN);
        } else {
            chip(ui, "Link down", SOFT_BG, MUTED);
        }
    });
    ui.add_space(8.0);
    divider(ui);
    ui.add_space(6.0);
    kv_row(ui, "Interface", &port.name);
    kv_row(ui, "MAC", if port.mac.is_empty() { "--" } else { &port.mac });
    let speed = if port.speed > 0.0 {
        format!("{:.0} Mbps", port.speed)
    } else {
        "--".to_string()
    };
    kv_row(ui, "Speed", &speed);
    kv_row(ui, "Duplex", if port.duplex.is_empty() { "--" } else { &port.duplex });
    kv_row(
        ui,
        "State",
        if port.up { "Up" } else { "Down" },
    );
    ui.add_space(4.0);
    divider(ui);
    ui.add_space(6.0);
    kv_row(
        ui,
        "RX bytes",
        &format!("{} ({:.0} packets)", api::fmt_bytes(port.rx_bytes), port.rx_packets),
    );
    kv_row(
        ui,
        "TX bytes",
        &format!("{} ({:.0} packets)", api::fmt_bytes(port.tx_bytes), port.tx_packets),
    );
    kv_row(
        ui,
        "Errors",
        &format!("RX {:.0}  /  TX {:.0}", port.rx_errors, port.tx_errors),
    );
}

pub(crate) fn client_data_snapshot(app: &OpApp) -> ClientData {
    app.clients.clone()
}

pub(crate) fn network_data_snapshot(app: &OpApp) -> NetworkData {
    app.network.clone()
}
