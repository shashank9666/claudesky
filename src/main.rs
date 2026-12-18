use eframe::egui;
use std::sync::mpsc::{self, Receiver};
use std::thread;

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

#[derive(Clone, Copy, PartialEq, Eq)]
enum AiProvider {
    Anthropic,
    OpenAI,
    GoogleAIStudio,
    OpenRouter,
    NvidiaNIM,
    Groq,
    TogetherAI,
    DeepSeek,
    Mistral,
    Ollama,
    LMStudio,
    Custom,
}

impl AiProvider {
    fn all() -> &'static [AiProvider] {
        &[
            AiProvider::Anthropic,
            AiProvider::OpenAI,
            AiProvider::GoogleAIStudio,
            AiProvider::OpenRouter,
            AiProvider::NvidiaNIM,
            AiProvider::Groq,
            AiProvider::TogetherAI,
            AiProvider::DeepSeek,
            AiProvider::Mistral,
            AiProvider::Ollama,
            AiProvider::LMStudio,
            AiProvider::Custom,
        ]
    }

    fn name(self) -> &'static str {
        match self {
            AiProvider::Anthropic => "Anthropic",
            AiProvider::OpenAI => "OpenAI",
            AiProvider::GoogleAIStudio => "Google AI Studio",
            AiProvider::OpenRouter => "OpenRouter",
            AiProvider::NvidiaNIM => "NVIDIA NIM",
            AiProvider::Groq => "Groq",
            AiProvider::TogetherAI => "Together AI",
            AiProvider::DeepSeek => "DeepSeek",
            AiProvider::Mistral => "Mistral",
            AiProvider::Ollama => "Ollama (Local)",
            AiProvider::LMStudio => "LM Studio (Local)",
            AiProvider::Custom => "Custom Provider",
        }
    }

    fn default_endpoint(self) -> &'static str {
        match self {
            AiProvider::Anthropic => "https://api.anthropic.com/v1/messages",
            AiProvider::OpenAI => "https://api.openai.com/v1/chat/completions",
            AiProvider::GoogleAIStudio => "https://generativelanguage.googleapis.com/v1beta/openai/chat/completions",
            AiProvider::OpenRouter => "https://openrouter.ai/api/v1/chat/completions",
            AiProvider::NvidiaNIM => "https://integrate.api.nvidia.com/v1/chat/completions",
            AiProvider::Groq => "https://api.groq.com/openai/v1/chat/completions",
            AiProvider::TogetherAI => "https://api.together.xyz/v1/chat/completions",
            AiProvider::DeepSeek => "https://api.deepseek.com/v1/chat/completions",
            AiProvider::Mistral => "https://api.mistral.ai/v1/chat/completions",
            AiProvider::Ollama => "http://localhost:11434/v1/chat/completions",
            AiProvider::LMStudio => "http://localhost:1234/v1/chat/completions",
            AiProvider::Custom => "https://your-endpoint.example.com/v1/chat/completions",
        }
    }

    fn models(self) -> &'static [&'static str] {
        match self {
            AiProvider::Anthropic => &["claude-sonnet-4-20250514", "claude-3-7-sonnet-20250219", "claude-3-5-haiku-20241022"],
            AiProvider::OpenAI => &["gpt-4o", "gpt-4o-mini", "o3-mini"],
            AiProvider::GoogleAIStudio => &["gemini-2.5-pro", "gemini-2.5-flash", "gemini-2.0-flash"],
            AiProvider::OpenRouter => &["anthropic/claude-sonnet-4", "openai/gpt-4o", "google/gemini-2.5-pro", "deepseek/deepseek-r1"],
            AiProvider::NvidiaNIM => &["meta/llama-3.3-70b-instruct", "deepseek-ai/deepseek-r1", "nvidia/llama-3.1-nemotron-70b-instruct"],
            AiProvider::Groq => &["llama-3.3-70b-versatile", "mixtral-8x7b-32768", "gemma2-9b-it"],
            AiProvider::TogetherAI => &["meta-llama/Llama-3.3-70B-Instruct-Turbo", "Qwen/Qwen2.5-Coder-32B-Instruct"],
            AiProvider::DeepSeek => &["deepseek-chat", "deepseek-reasoner"],
            AiProvider::Mistral => &["mistral-large-latest", "codestral-latest"],
            AiProvider::Ollama => &["llama3.2", "qwen2.5-coder", "deepseek-r1"],
            AiProvider::LMStudio => &["local-model"],
            AiProvider::Custom => &[],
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
    // AI Provider Config
    provider: AiProvider,
    api_endpoint: String,
    api_key: String,
    show_api_key: bool,
    selected_model: String,
    fetched_models: Vec<String>,
    models_rx: Option<Receiver<Result<Vec<String>, String>>>,
    model_fetch_status: String,
}

impl Default for ClaudeSkyApp {
    fn default() -> Self {
        let default_models: Vec<String> = AiProvider::Anthropic.models().iter().map(|s| s.to_string()).collect();
        Self {
            state: MascotState::Idle,
            prompt: String::new(),
            status_text: "Ready".to_string(),
            pip_compact: false,
            show_settings: false,
            time: 0.0,
            bg_opacity: 235,
            always_on_top: true,
            provider: AiProvider::Anthropic,
            api_endpoint: AiProvider::Anthropic.default_endpoint().to_string(),
            api_key: String::new(),
            show_api_key: false,
            selected_model: default_models[0].clone(),
            fetched_models: default_models,
            models_rx: None,
            model_fetch_status: String::new(),
        }
    }
}

impl ClaudeSkyApp {
    fn start_fetch_models(&mut self) {
        let provider = self.provider;
        let endpoint = self.api_endpoint.clone();
        let api_key = self.api_key.clone();
        let (tx, rx) = mpsc::channel();
        self.models_rx = Some(rx);
        self.model_fetch_status = "Fetching models...".to_string();

        thread::spawn(move || {
            let res = fetch_provider_models(provider, &endpoint, &api_key);
            let _ = tx.send(res);
        });
    }
    fn snap_to(&self, ctx: &egui::Context, pos_mode: &str) {
        let monitor = ctx.input(|i| i.viewport().monitor_size).unwrap_or(egui::vec2(1920.0, 1080.0));
        let win_size = ctx.input(|i| i.viewport().outer_rect.map(|r| r.size())).unwrap_or(egui::vec2(360.0, 320.0));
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
        if let Some(rx) = &self.models_rx {
            if let Ok(res) = rx.try_recv() {
                match res {
                    Ok(models) if !models.is_empty() => {
                        self.model_fetch_status = format!("Loaded {} models", models.len());
                        self.fetched_models = models;
                        if !self.fetched_models.contains(&self.selected_model) {
                            self.selected_model = self.fetched_models[0].clone();
                        }
                    }
                    Ok(_) => self.model_fetch_status = "No models returned".to_string(),
                    Err(e) => self.model_fetch_status = format!("Fetch error: {}", e),
                }
                self.models_rx = None;
            }
        }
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

                    ui.add_space(6.0);

                    if self.show_settings {
                        egui::ScrollArea::vertical().show(ui, |ui| {
                            ui.label(egui::RichText::new("AI Provider & Model").strong().size(13.0));
                            ui.separator();

                            // Provider selector
                            ui.horizontal(|ui| {
                                ui.label("Provider:");
                                egui::ComboBox::from_id_salt("provider_combo")
                                    .selected_text(self.provider.name())
                                    .show_ui(ui, |ui| {
                                        for &p in AiProvider::all() {
                                            if ui.selectable_value(&mut self.provider, p, p.name()).changed() {
                                                self.api_endpoint = p.default_endpoint().to_string();
                                                self.fetched_models = p.models().iter().map(|s| s.to_string()).collect();
                                                self.model_fetch_status.clear();
                                                if let Some(first) = self.fetched_models.first() {
                                                    self.selected_model = first.clone();
                                                } else {
                                                    self.selected_model = "custom-model".to_string();
                                                }
                                            }
                                        }
                                    });
                            });

                            // Model selector + Fetch live models
                            ui.horizontal(|ui| {
                                ui.label("Model:");
                                if self.provider == AiProvider::Custom && self.fetched_models.is_empty() {
                                    ui.add(egui::TextEdit::singleline(&mut self.selected_model).desired_width(ui.available_width() - 55.0));
                                } else {
                                    egui::ComboBox::from_id_salt("model_combo")
                                        .selected_text(&self.selected_model)
                                        .width(ui.available_width() - 105.0)
                                        .show_ui(ui, |ui| {
                                            for m in &self.fetched_models {
                                                ui.selectable_value(&mut self.selected_model, m.clone(), m);
                                            }
                                        });
                                }
                                if ui.small_button("Fetch").clicked() {
                                    self.start_fetch_models();
                                }
                            });
                            if !self.model_fetch_status.is_empty() {
                                ui.label(egui::RichText::new(&self.model_fetch_status).size(10.5).color(egui::Color32::from_rgb(160, 210, 160)));
                            }

                            // Custom / Endpoint URL
                            ui.label(egui::RichText::new("Endpoint URL:").size(11.0).color(egui::Color32::GRAY));
                            ui.add(egui::TextEdit::singleline(&mut self.api_endpoint).desired_width(ui.available_width()));

                            // API Key
                            ui.label(egui::RichText::new("API Key:").size(11.0).color(egui::Color32::GRAY));
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.api_key)
                                        .password(!self.show_api_key)
                                        .hint_text("sk-...")
                                        .desired_width(ui.available_width() - 48.0),
                                );
                                let lbl = if self.show_api_key { "Hide" } else { "Show" };
                                if ui.small_button(lbl).clicked() {
                                    self.show_api_key = !self.show_api_key;
                                }
                            });

                            ui.add_space(6.0);
                            ui.label(egui::RichText::new("Window").strong().size(13.0));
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
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new("Snap:").size(11.0).color(egui::Color32::GRAY));
                                if ui.small_button("Left").clicked() { self.snap_to(ctx, "left"); }
                                if ui.small_button("Center").clicked() { self.snap_to(ctx, "center"); }
                                if ui.small_button("Right").clicked() { self.snap_to(ctx, "right"); }
                            });
                        });
                        return;
                    }

                    // Status & Active Model
                    ui.label(
                        egui::RichText::new(format!("{} • {}", self.state.label(), self.status_text))
                            .size(12.0)
                            .color(egui::Color32::from_gray(225)),
                    );
                    ui.label(
                        egui::RichText::new(format!("{} / {}", self.provider.name(), self.selected_model))
                            .size(10.5)
                            .color(egui::Color32::from_gray(150)),
                    );

                    if !self.pip_compact {
                        ui.add_space(6.0);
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

fn fetch_provider_models(provider: AiProvider, endpoint: &str, api_key: &str) -> Result<Vec<String>, String> {
    let base = endpoint
        .trim_end_matches("/chat/completions")
        .trim_end_matches("/messages")
        .trim_end_matches('/');

    if provider == AiProvider::Ollama {
        let ollama_base = base.trim_end_matches("/v1");
        let url = format!("{ollama_base}/api/tags");
        let txt = ureq::get(&url).call().map_err(|e| e.to_string())?.into_string().map_err(|e| e.to_string())?;
        let resp: serde_json::Value = serde_json::from_str(&txt).map_err(|e| e.to_string())?;
        let models = resp["models"]
            .as_array()
            .map(|arr| arr.iter().filter_map(|m| m["name"].as_str().map(String::from)).collect())
            .unwrap_or_default();
        return Ok(models);
    }

    if provider == AiProvider::GoogleAIStudio {
        let url = format!("https://generativelanguage.googleapis.com/v1beta/models?key={api_key}");
        let txt = ureq::get(&url).call().map_err(|e| e.to_string())?.into_string().map_err(|e| e.to_string())?;
        let resp: serde_json::Value = serde_json::from_str(&txt).map_err(|e| e.to_string())?;
        let models = resp["models"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|m| m["name"].as_str().map(|s| s.trim_start_matches("models/").to_string()))
                    .collect()
            })
            .unwrap_or_default();
        return Ok(models);
    }

    let url = format!("{base}/models");
    let mut req = ureq::get(&url);
    if !api_key.is_empty() {
        if provider == AiProvider::Anthropic {
            req = req.set("x-api-key", api_key).set("anthropic-version", "2023-06-01");
        } else {
            req = req.set("Authorization", &format!("Bearer {api_key}"));
        }
    }
    let txt = req.call().map_err(|e| e.to_string())?.into_string().map_err(|e| e.to_string())?;
    let resp: serde_json::Value = serde_json::from_str(&txt).map_err(|e| e.to_string())?;
    let mut models: Vec<String> = resp["data"]
        .as_array()
        .map(|arr| arr.iter().filter_map(|m| m["id"].as_str().map(String::from)).collect())
        .unwrap_or_default();
    models.sort();
    Ok(models)
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([360.0, 320.0])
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
