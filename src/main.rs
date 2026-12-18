use eframe::egui;

#[derive(Clone, Copy, PartialEq, Eq)]
enum MascotState {
    Idle,
    Walk,
    Thinking,
    Wave,
    Happy,
}

impl MascotState {
    fn label(self) -> &'static str {
        match self {
            MascotState::Idle => "Idle",
            MascotState::Walk => "Walking",
            MascotState::Thinking => "Thinking...",
            MascotState::Wave => "Saying Hello",
            MascotState::Happy => "Celebrating",
        }
    }
}

struct ClaudeSkyApp {
    state: MascotState,
    prompt: String,
    status_text: String,
    pip_compact: bool,
    show_settings: bool,
    time: f32,
    bg_opacity: u8,
    always_on_top: bool,
    api_endpoint: String,
}

impl Default for ClaudeSkyApp {
    fn default() -> Self {
        Self {
            state: MascotState::Idle,
            prompt: String::new(),
            status_text: "Ready".to_string(),
            pip_compact: false,
            show_settings: false,
            time: 0.0,
            bg_opacity: 235,
            always_on_top: true,
            api_endpoint: "https://api.anthropic.com/v1/messages".to_string(),
        }
    }
}

impl ClaudeSkyApp {
    fn snap_to(&self, ctx: &egui::Context, pos_mode: &str) {
        let monitor = ctx.input(|i| i.viewport().monitor_size).unwrap_or(egui::vec2(1920.0, 1080.0));
        let win_size = ctx.input(|i| i.viewport().outer_rect.map(|r| r.size())).unwrap_or(egui::vec2(340.0, 260.0));
        let margin = 24.0;
        let y = (monitor.y - win_size.y - margin - 40.0).max(margin);
        let x = match pos_mode {
            "left" => margin,
            "center" => (monitor.x - win_size.x) * 0.5,
            "right" => (monitor.x - win_size.x - margin).max(margin),
            _ => margin,
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(x, y)));
    }
}

impl eframe::App for ClaudeSkyApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.time += ctx.input(|i| i.unstable_dt).min(0.05);
        ctx.request_repaint();

        let panel_frame = egui::Frame::none()
            .fill(egui::Color32::from_rgba_unmultiplied(20, 20, 25, self.bg_opacity))
            .rounding(egui::Rounding::same(16.0))
            .stroke(egui::Stroke::new(1.0_f32, egui::Color32::from_rgba_unmultiplied(255, 130, 50, 140)))
            .inner_margin(egui::Margin::same(14.0));

        egui::CentralPanel::default()
            .frame(egui::Frame::none())
            .show(ctx, |ui| {
                panel_frame.show(ui, |ui| {
                    // Header bar (draggable)
                    let header = ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("ClaudeSky")
                                .strong()
                                .size(14.0)
                                .color(egui::Color32::from_rgb(255, 145, 70)),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Close").clicked() {
                                std::process::exit(0);
                            }
                            if ui.selectable_label(self.show_settings, "Config").clicked() {
                                self.show_settings = !self.show_settings;
                            }
                            let pip_label = if self.pip_compact { "Expand" } else { "PiP" };
                            if ui.small_button(pip_label).clicked() {
                                self.pip_compact = !self.pip_compact;
                                if self.pip_compact {
                                    self.show_settings = false;
                                }
                            }
                        });
                    });

                    if header.response.interact(egui::Sense::drag()).dragged() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                    }

                    ui.add_space(8.0);

                    if self.show_settings {
                        ui.label(egui::RichText::new("Configuration").strong().size(13.0));
                        ui.separator();
                        let mut op = self.bg_opacity as f32;
                        if ui.add(egui::Slider::new(&mut op, 100.0..=255.0).text("Opacity")).changed() {
                            self.bg_opacity = op as u8;
                        }
                        if ui.checkbox(&mut self.always_on_top, "Always on Top").changed() {
                            let level = if self.always_on_top {
                                egui::WindowLevel::AlwaysOnTop
                            } else {
                                egui::WindowLevel::Normal
                            };
                            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(level));
                        }
                        ui.add_space(4.0);
                        ui.label(egui::RichText::new("API Endpoint:").size(11.0).color(egui::Color32::GRAY));
                        ui.add(egui::TextEdit::singleline(&mut self.api_endpoint).desired_width(ui.available_width()));
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Snap:").size(11.0).color(egui::Color32::GRAY));
                            if ui.small_button("Left").clicked() { self.snap_to(ctx, "left"); }
                            if ui.small_button("Center").clicked() { self.snap_to(ctx, "center"); }
                            if ui.small_button("Right").clicked() { self.snap_to(ctx, "right"); }
                        });
                        return;
                    }

                    // Status & State pill
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(format!("{} • {}", self.state.label(), self.status_text))
                                .size(12.0)
                                .color(egui::Color32::from_gray(220)),
                        );
                    });

                    if !self.pip_compact {
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Snap:").size(11.0).color(egui::Color32::GRAY));
                            if ui.small_button("Left").clicked() { self.snap_to(ctx, "left"); }
                            if ui.small_button("Center").clicked() { self.snap_to(ctx, "center"); }
                            if ui.small_button("Right").clicked() { self.snap_to(ctx, "right"); }
                        });

                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            for (st, name) in [
                                (MascotState::Idle, "Idle"),
                                (MascotState::Walk, "Walk"),
                                (MascotState::Thinking, "Think"),
                                (MascotState::Wave, "Wave"),
                                (MascotState::Happy, "Happy"),
                            ] {
                                if ui.selectable_label(self.state == st, name).clicked() {
                                    self.state = st;
                                }
                            }
                        });

                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            let resp = ui.add(
                                egui::TextEdit::singleline(&mut self.prompt)
                                    .hint_text("Ask ClaudeSky to do a task...")
                                    .desired_width(ui.available_width() - 52.0),
                            );
                            let send = ui.button("Run").clicked()
                                || (resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                            if send && !self.prompt.trim().is_empty() {
                                self.status_text = format!("Working on: {}", self.prompt.trim());
                                self.state = MascotState::Thinking;
                                self.prompt.clear();
                            }
                        });
                    }
                });
            });
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([340.0, 220.0])
            .with_always_on_top()
            .with_transparent(true)
            .with_decorations(false),
        ..Default::default()
    };

    eframe::run_native(
        "ClaudeSky",
        options,
        Box::new(|_cc| Ok(Box::new(ClaudeSkyApp::default()))),
    )
}
