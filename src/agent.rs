use crate::commands::{parse_action, DesktopAction, LocalCommands};
use crate::guard::GuardState;

pub struct ScreenFrame {
    pub width: u32,
    pub height: u32,
    pub base64_png: String,
}

pub trait AgentBackend {
    fn capture_screen(&self) -> Result<ScreenFrame, String>;
    fn next_action(&mut self, system_prompt: &str, user_prompt: &str, frame: &ScreenFrame) -> Result<String, String>;
}

pub trait ActionExecutor {
    fn execute(&mut self, action: &DesktopAction) -> Result<String, String>;
}

#[cfg(windows)]
fn is_escape_pressed() -> bool {
    extern "system" {
        fn GetAsyncKeyState(vKey: i32) -> i16;
    }
    // 0x1B = VK_ESCAPE; high bit (0x8000) or least-significant bit (0x0001) indicates pressed
    unsafe { (GetAsyncKeyState(0x1B) as u16 & 0x8001) != 0 }
}

#[cfg(not(windows))]
fn is_escape_pressed() -> bool {
    false
}

/// Runs the OpenSky-style multi-step agent loop (up to `max_steps`, default 20).
/// Checks `LocalCommands` first to execute simple commands without calling an LLM.
pub fn run_agent_loop<B: AgentBackend, E: ActionExecutor>(
    task: &str,
    backend: &mut B,
    executor: &mut E,
    max_steps: usize,
) -> Result<String, String> {
    if let Some(local_action) = LocalCommands::match_command(task) {
        return executor.execute(&local_action);
    }

    let mut guard = GuardState::new(max_steps);
    let mut history: Vec<String> = Vec::new();

    for step in 0..max_steps {
        if is_escape_pressed() {
            return Err("Interrupted by user (Esc)".to_string());
        }
        let frame = backend.capture_screen()?;
        let sys = format!(
            "You are ClaudeSky, a desktop AI agent on Windows ({}x{} screen). \
             Look at the screenshot and reply with ONLY a JSON object for the next step: \
             {{\"action\":\"click\",\"x\":500,\"y\":300}} | \
             {{\"action\":\"double_click\",\"x\":500,\"y\":300}} | \
             {{\"action\":\"right_click\",\"x\":500,\"y\":300}} | \
             {{\"action\":\"scroll\",\"dy\":-5}} | \
             {{\"action\":\"type\",\"text\":\"hello\"}} | \
             {{\"action\":\"press\",\"key\":\"enter\"}} | \
             {{\"action\":\"open\",\"app\":\"chrome\"}} | \
             {{\"action\":\"open_url\",\"url\":\"https://...\"}} | \
             {{\"action\":\"wait\",\"ms\":500}} | \
             {{\"action\":\"done\",\"message\":\"summary\"}}.",
            frame.width, frame.height
        );
        let sys = match std::fs::read_to_string("SKILL.md") {
            Ok(skill) if !skill.trim().is_empty() => format!("{sys}\n\n{skill}"),
            _ => sys,
        };

        let user_prompt = if step == 0 {
            task.to_string()
        } else {
            format!(
                "Original task: {task}\nActions taken so far:\n{}\nUpdated screen after your actions. Check the screenshot to verify what actually happened before deciding the next step.",
                history.join("\n")
            )
        };

        let reply = backend.next_action(&sys, &user_prompt, &frame)?;
        let action = parse_action(&reply)?;

        if let DesktopAction::Done { message } = action {
            return Ok(message);
        }

        guard.check_step(&action)?;
        let res = executor.execute(&action)?;
        history.push(format!("- {:?} -> {}", action, res));
    }

    Err(format!("Paused after {max_steps} steps."))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    struct MockBackend {
        replies: VecDeque<String>,
        calls: usize,
    }

    impl AgentBackend for MockBackend {
        fn capture_screen(&self) -> Result<ScreenFrame, String> {
            Ok(ScreenFrame {
                width: 1920,
                height: 1080,
                base64_png: "ZmFrZQ==".to_string(),
            })
        }

        fn next_action(&mut self, _sys: &str, _user: &str, _frame: &ScreenFrame) -> Result<String, String> {
            self.calls += 1;
            self.replies
                .pop_front()
                .ok_or_else(|| "No more mock replies".to_string())
        }
    }

    struct MockExecutor {
        executed: Vec<DesktopAction>,
    }

    impl ActionExecutor for MockExecutor {
        fn execute(&mut self, action: &DesktopAction) -> Result<String, String> {
            self.executed.push(action.clone());
            Ok("Executed".to_string())
        }
    }

    #[test]
    fn executes_local_command_without_calling_llm() {
        let mut backend = MockBackend {
            replies: VecDeque::new(),
            calls: 0,
        };
        let mut executor = MockExecutor { executed: vec![] };

        let res = run_agent_loop("open chrome", &mut backend, &mut executor, 20).unwrap();
        assert_eq!(res, "Executed");
        assert_eq!(backend.calls, 0);
        assert_eq!(
            executor.executed,
            vec![DesktopAction::Open {
                app: "chrome.exe".to_string()
            }]
        );
    }

    #[test]
    fn runs_multi_step_loop_until_done() {
        let mut backend = MockBackend {
            replies: VecDeque::from([
                r#"{"action":"open","app":"chrome"}"#.to_string(),
                r#"{"action":"type","text":"latest python release"}"#.to_string(),
                r#"{"action":"press","key":"enter"}"#.to_string(),
                r#"{"action":"done","message":"Python 3.13 is the latest release."}"#.to_string(),
            ]),
            calls: 0,
        };
        let mut executor = MockExecutor { executed: vec![] };

        let res = run_agent_loop("Open Chrome and search Python", &mut backend, &mut executor, 20).unwrap();
        assert_eq!(res, "Python 3.13 is the latest release.");
        assert_eq!(backend.calls, 4);
        assert_eq!(executor.executed.len(), 3);
    }

    #[test]
    fn pauses_after_max_steps() {
        let mut backend = MockBackend {
            replies: VecDeque::from([
                r#"{"action":"scroll","dy":-5}"#.to_string(),
                r#"{"action":"scroll","dy":-5}"#.to_string(),
                r#"{"action":"scroll","dy":-5}"#.to_string(),
            ]),
            calls: 0,
        };
        let mut executor = MockExecutor { executed: vec![] };

        let err = run_agent_loop("keep scrolling", &mut backend, &mut executor, 2).unwrap_err();
        assert_eq!(err, "Paused after 2 steps.");
    }
}
