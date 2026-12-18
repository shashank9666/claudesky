use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum DesktopAction {
    Click { x: i32, y: i32 },
    DoubleClick { x: i32, y: i32 },
    RightClick { x: i32, y: i32 },
    Scroll { dy: i32 },
    Type { text: String },
    Press { key: String },
    Open { app: String },
    OpenUrl { url: String },
    Wait { ms: u64 },
    Done { message: String },
}

/// Extracts and validates the first `DesktopAction` JSON object from an LLM reply.
pub fn parse_action(reply_text: &str) -> Result<DesktopAction, String> {
    let start = reply_text
        .find('{')
        .ok_or_else(|| "No JSON object found in model reply".to_string())?;
    let mut stream = serde_json::Deserializer::from_str(&reply_text[start..]).into_iter::<DesktopAction>();
    match stream.next() {
        Some(Ok(action)) => Ok(action),
        Some(Err(e)) => Err(format!("Invalid action JSON: {e}")),
        None => Err("No JSON object found in model reply".to_string()),
    }
}

/// Resolves common app aliases (inspired by OpenSky's `app/commands.js`).
pub fn resolve_app_alias(name: &str) -> &str {
    match name.trim().to_ascii_lowercase().as_str() {
        "google chrome" | "chrome" => "chrome.exe",
        "notepad" | "notes" | "textedit" => "notepad.exe",
        "calculator" | "calc" => "calc.exe",
        "files" | "file explorer" | "explorer" => "explorer.exe",
        "settings" | "system settings" => "ms-settings:",
        "edge" | "microsoft edge" => "msedge.exe",
        _ => name.trim(),
    }
}

/// Matches simple commands locally without calling an LLM (inspired by OpenSky's `LocalCommands`).
pub struct LocalCommands;

impl LocalCommands {
    pub fn match_command(input: &str) -> Option<DesktopAction> {
        let trimmed = input.trim();
        let lower = trimmed.to_ascii_lowercase();

        if lower == "scroll down" {
            return Some(DesktopAction::Scroll { dy: -5 });
        }
        if lower == "scroll up" {
            return Some(DesktopAction::Scroll { dy: 5 });
        }
        if let Some(rest) = lower.strip_prefix("open ") {
            let target = rest.trim();
            if target.starts_with("http://") || target.starts_with("https://") {
                return Some(DesktopAction::OpenUrl {
                    url: trimmed[5..].trim().to_string(),
                });
            }
            let resolved = resolve_app_alias(target);
            if matches!(
                resolved,
                "chrome.exe" | "notepad.exe" | "calc.exe" | "explorer.exe" | "ms-settings:" | "msedge.exe"
            ) {
                return Some(DesktopAction::Open {
                    app: resolved.to_string(),
                });
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_click_action_from_markdown_wrapped_json() {
        let raw = "Sure, I will click it:\n```json\n{\"action\":\"click\",\"x\":420,\"y\":310}\n```";
        let action = parse_action(raw).unwrap();
        assert_eq!(action, DesktopAction::Click { x: 420, y: 310 });
    }

    #[test]
    fn parses_done_action() {
        let raw = r#"{"action":"done","message":"Python 3.13 is the latest."}"#;
        let action = parse_action(raw).unwrap();
        assert_eq!(
            action,
            DesktopAction::Done {
                message: "Python 3.13 is the latest.".to_string()
            }
        );
    }

    #[test]
    fn rejects_invalid_json() {
        assert!(parse_action("hello world").is_err());
        assert!(parse_action(r#"{"action":"unknown"}"#).is_err());
    }

    #[test]
    fn local_commands_match_without_llm() {
        assert_eq!(
            LocalCommands::match_command("open chrome"),
            Some(DesktopAction::Open {
                app: "chrome.exe".to_string()
            })
        );
        assert_eq!(
            LocalCommands::match_command("open https://example.com"),
            Some(DesktopAction::OpenUrl {
                url: "https://example.com".to_string()
            })
        );
        assert_eq!(
            LocalCommands::match_command("scroll down"),
            Some(DesktopAction::Scroll { dy: -5 })
        );
        assert_eq!(
            LocalCommands::match_command("summarize the latest python release"),
            None
        );
    }
}
