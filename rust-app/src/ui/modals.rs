use super::*;
use egui::{Event, Key};

impl OpApp {
    pub(crate) fn handle_keyboard_events(&mut self, ctx: &Context) {
        // Hardware / emulator keyboard events still reach egui directly. The
        // Android on-screen keyboard is handled by the native IME bridge.
        let active = matches!(&self.modal, Modal::DeviceForm(m) if m.active_field.is_some());
        let is_form = matches!(self.modal, Modal::DeviceForm(_));
        if !active && !is_form {
            if matches!(self.modal, Modal::None) {
                return;
            }
            let esc = ctx.input(|i| {
                i.events.iter().any(|ev| {
                    matches!(
                        ev,
                        Event::Key {
                            key: Key::Escape,
                            pressed: true,
                            ..
                        }
                    )
                })
            });
            if esc {
                self.modal = Modal::None;
            }
            return;
        }
        let events = ctx.input(|i| i.events.clone());
        for ev in &events {
            match ev {
                Event::Text(text) if active => {
                    for ch in text.chars() {
                        if !ch.is_control() {
                            self.add_form_char(ch);
                        }
                    }
                }
                Event::Key {
                    key,
                    pressed: true,
                    ..
                } => match key {
                    Key::Backspace if active => self.pop_form_char(),
                    Key::Enter if active => self.submit_device_form(),
                    Key::Escape => {
                        if active {
                            self.close_keyboard();
                        } else {
                            self.modal = Modal::None;
                        }
                    }
                    _ => {}
                },
                _ => {}
            }
        }
    }

    pub(crate) fn draw_toast(&mut self, ctx: &Context) {
        if self.toast.at.is_none() {
            return;
        }
        let text = self.toast.text.clone();
        let bottom = if matches!(self.modal, Modal::None) {
            86.0
        } else {
            60.0
        } + self.safe.bottom;
        egui::Area::new(Id::new("toast_layer"))
            .order(Order::Tooltip)
            .anchor(Align2::CENTER_BOTTOM, egui::vec2(0.0, -bottom))
            .show(ctx, |ui| {
                Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(31, 41, 55, 235))
                    .corner_radius(18)
                    .inner_margin(Margin {
                        left: 16,
                        right: 16,
                        top: 9,
                        bottom: 9,
                    })
                    .show(ui, |ui| {
                        ui.label(RichText::new(text).size(13.0).color(WHITE));
                    });
            });
    }

    fn draw_modal_body(
        &mut self,
        ui: &mut Ui,
        modal: &Modal,
        ctx: &Context,
        close_after: &mut bool,
    ) {
        match modal {
            Modal::DeviceForm(form) => {
                self.modal_device_form(ui, form);
            }
            Modal::AppMenu => self.modal_app_menu(ui),
            Modal::DeviceMenu { device_id } => {
                self.modal_device_menu(ui, device_id);
            }
            Modal::DeleteConfirm { device_id } => {
                self.modal_delete_confirm(ui, device_id);
            }
            Modal::PortDetail(port) => {
                port_detail_rows(ui, port);
                ui.add_space(14.0);
                if primary_button_wide(ui, "Close").clicked() {
                    *close_after = true;
                }
            }
            Modal::UserDetail(user) => {
                user_detail_rows(ui, user);
                ui.add_space(14.0);
                if primary_button_wide(ui, "Close").clicked() {
                    *close_after = true;
                }
            }
            Modal::RebootConfirm => {
                self.modal_reboot_confirm(ui, ctx);
            }
            Modal::ResetConfirm => {
                self.modal_reset_confirm(ui, ctx);
            }
            Modal::Message { title, lines } => {
                ui.label(
                    RichText::new(title)
                        .size(18.0)
                        .strong()
                        .color(TEXT),
                );
                ui.add_space(8.0);
                divider(ui);
                ui.add_space(8.0);
                for line in lines {
                    ui.add(
                        Label::new(
                            RichText::new(line)
                                .size(13.0)
                                .color(MUTED),
                        )
                        .wrap(),
                    );
                    ui.add_space(4.0);
                }
                ui.add_space(8.0);
                if primary_button_wide(ui, "Close").clicked() {
                    *close_after = true;
                }
            }
            Modal::None => {}
        }
    }

    pub(crate) fn draw_modals(&mut self, ctx: &Context, modal_was_open: bool) {
        if matches!(self.modal, Modal::None) {
            return;
        }
        let modal = self.modal.clone();
        let screen = ctx.viewport_rect();
        let safe = self.safe;
        let allow_mask_close = !matches!(modal, Modal::DeviceForm(_));
        let kb_open =
            matches!(&modal, Modal::DeviceForm(f) if f.active_field.is_some()) && safe.ime > 1.0;

        if allow_mask_close {
            let backdrop = egui::Area::new(Id::new("modal_backdrop"))
                .order(Order::Foreground)
                .fixed_pos(screen.min)
                .show(ctx, |ui| {
                    let (rect, _) =
                        ui.allocate_exact_size(screen.size(), Sense::hover());
                    let resp = ui.interact(rect, Id::new("backdrop_hit"), Sense::click());
                    ui.painter()
                        .rect_filled(rect, 0, Color32::from_black_alpha(110));
                    resp
                });
            // Handled after the card is drawn so clicks inside the card never close it.
            let _ = backdrop;
        } else {
            egui::Area::new(Id::new("modal_backdrop"))
                .order(Order::Foreground)
                .fixed_pos(screen.min)
                .show(ctx, |ui| {
                    let (rect, _) =
                        ui.allocate_exact_size(screen.size(), Sense::hover());
                    ui.interact(rect, Id::new("backdrop_hit"), Sense::click());
                    ui.painter()
                        .rect_filled(rect, 0, Color32::from_black_alpha(110));
                });
        }

        let top_offset = 24.0;
        let bottom_gap = 24.0;
        let bottom_reserved = if kb_open {
            safe.bottom.max(safe.ime)
        } else {
            safe.bottom
        };
        let avail_h = (screen.height() - safe.top - bottom_reserved - top_offset - bottom_gap)
            .max(160.0);
        let width = (screen.width() - safe.left - safe.right - 24.0)
            .min(420.0)
            .max(180.0);
        let inner_width = (width - 32.0).max(160.0);
        let mut close_after = false;

        let area = egui::Area::new(Id::new("modal_card"))
            .order(Order::Tooltip)
            .anchor(
                Align2::CENTER_TOP,
                egui::vec2((safe.left - safe.right) / 2.0, safe.top + top_offset),
            )
            .default_size(egui::vec2(width, avail_h))
            .show(ctx, |ui| {
                Frame::new()
                    .fill(WHITE)
                    .corner_radius(16u8)
                    .inner_margin(Margin::same(16))
                    .stroke(Stroke::new(1.0, BORDER))
                    .shadow(egui::Shadow {
                        offset: [0, 6],
                        blur: 22,
                        spread: 0,
                        color: Color32::from_black_alpha(45),
                    })
                    .show(ui, |ui| {
                        ui.set_width(inner_width);
                        if kb_open {
                            ScrollArea::vertical()
                                .id_salt("modal_body_scroll_kb")
                                .max_height((avail_h - 32.0).max(160.0))
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.set_width(inner_width);
                                    self.draw_modal_body(ui, &modal, ctx, &mut close_after);
                                });
                        } else {
                            self.draw_modal_body(ui, &modal, ctx, &mut close_after);
                        }
                    });
            });

        let modal_rect = area.response.rect;
        if close_after {
            self.modal = Modal::None;
            return;
        }
        if allow_mask_close && modal_was_open {
            let ptr = ctx.input(|i| i.pointer.interact_pos());
            let inside = ptr.map(|p| modal_rect.contains(p)).unwrap_or(false);
            if !inside {
                let clicked = ctx.input(|i| i.pointer.any_click());
                // Only close when the click happened outside the card.
                let click_pos = ctx.input(|i| i.pointer.interact_pos());
                if clicked && click_pos.map(|p| !rect_contains_grown(modal_rect, p)).unwrap_or(false) {
                    self.modal = Modal::None;
                    return;
                }
            }
        }

    }

    fn modal_device_form(&mut self, ui: &mut Ui, form: &crate::app::DeviceFormModal) {
        let title = if form.editing_id.is_some() {
            "Edit Device"
        } else {
            "Add Device"
        };
        ui.label(RichText::new(title).size(18.0).strong().color(TEXT));
        ui.label(
            RichText::new("OpenWrt router connection details")
                .size(11.0)
                .color(MUTED),
        );
        ui.add_space(10.0);

        let mut focus: Option<FormField> = None;

        if device_form_field(
            ui,
            "Remark",
            FormField::Name,
            &form.form.name,
            "e.g. OpenWrt One",
            form.active_field == Some(FormField::Name),
            false,
        ) {
            focus = Some(FormField::Name);
        }
        if device_form_field(
            ui,
            "Host Address",
            FormField::Host,
            &form.form.host,
            "192.168.1.1 or IPv6",
            form.active_field == Some(FormField::Host),
            false,
        ) {
            focus = Some(FormField::Host);
        }
        ui.horizontal(|ui| {
            // Port and username side by side to keep the form compact.
            let gap = 10.0;
            let w = (ui.available_width() - gap) / 2.0;
            ui.allocate_ui_with_layout(
                egui::vec2(w, 68.0),
                Layout::top_down(Align::LEFT),
                |ui| {
                    ui.set_width(w);
                    if device_form_field(
                        ui,
                        "Port",
                        FormField::Port,
                        &form.form.port,
                        "80",
                        form.active_field == Some(FormField::Port),
                        false,
                    ) {
                        focus = Some(FormField::Port);
                    }
                },
            );
            ui.add_space(gap);
            ui.allocate_ui_with_layout(
                egui::vec2(w, 68.0),
                Layout::top_down(Align::LEFT),
                |ui| {
                    ui.set_width(w);
                    if device_form_field(
                        ui,
                        "Username",
                        FormField::Username,
                        &form.form.username,
                        "root",
                        form.active_field == Some(FormField::Username),
                        false,
                    ) {
                        focus = Some(FormField::Username);
                    }
                },
            );
        });
        if device_form_field(
            ui,
            "Password",
            FormField::Password,
            &form.form.password,
            "Router password",
            form.active_field == Some(FormField::Password),
            true,
        ) {
            focus = Some(FormField::Password);
        }

        ui.add_space(4.0);
        if form_switch(
            ui,
            "Use HTTPS",
            "Encrypt the ubus connection (port 443)",
            form.form.use_https,
        ) {
            if let Modal::DeviceForm(ref mut dm) = self.modal {
                dm.form.use_https = !dm.form.use_https;
                dm.error.clear();
            }
        }

        if let Some(field) = focus {
            self.set_field(field);
        }

        if !form.error.is_empty() {
            ui.add_space(6.0);
            ui.add(
                Label::new(
                    RichText::new(&form.error)
                        .size(12.0)
                        .color(RED),
                )
                .wrap(),
            );
        }

        ui.add_space(10.0);
        let gap = 10.0;
        let bw = (ui.available_width() - gap) / 2.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            let cancel = ui.add(
                egui::Button::new(RichText::new("Cancel").size(14.0).strong().color(TEXT))
                    .fill(SOFT_BG)
                    .stroke(Stroke::new(1.0, BORDER))
                    .corner_radius(10)
                    .min_size(egui::vec2(bw, 42.0)),
            );
            let save = ui.add(
                egui::Button::new(RichText::new("Save").size(14.0).strong().color(WHITE))
                    .fill(PRIMARY)
                    .stroke(Stroke::NONE)
                    .corner_radius(10)
                    .min_size(egui::vec2(bw, 42.0)),
            );
            if cancel.clicked() {
                self.modal = Modal::None;
            }
            if save.clicked() {
                self.submit_device_form();
            }
        });
    }

    fn modal_app_menu(&mut self, ui: &mut Ui) {
        ui.label(RichText::new("Menu").size(18.0).strong().color(TEXT));
        ui.add_space(8.0);
        divider(ui);
        ui.add_space(6.0);
        let mut selected: Option<Modal> = None;
        if menu_row(ui, "Help", "How to connect your router") {
            selected = Some(Modal::Message {
                title: "Help".to_string(),
                lines: vec![
                    "1. Make sure your phone is connected to the router Wi-Fi or LAN."
                        .to_string(),
                    "2. Tap + and enter the router IP address, port, username and password."
                        .to_string(),
                    "3. Default OpenWrt address: 192.168.1.1, port 80, username root."
                        .to_string(),
                    "IPv4 and IPv6 hosts are supported, including link-local zones."
                        .to_string(),
                ],
            });
        }
        if menu_row(ui, "Language Settings", "English") {
            selected = Some(Modal::Message {
                title: "Language Settings".to_string(),
                lines: vec![
                    "Current language: English".to_string(),
                    "This pure Rust native build currently ships with English UI labels."
                        .to_string(),
                ],
            });
        }
        if menu_row(ui, "About", "Version 1.1.0") {
            selected = Some(Modal::Message {
                title: "About OPAssistant".to_string(),
                lines: vec![
                    "OPAssistant 1.1.0".to_string(),
                    "A pure Rust native OpenWrt assistant.".to_string(),
                    "Built with egui / eframe. No WebView, no JavaScript."
                        .to_string(),
                    "Supports OpenWrt ubus JSON-RPC over IPv4 and IPv6."
                        .to_string(),
                ],
            });
        }
        if let Some(modal) = selected {
            self.modal = modal;
        }
    }

    fn modal_device_menu(&mut self, ui: &mut Ui, device_id: &str) {
        let dev = self
            .devices
            .iter()
            .find(|d| d.id == device_id)
            .cloned();
        let Some(dev) = dev else {
            self.modal = Modal::None;
            return;
        };
        ui.label(RichText::new(&dev.name).size(18.0).strong().color(TEXT));
        ui.label(
            RichText::new(format!("{}:{}", dev.ip, dev.port))
                .size(12.0)
                .color(MUTED),
        );
        ui.add_space(8.0);
        divider(ui);
        ui.add_space(8.0);
        if menu_row(ui, "Edit Device", "Change address, port or credentials") {
            self.open_edit_device(device_id);
            return;
        }
        if menu_row(ui, "Delete Device", "Remove from saved devices") {
            self.modal = Modal::DeleteConfirm {
                device_id: device_id.to_string(),
            };
            return;
        }
        ui.add_space(6.0);
        if secondary_button(ui, "Cancel").clicked() {
            self.modal = Modal::None;
        }
    }

    fn modal_delete_confirm(&mut self, ui: &mut Ui, device_id: &str) {
        let name = self
            .devices
            .iter()
            .find(|d| d.id == device_id)
            .map(|d| d.name.clone())
            .unwrap_or_else(|| "this device".to_string());
        ui.label(RichText::new("Delete Device").size(18.0).strong().color(TEXT));
        ui.add_space(8.0);
        ui.add(
            Label::new(
                RichText::new(format!(
                    "Remove \"{name}\" from the saved device list? This cannot be undone."
                ))
                .size(13.0)
                .color(MUTED),
            )
            .wrap(),
        );
        ui.add_space(14.0);
        let gap = 10.0;
        let bw = (ui.available_width() - gap) / 2.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            if ui
                .add(
                    egui::Button::new(RichText::new("Cancel").size(14.0).strong().color(TEXT))
                        .fill(SOFT_BG)
                        .stroke(Stroke::new(1.0, BORDER))
                        .corner_radius(10)
                        .min_size(egui::vec2(bw, 42.0)),
                )
                .clicked()
            {
                self.modal = Modal::None;
            }
            if ui
                .add(
                    egui::Button::new(RichText::new("Delete").size(14.0).strong().color(WHITE))
                        .fill(RED)
                        .stroke(Stroke::NONE)
                        .corner_radius(10)
                        .min_size(egui::vec2(bw, 42.0)),
                )
                .clicked()
            {
                self.delete_device(device_id);
            }
        });
    }

    fn modal_reboot_confirm(&mut self, ui: &mut Ui, ctx: &Context) {
        ui.label(RichText::new("Reboot Device").size(18.0).strong().color(TEXT));
        ui.add_space(8.0);
        ui.add(
            Label::new(
                RichText::new(
                    "The router will reboot. Network access will be interrupted for about 1 minute.",
                )
                .size(13.0)
                .color(MUTED),
            )
            .wrap(),
        );
        ui.add_space(14.0);
        let gap = 10.0;
        let bw = (ui.available_width() - gap) / 2.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            if ui
                .add(
                    egui::Button::new(RichText::new("Cancel").size(14.0).strong().color(TEXT))
                        .fill(SOFT_BG)
                        .stroke(Stroke::new(1.0, BORDER))
                        .corner_radius(10)
                        .min_size(egui::vec2(bw, 42.0)),
                )
                .clicked()
            {
                self.modal = Modal::None;
            }
            if ui
                .add(
                    egui::Button::new(RichText::new("Reboot").size(14.0).strong().color(WHITE))
                        .fill(ORANGE)
                        .stroke(Stroke::NONE)
                        .corner_radius(10)
                        .min_size(egui::vec2(bw, 42.0)),
                )
                .clicked()
            {
                self.do_reboot(ctx);
            }
        });
    }

    fn modal_reset_confirm(&mut self, ui: &mut Ui, ctx: &Context) {
        ui.label(
            RichText::new("Factory Reset")
                .size(18.0)
                .strong()
                .color(RED),
        );
        ui.add_space(8.0);
        ui.add(
            Label::new(
                RichText::new(
                    "This will erase all router settings and reboot into the default configuration. This action cannot be undone!",
                )
                .size(13.0)
                .color(MUTED),
            )
            .wrap(),
        );
        ui.add_space(14.0);
        let gap = 10.0;
        let bw = (ui.available_width() - gap) / 2.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            if ui
                .add(
                    egui::Button::new(RichText::new("Cancel").size(14.0).strong().color(TEXT))
                        .fill(SOFT_BG)
                        .stroke(Stroke::new(1.0, BORDER))
                        .corner_radius(10)
                        .min_size(egui::vec2(bw, 42.0)),
                )
                .clicked()
            {
                self.modal = Modal::None;
            }
            if ui
                .add(
                    egui::Button::new(RichText::new("Factory Reset").size(14.0).strong().color(WHITE))
                        .fill(RED)
                        .stroke(Stroke::NONE)
                        .corner_radius(10)
                        .min_size(egui::vec2(bw, 42.0)),
                )
                .clicked()
            {
                self.do_factory_reset(ctx);
            }
        });
    }
}

fn rect_contains_grown(rect: Rect, pos: Pos2) -> bool {
    rect.expand(2.0).contains(pos)
}

fn menu_row(ui: &mut Ui, label: &str, sub: &str) -> bool {
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 58.0), Sense::hover());
    let resp = ui.interact(rect, ui.id().with(("menu_row", label)), Sense::click());
    let p = ui.painter_at(rect);
    if resp.hovered() {
        p.rect_filled(rect, 10, SOFT_BG);
    }
    p.text(
        Pos2::new(rect.left() + 10.0, rect.top() + 19.0),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(14.5),
        TEXT,
    );
    p.text(
        Pos2::new(rect.left() + 10.0, rect.top() + 39.0),
        Align2::LEFT_CENTER,
        sub,
        FontId::proportional(11.0),
        MUTED,
    );
    // Chevron
    let c = Pos2::new(rect.right() - 16.0, rect.center().y);
    p.line(
        vec![
            Pos2::new(c.x - 4.0, c.y - 6.0),
            Pos2::new(c.x + 2.0, c.y),
            Pos2::new(c.x - 4.0, c.y + 6.0),
        ],
        Stroke::new(1.8, MUTED),
    );
    resp.clicked()
}
