mod agent;
mod commands;
mod guard;
mod overlay;

use agent::{run_agent_loop, ActionExecutor, AgentBackend, ScreenFrame};
use base64::Engine as _;
use eframe::egui;
use enigo::{Button, Coordinate, Direction, Enigo, Key, Keyboard, Mouse, Settings};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Cursor;
use std::sync::mpsc::{self, Receiver};
use std::thread;

#[derive(Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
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

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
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
            AiProvider::GoogleAIStudio => &["gemini-2.0-flash", "gemini-2.5-flash", "gemini-2.5-pro"],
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
    glow_overlay: overlay::GlowOverlay,
    prompt: String,
    status_text: String,
    pip_compact: bool,
    show_settings: bool,
    time: f32,
    yaw: f32,
    pitch: f32,
    bg_opacity: u8,
    always_on_top: bool,
    voice_active: bool,
    voice_paused: bool,
    // AI Provider Config
    provider: AiProvider,
    api_endpoint: String,
    api_key: String,
    show_api_key: bool,
    selected_model: String,
    fetched_models: Vec<String>,
    models_rx: Option<Receiver<Result<Vec<String>, String>>>,
    model_fetch_status: String,
    task_rx: Option<Receiver<Result<String, String>>>,
    voice_rx: Option<Receiver<Result<String, String>>>,
}

#[derive(Serialize, Deserialize)]
struct SkyConfig {
    provider: AiProvider,
    api_endpoint: String,
    api_key: String,
    selected_model: String,
    bg_opacity: u8,
    always_on_top: bool,
}

impl Default for SkyConfig {
    fn default() -> Self {
        Self {
            provider: AiProvider::Anthropic,
            api_endpoint: AiProvider::Anthropic.default_endpoint().to_string(),
            api_key: String::new(),
            selected_model: AiProvider::Anthropic.models()[0].to_string(),
            bg_opacity: 240,
            always_on_top: true,
        }
    }
}

fn load_config() -> SkyConfig {
    fs::read_to_string("config.json")
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_config(app: &ClaudeSkyApp) {
    let cfg = SkyConfig {
        provider: app.provider,
        api_endpoint: app.api_endpoint.clone(),
        api_key: app.api_key.clone(),
        selected_model: app.selected_model.clone(),
        bg_opacity: app.bg_opacity,
        always_on_top: app.always_on_top,
    };
    if let Ok(json) = serde_json::to_string_pretty(&cfg) {
        let _ = fs::write("config.json", json);
    }
}

impl Default for ClaudeSkyApp {
    fn default() -> Self {
        let cfg = load_config();
        let default_models: Vec<String> = cfg.provider.models().iter().map(|s| s.to_string()).collect();
        Self {
            state: MascotState::Idle,
            glow_overlay: overlay::GlowOverlay::new(),
            prompt: String::new(),
            status_text: "Ready".to_string(),
            pip_compact: false,
            show_settings: false,
            time: 0.0,
            yaw: 0.35,
            pitch: 0.20,
            bg_opacity: cfg.bg_opacity,
            always_on_top: cfg.always_on_top,
            voice_active: false,
            voice_paused: false,
            provider: cfg.provider,
            api_endpoint: cfg.api_endpoint,
            api_key: cfg.api_key,
            show_api_key: false,
            selected_model: cfg.selected_model,
            fetched_models: default_models,
            models_rx: None,
            model_fetch_status: String::new(),
            task_rx: None,
            voice_rx: None,
        }
    }
}

impl ClaudeSkyApp {
    fn start_agent_task(&mut self, task: String) {
        let provider = self.provider;
        let endpoint = self.api_endpoint.clone();
        let api_key = self.api_key.clone();
        let model = self.selected_model.clone();
        let (tx, rx) = mpsc::channel();
        self.task_rx = Some(rx);
        self.state = MascotState::Thinking;
        self.status_text = format!("Capturing screen & thinking...");

        thread::spawn(move || {
            let res = execute_screen_agent(provider, &endpoint, &api_key, &model, &task);
            let _ = tx.send(res);
        });
    }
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
        if self.state == MascotState::Thinking {
            self.glow_overlay.start();
            ctx.request_repaint();
        } else {
            self.glow_overlay.stop();
        }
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
        if let Some(rx) = &self.voice_rx {
            if let Ok(res) = rx.try_recv() {
                self.voice_rx = None;
                if self.voice_active && !self.voice_paused {
                    match res {
                        Ok(txt) if !txt.trim().is_empty() => {
                            self.voice_active = false;
                            self.start_agent_task(txt.trim().to_string());
                        }
                        Ok(_) => {
                            self.voice_active = false;
                            self.state = MascotState::Idle;
                            self.status_text = "No speech detected".to_string();
                        }
                        Err(e) => {
                            self.voice_active = false;
                            self.state = MascotState::Idle;
                            self.status_text = format!("Voice error: {e}");
                        }
                    }
                }
            }
        }
        if let Some(rx) = &self.task_rx {
            if let Ok(res) = rx.try_recv() {
                match res {
                    Ok(msg) => {
                        self.state = if msg.starts_with("Done:") {
                            MascotState::Happy
                        } else {
                            MascotState::Idle
                        };
                        self.status_text = msg;
                    }
                    Err(e) => {
                        self.status_text = format!("Error: {}", e);
                        self.state = MascotState::Idle;
                    }
                }
                self.task_rx = None;
            }
        }
        ctx.request_repaint();

        let mut style = (*ctx.style()).clone();
        style.spacing.item_spacing = egui::vec2(8.0, 10.0);
        style.spacing.button_padding = egui::vec2(10.0, 5.0);
        style.visuals.widgets.inactive.rounding = egui::Rounding::same(10.0);
        style.visuals.widgets.hovered.rounding = egui::Rounding::same(10.0);
        style.visuals.widgets.active.rounding = egui::Rounding::same(10.0);
        style.visuals.widgets.inactive.weak_bg_fill = egui::Color32::from_rgba_unmultiplied(255, 255, 255, 16);
        style.visuals.widgets.hovered.weak_bg_fill = egui::Color32::from_rgba_unmultiplied(255, 255, 255, 32);
        style.visuals.selection.bg_fill = egui::Color32::from_rgba_unmultiplied(255, 138, 76, 190);
        ctx.set_style(style);

        let border_stroke = if self.task_rx.is_some() {
            egui::Stroke::new(2.0_f32, egui::Color32::from_rgb(10, 132, 255))
        } else {
            egui::Stroke::new(1.0_f32, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 90))
        };

        let panel_frame = egui::Frame::none()
            .fill(egui::Color32::from_rgba_unmultiplied(28, 30, 34, self.bg_opacity))
            .rounding(egui::Rounding::same(22.0))
            .stroke(border_stroke)
            .inner_margin(egui::Margin::symmetric(20.0, 16.0));

        egui::CentralPanel::default()
            .frame(egui::Frame::none().inner_margin(egui::Margin::same(4.0)))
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
                        save_config(self);
                        return;
                    }

                    // 3D Mascot Viewport (drag to orbit)
                    let (rect, resp) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 130.0),
                        egui::Sense::drag(),
                    );
                    if resp.dragged() {
                        let delta = resp.drag_delta();
                        self.yaw += delta.x * 0.012;
                        self.pitch = (self.pitch + delta.y * 0.012).clamp(-0.6, 0.8);
                    }
                    draw_3d_claude_mascot(ui.painter(), rect, self.time, self.state, self.yaw, self.pitch, 44.0);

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

                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            let resp = ui.add(
                                egui::TextEdit::singleline(&mut self.prompt)
                                    .hint_text("Ask ClaudeSky to do a task...")
                                    .desired_width(ui.available_width() - 98.0),
                            );
                            if !self.voice_active {
                                if ui.button("Voice").clicked() {
                                    self.voice_active = true;
                                    self.voice_paused = false;
                                    self.state = MascotState::Thinking;
                                    self.status_text = "Listening (speak now)...".to_string();
                                    let (tx, rx) = mpsc::channel();
                                    self.voice_rx = Some(rx);
                                    thread::spawn(move || {
                                        let ps = "Add-Type -AssemblyName System.Speech; $r = New-Object System.Speech.Recognition.SpeechRecognitionEngine; $r.LoadGrammar((New-Object System.Speech.Recognition.DictationGrammar)); $r.SetInputToDefaultAudioDevice(); $res = $r.Recognize([TimeSpan]::FromSeconds(8)); if ($res) { Write-Output $res.Text }";
                                        let out = std::process::Command::new("powershell").args(["-NoProfile", "-Command", ps]).output();
                                        let msg = match out {
                                            Ok(o) => {
                                                let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
                                                let err = String::from_utf8_lossy(&o.stderr).trim().to_string();
                                                if s.is_empty() && !err.is_empty() { Err(err) } else { Ok(s) }
                                            }
                                            Err(e) => Err(e.to_string()),
                                        };
                                        let _ = tx.send(msg);
                                    });
                                }
                            } else {
                                let p_lbl = if self.voice_paused { "Resume" } else { "Pause" };
                                if ui.button(p_lbl).clicked() {
                                    self.voice_paused = !self.voice_paused;
                                    self.status_text = if self.voice_paused { "Voice Paused".to_string() } else { "Listening (Voice)...".to_string() };
                                }
                                if ui.button("Stop").clicked() {
                                    self.voice_active = false;
                                    self.voice_paused = false;
                                    self.state = MascotState::Idle;
                                    self.status_text = "Ready".to_string();
                                }
                            }
                            let send = ui.button("Run").clicked()
                                || (resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                            if send && !self.prompt.trim().is_empty() {
                                let task = self.prompt.trim().to_string();
                                self.prompt.clear();
                                self.start_agent_task(task);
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

#[derive(Clone, Copy)]
struct Vec3 { x: f32, y: f32, z: f32 }
impl Vec3 {
    fn new(x: f32, y: f32, z: f32) -> Self { Self { x, y, z } }
    fn add(self, o: Self) -> Self { Self::new(self.x + o.x, self.y + o.y, self.z + o.z) }
    fn sub(self, o: Self) -> Self { Self::new(self.x - o.x, self.y - o.y, self.z - o.z) }
    fn dot(self, o: Self) -> f32 { self.x * o.x + self.y * o.y + self.z * o.z }
    fn cross(self, o: Self) -> Self { Self::new(self.y * o.z - self.z * o.y, self.z * o.x - self.x * o.z, self.x * o.y - self.y * o.x) }
    fn norm(self) -> Self { let l = (self.x * self.x + self.y * self.y + self.z * self.z).sqrt().max(1e-6); Self::new(self.x / l, self.y / l, self.z / l) }
    fn rot_y(self, a: f32) -> Self { let (s, c) = a.sin_cos(); Self::new(self.x * c + self.z * s, self.y, -self.x * s + self.z * c) }
    fn rot_x(self, a: f32) -> Self { let (s, c) = a.sin_cos(); Self::new(self.x, self.y * c - self.z * s, self.y * s + self.z * c) }
}

fn push_box(faces: &mut Vec<(f32, [egui::Pos2; 4], egui::Color32)>, center: Vec3, half: Vec3, base_color: [u8; 3], yaw: f32, pitch: f32, screen_center: egui::Pos2, scale: f32, layer_bias: f32) {
    let verts = [
        Vec3::new(-half.x, -half.y, -half.z), Vec3::new(half.x, -half.y, -half.z),
        Vec3::new(half.x, half.y, -half.z), Vec3::new(-half.x, half.y, -half.z),
        Vec3::new(-half.x, -half.y, half.z), Vec3::new(half.x, -half.y, half.z),
        Vec3::new(half.x, half.y, half.z), Vec3::new(-half.x, half.y, half.z),
    ];
    let quads = [[0,1,2,3],[5,4,7,6],[4,0,3,7],[1,5,6,2],[3,2,6,7],[4,5,1,0]];
    let light_dir = Vec3::new(0.45, 0.75, 0.55).norm();
    let transformed: Vec<Vec3> = verts.iter().map(|v| v.add(center).rot_y(yaw).rot_x(pitch)).collect();
    for q in quads {
        let (v0, v1, v2, v3) = (transformed[q[0]], transformed[q[1]], transformed[q[2]], transformed[q[3]]);
        let normal = v1.sub(v0).cross(v2.sub(v0)).norm();
        if normal.z >= 0.0 { continue; }
        let shade = 0.42 + 0.58 * normal.dot(light_dir).max(0.0);
        let col = egui::Color32::from_rgb((base_color[0] as f32 * shade).min(255.0) as u8, (base_color[1] as f32 * shade).min(255.0) as u8, (base_color[2] as f32 * shade).min(255.0) as u8);
        let depth = (v0.z + v1.z + v2.z + v3.z) * 0.25 + layer_bias;
        let proj = |v: Vec3| { let p = 4.2 / (4.2 - v.z); egui::pos2(screen_center.x + v.x * scale * p, screen_center.y - v.y * scale * p) };
        faces.push((depth, [proj(v0), proj(v1), proj(v2), proj(v3)], col));
    }
}

fn draw_3d_claude_mascot(painter: &egui::Painter, rect: egui::Rect, t: f32, state: MascotState, yaw: f32, pitch: f32, scale: f32) {
    let center = rect.center();
    let (bob_y, anim_yaw, leg_phase, eye_sy) = match state {
        MascotState::Idle => ((t * 2.5).sin() * 0.04, 0.0, 0.0, if (t % 4.0) > 3.85 { 0.15 } else { 1.0 }),
        MascotState::Walk => ((t * 8.0).sin().abs() * 0.07, (t * 8.0).sin() * 0.08, (t * 8.0).sin(), 1.0),
        MascotState::Thinking => ((t * 3.0).sin() * 0.03, -0.18, 0.0, 0.85),
        MascotState::Wave => ((t * 4.0).sin() * 0.04, -0.12, 0.0, 1.0),
        MascotState::Happy => ((t * 10.0).sin().abs() * 0.14, (t * 5.0).sin() * 0.25, (t * 10.0).sin(), 0.55),
    };
    let y_ang = yaw + anim_yaw;
    let orange = [245, 112, 36];
    let eye_col = [26, 26, 30];
    let mut faces = Vec::new();
    for &lz in &[-0.24_f32, 0.24_f32] {
        for (ix, &lx) in [-0.62_f32, -0.21_f32, 0.21_f32, 0.62_f32].iter().enumerate() {
            let step = if (ix + if lz > 0.0 { 1 } else { 0 }) % 2 == 0 { leg_phase * 0.12 } else { -leg_phase * 0.12 };
            push_box(&mut faces, Vec3::new(lx, -0.68 + step.max(0.0), lz), Vec3::new(0.11, 0.22, 0.11), orange, y_ang, pitch, center, scale, -1.0);
        }
    }
    push_box(&mut faces, Vec3::new(0.0, bob_y, 0.0), Vec3::new(0.90, 0.56, 0.46), orange, y_ang, pitch, center, scale, 0.0);
    let wave_y = if state == MascotState::Wave { (t * 10.0).sin() * 0.16 + 0.12 } else { 0.0 };
    push_box(&mut faces, Vec3::new(-1.02, bob_y - 0.04, 0.0), Vec3::new(0.14, 0.20, 0.18), orange, y_ang, pitch, center, scale, 0.5);
    push_box(&mut faces, Vec3::new(1.02, bob_y - 0.04 + wave_y, 0.0), Vec3::new(0.14, 0.20, 0.18), orange, y_ang, pitch, center, scale, 0.5);
    for &ex in &[-0.42_f32, 0.42_f32] {
        push_box(&mut faces, Vec3::new(ex, bob_y + 0.06, 0.51), Vec3::new(0.07, 0.13 * eye_sy, 0.05), eye_col, y_ang, pitch, center, scale, 2.0);
    }
    faces.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    for (_d, pts, col) in faces {
        painter.add(egui::Shape::convex_polygon(pts.to_vec(), col, egui::Stroke::NONE));
    }
}

struct LiveBackend<'a> {
    provider: AiProvider,
    endpoint: &'a str,
    api_key: &'a str,
    model: &'a str,
}

impl<'a> AgentBackend for LiveBackend<'a> {
    fn capture_screen(&self) -> Result<ScreenFrame, String> {
        let screens = screenshots::Screen::all().map_err(|e| format!("Screen capture failed: {e}"))?;
        let screen = screens.first().ok_or("No screen found")?;
        let img = screen.capture().map_err(|e| format!("Capture error: {e}"))?;
        let (w, h) = (img.width(), img.height());
        let mut png_bytes = Vec::new();
        let rgba = image::RgbaImage::from_raw(w, h, img.into_raw())
            .ok_or("Failed to build image buffer")?;
        image::DynamicImage::ImageRgba8(rgba)
            .write_to(&mut Cursor::new(&mut png_bytes), image::ImageFormat::Png)
            .map_err(|e| format!("PNG encode error: {e}"))?;
        let base64_png = base64::engine::general_purpose::STANDARD.encode(&png_bytes);
        Ok(ScreenFrame {
            width: w,
            height: h,
            base64_png,
        })
    }

    fn next_action(&mut self, sys: &str, user_prompt: &str, frame: &ScreenFrame) -> Result<String, String> {
        let b64 = &frame.base64_png;
        if self.provider == AiProvider::Anthropic {
            let payload = serde_json::json!({
                "model": self.model,
                "max_tokens": 300,
                "system": sys,
                "messages": [{
                    "role": "user",
                    "content": [
                        { "type": "image", "source": { "type": "base64", "media_type": "image/png", "data": b64 } },
                        { "type": "text", "text": user_prompt }
                    ]
                }]
            });
            let resp = ureq::post(self.endpoint)
                .set("x-api-key", self.api_key)
                .set("anthropic-version", "2023-06-01")
                .set("Content-Type", "application/json")
                .send_string(&payload.to_string())
                .map_err(|e| e.to_string())?
                .into_string()
                .map_err(|e| e.to_string())?;
            let v: serde_json::Value = serde_json::from_str(&resp).map_err(|e| e.to_string())?;
            Ok(v["content"][0]["text"].as_str().unwrap_or("").to_string())
        } else if self.provider == AiProvider::GoogleAIStudio {
            let url = format!("https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent", self.model);
            let payload = serde_json::json!({
                "systemInstruction": { "parts": [{ "text": sys }] },
                "generationConfig": { "responseMimeType": "application/json" },
                "contents": [{
                    "parts": [
                        { "inline_data": { "mime_type": "image/png", "data": b64 } },
                        { "text": user_prompt }
                    ]
                }]
            });
            let resp = ureq::post(&url)
                .set("x-goog-api-key", self.api_key)
                .set("Content-Type", "application/json")
                .send_string(&payload.to_string())
                .map_err(|e| e.to_string())?
                .into_string()
                .map_err(|e| e.to_string())?;
            let v: serde_json::Value = serde_json::from_str(&resp).map_err(|e| e.to_string())?;
            Ok(v["candidates"][0]["content"]["parts"][0]["text"].as_str().unwrap_or("").to_string())
        } else {
            let payload = serde_json::json!({
                "model": self.model,
                "max_tokens": 300,
                "messages": [
                    { "role": "system", "content": sys },
                    {
                        "role": "user",
                        "content": [
                            { "type": "text", "text": user_prompt },
                            { "type": "image_url", "image_url": { "url": format!("data:image/png;base64,{b64}") } }
                        ]
                    }
                ]
            });
            let mut req = ureq::post(self.endpoint).set("Content-Type", "application/json");
            if !self.api_key.is_empty() {
                req = req.set("Authorization", &format!("Bearer {}", self.api_key));
            }
            let resp = req.send_string(&payload.to_string()).map_err(|e| e.to_string())?.into_string().map_err(|e| e.to_string())?;
            let v: serde_json::Value = serde_json::from_str(&resp).map_err(|e| e.to_string())?;
            Ok(v["choices"][0]["message"]["content"].as_str().unwrap_or("").to_string())
        }
    }
}

struct EnigoExecutor;

impl EnigoExecutor {
    fn glide_mouse(enigo: &mut Enigo, tx: i32, ty: i32) {
        if let Ok((sx, sy)) = enigo.location() {
            for step in 1..=15 {
                let t = step as f32 / 15.0;
                let cx = sx + ((tx - sx) as f32 * t) as i32;
                let cy = sy + ((ty - sy) as f32 * t) as i32;
                let _ = enigo.move_mouse(cx, cy, Coordinate::Abs);
                std::thread::sleep(std::time::Duration::from_millis(12));
            }
        } else {
            let _ = enigo.move_mouse(tx, ty, Coordinate::Abs);
        }
    }
}

impl ActionExecutor for EnigoExecutor {
    fn execute(&mut self, action: &commands::DesktopAction) -> Result<String, String> {
        let mut enigo = Enigo::new(&Settings::default()).map_err(|err| format!("Enigo error: {err:?}"))?;
        match action {
            commands::DesktopAction::OpenUrl { url } => {
                let _ = std::process::Command::new("cmd").args(["/C", "start", "", url]).spawn();
                std::thread::sleep(std::time::Duration::from_millis(600));
                Ok(format!("Opened {url}"))
            }
            commands::DesktopAction::Open { app } => {
                let resolved = commands::resolve_app_alias(app);
                let _ = std::process::Command::new("cmd").args(["/C", "start", "", resolved]).spawn();
                std::thread::sleep(std::time::Duration::from_millis(1200));
                if resolved.eq_ignore_ascii_case("notepad.exe") {
                    let _ = std::process::Command::new("powershell")
                        .args(["-NoProfile", "-Command", "(New-Object -ComObject WScript.Shell).AppActivate('Notepad')"])
                        .output();
                    std::thread::sleep(std::time::Duration::from_millis(200));
                }
                Ok(format!("Opened {resolved}"))
            }
            commands::DesktopAction::Click { x, y } => {
                Self::glide_mouse(&mut enigo, *x, *y);
                let _ = enigo.button(Button::Left, Direction::Click);
                Ok(format!("Clicked ({x}, {y})"))
            }
            commands::DesktopAction::DoubleClick { x, y } => {
                Self::glide_mouse(&mut enigo, *x, *y);
                let _ = enigo.button(Button::Left, Direction::Click);
                let _ = enigo.button(Button::Left, Direction::Click);
                Ok(format!("Double-clicked ({x}, {y})"))
            }
            commands::DesktopAction::RightClick { x, y } => {
                Self::glide_mouse(&mut enigo, *x, *y);
                let _ = enigo.button(Button::Right, Direction::Click);
                Ok(format!("Right-clicked ({x}, {y})"))
            }
            commands::DesktopAction::Scroll { dy } => {
                let _ = enigo.scroll(*dy, enigo::Axis::Vertical);
                Ok(format!("Scrolled ({dy})"))
            }
            commands::DesktopAction::Type { text } => {
                std::thread::sleep(std::time::Duration::from_millis(100));
                let escaped = text.replace('\'', "''");
                let _ = std::process::Command::new("powershell")
                    .args(["-NoProfile", "-Command", &format!("Set-Clipboard -Value '{escaped}'")])
                    .output();
                let _ = enigo.key(Key::Control, Direction::Press);
                let _ = enigo.key(Key::Unicode('v'), Direction::Click);
                let _ = enigo.key(Key::Control, Direction::Release);
                std::thread::sleep(std::time::Duration::from_millis(80));
                Ok(format!("Typed: {text}"))
            }
            commands::DesktopAction::Press { key } => {
                std::thread::sleep(std::time::Duration::from_millis(50));
                match key.trim().to_ascii_lowercase().as_str() {
                    "enter" | "return" => { let _ = enigo.key(Key::Return, Direction::Click); }
                    "tab" => { let _ = enigo.key(Key::Tab, Direction::Click); }
                    "escape" | "esc" => { let _ = enigo.key(Key::Escape, Direction::Click); }
                    "backspace" => { let _ = enigo.key(Key::Backspace, Direction::Click); }
                    "space" => { let _ = enigo.key(Key::Space, Direction::Click); }
                    "ctrl+s" => {
                        let _ = enigo.key(Key::Control, Direction::Press);
                        let _ = enigo.key(Key::Unicode('s'), Direction::Click);
                        let _ = enigo.key(Key::Control, Direction::Release);
                    }
                    "alt+y" => {
                        let _ = enigo.key(Key::Alt, Direction::Press);
                        let _ = enigo.key(Key::Unicode('y'), Direction::Click);
                        let _ = enigo.key(Key::Alt, Direction::Release);
                    }
                    "left" => { let _ = enigo.key(Key::LeftArrow, Direction::Click); }
                    "right" => { let _ = enigo.key(Key::RightArrow, Direction::Click); }
                    _ => {}
                }
                Ok(format!("Pressed {key}"))
            }
            commands::DesktopAction::Wait { ms } => {
                std::thread::sleep(std::time::Duration::from_millis(*ms));
                Ok(format!("Waited {ms}ms"))
            }
            commands::DesktopAction::Done { message } => Ok(message.clone()),
        }
    }
}

fn execute_screen_agent(
    provider: AiProvider,
    endpoint: &str,
    api_key: &str,
    model: &str,
    task: &str,
) -> Result<String, String> {
    let mut backend = LiveBackend {
        provider,
        endpoint,
        api_key,
        model,
    };
    let mut executor = EnigoExecutor;
    run_agent_loop(task, &mut backend, &mut executor, 20)
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([360.0, 420.0])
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

#[cfg(test)]
mod e2e_tests {
    use super::*;

    #[test]
    #[ignore]
    fn live_google_ai_studio_notepad_and_youtube() {
        if std::env::var("GEMINI_API_KEY").is_err() {
            if let Ok(contents) = std::fs::read_to_string(".env") {
                for line in contents.lines() {
                    if let Some((k, v)) = line.split_once('=') {
                        if k.trim() == "GEMINI_API_KEY" {
                            std::env::set_var("GEMINI_API_KEY", v.trim());
                        }
                    }
                }
            }
        }
        let key = std::env::var("GEMINI_API_KEY").expect("GEMINI_API_KEY must be set in env or .env");
        let model = "gemini-3.1-flash-lite-preview";
        let endpoint = AiProvider::GoogleAIStudio.default_endpoint();

        println!("=== Test 1: Open Notepad & write Shakespeare poem ===");
        let res1 = execute_screen_agent(
            AiProvider::GoogleAIStudio,
            endpoint,
            &key,
            model,
            "Open Notepad, type a short 2-line Shakespeare poem, press ctrl+s, type D:\\claudesky\\shakespeare_test.txt, and press enter to save, then finish.",
        );
        println!("Result 1: {:?}", res1);
        assert!(res1.is_ok(), "Test 1 failed: {:?}", res1);
    }
}
