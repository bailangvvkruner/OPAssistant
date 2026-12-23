#![cfg(target_os = "android")]

mod android_ime;
mod android_insets;
mod api;
mod app;
mod store;
mod ui;

use app::OpApp;
use eframe::egui;
use std::path::PathBuf;
use std::time::{Duration, Instant};

struct NativeApp {
    app: OpApp,
    android: android_activity::AndroidApp,
    ime: android_ime::AndroidIme,
    last_inset_check: Instant,
    last_insets_px: android_insets::InsetsPx,
}

impl NativeApp {
    fn refresh_insets(&mut self, ctx: &egui::Context) {
        if self.last_inset_check.elapsed() < Duration::from_millis(180) {
            return;
        }
        self.last_inset_check = Instant::now();
        let px = android_insets::query_insets(&self.android);
        if px == self.last_insets_px && self.last_insets_px.left >= 0 {
            return;
        }
        self.last_insets_px = px;
        let ppp = ctx.pixels_per_point().max(0.5);
        let safe = app::SafeArea {
            left: px.left as f32 / ppp,
            top: px.top as f32 / ppp,
            right: px.right as f32 / ppp,
            bottom: px.bottom as f32 / ppp,
            ime: px.ime as f32 / ppp,
        };
        log::info!(
            "Android insets px={:?} ppp={:.3} -> points top={:.1} bottom={:.1} ime={:.1} left={:.1} right={:.1}",
            px,
            ppp,
            safe.top,
            safe.bottom,
            safe.ime,
            safe.left,
            safe.right
        );
        if self.app.safe != safe {
            self.app.safe = safe;
            ctx.request_repaint();
        }
    }
}

impl eframe::App for NativeApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.refresh_insets(&ctx);
        self.app.ui(ui);
        self.ime.sync(&mut self.app, &ctx, self.last_insets_px.ime);
    }
}

#[unsafe(no_mangle)]
fn android_main(app: android_activity::AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default().with_max_level(log::LevelFilter::Info),
    );
    let data_dir = app
        .internal_data_path()
        .unwrap_or_else(|| PathBuf::from("/data/local/tmp/opassistant"));
    log::info!("OPAssistant native Rust starting, data dir: {}", data_dir.display());
    let app_handle = app.clone();
    let options = eframe::NativeOptions {
        android_app: Some(app),
        ..Default::default()
    };
    let result = eframe::run_native(
        "OPAssistant",
        options,
        Box::new(move |cc| {
            install_system_fonts(&cc.egui_ctx);
            Ok(Box::new(NativeApp {
                app: OpApp::new(data_dir),
                android: app_handle.clone(),
                ime: android_ime::AndroidIme::new(app_handle),
                last_inset_check: Instant::now() - Duration::from_secs(1),
                last_insets_px: android_insets::InsetsPx {
                    left: -1,
                    top: -1,
                    right: -1,
                    bottom: -1,
                    ime: -1,
                },
            }))
        }),
    );
    if let Err(err) = result {
        log::error!("eframe failed to start: {err}");
    }
}

/// Load a system CJK font so Chinese SSIDs, hostnames and device remarks render
/// correctly. Android ships Noto Sans CJK under /system/fonts on all modern
/// releases, so we can reuse it without bundling a large font in the APK.
fn install_system_fonts(ctx: &egui::Context) {
    let candidates = [
        "/system/fonts/NotoSansCJK-Regular.ttc",
        "/system/fonts/NotoSansCJKsc-Regular.otf",
        "/system/fonts/NotoSansSC-Regular.otf",
        "/system/fonts/DroidSansFallback.ttf",
    ];
    let mut loaded = false;
    let mut fonts = egui::FontDefinitions::default();
    for path in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            if bytes.len() < 1024 {
                continue;
            }
            let data = egui::FontData::from_owned(bytes);
            fonts
                .font_data
                .insert("system_cjk".to_owned(), std::sync::Arc::new(data));
            for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
                if let Some(list) = fonts.families.get_mut(&family) {
                    list.push("system_cjk".to_owned());
                }
            }
            loaded = true;
            log::info!("Loaded CJK system font from {path}");
            break;
        }
    }
    if loaded {
        ctx.set_fonts(fonts);
    } else {
        log::info!("No CJK system font found; using built-in fonts");
    }
}
