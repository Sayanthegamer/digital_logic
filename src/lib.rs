#![windows_subsystem = "windows"]
#![allow(clippy::type_complexity)]

pub mod editor;
pub mod engine;

use editor::Editor;

impl eframe::App for Editor {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.step_frame(ctx);
        if self.should_request_repaint() {
            ctx.request_repaint();
        }
    }
}

pub fn main() -> eframe::Result<()> {
    let startup_settings = editor::state::load_app_settings();
    let resolutions = [
        (800.0, 600.0),
        (1024.0, 768.0),
        (1280.0, 720.0),
        (1600.0, 900.0),
        (1920.0, 1080.0),
    ];
    let (init_w, init_h) = resolutions[startup_settings.resolution_idx.min(resolutions.len() - 1)];
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Digital Logic Simulator")
        .with_inner_size([init_w, init_h])
        .with_min_inner_size([640.0, 480.0]);
    if startup_settings.is_fullscreen {
        viewport = viewport.with_fullscreen(true);
    }
    let native_options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "Digital Logic Simulator",
        native_options,
        Box::new(|cc| {
            editor::gui::setup_egui_context(&cc.egui_ctx);
            let mut editor = Editor::new();
            editor.enable_worker_thread(&cc.egui_ctx);
            Ok(Box::new(editor))
        }),
    )
}
