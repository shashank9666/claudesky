use crate::commands::DesktopAction;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewMode {
    Matters,
    #[allow(dead_code)]
    All,
    Never,
}

/// Returns true if a key press is considered safe/non-destructive (e.g. navigation keys).
pub fn is_safe_key(key: &str) -> bool {
    matches!(
        key.trim().to_ascii_lowercase().as_str(),
        "tab"
            | "shift+tab"
            | "escape"
            | "enter"
            | "return"
            | "left"
            | "right"
            | "up"
            | "down"
            | "home"
            | "end"
            | "pageup"
            | "pagedown"
    )
}

/// Determines whether an action requires user confirmation under the given `ReviewMode`.
pub fn needs_review(action: &DesktopAction, mode: ReviewMode) -> bool {
    match mode {
        ReviewMode::Never => false,
        ReviewMode::All => !matches!(action, DesktopAction::Wait { .. } | DesktopAction::Done { .. }),
        ReviewMode::Matters => match action {
            DesktopAction::Click { .. }
            | DesktopAction::DoubleClick { .. }
            | DesktopAction::RightClick { .. }
            | DesktopAction::Type { .. } => true,
            DesktopAction::Press { key } => !is_safe_key(key),
            DesktopAction::Scroll { .. }
            | DesktopAction::Open { .. }
            | DesktopAction::OpenUrl { .. }
            | DesktopAction::Wait { .. }
            | DesktopAction::Done { .. } => false,
        },
    }
}

/// Tracks agent loop bounds and prevents infinite duplicate loops (allows 1 retry).
pub struct GuardState {
    pub max_steps: usize,
    pub steps_taken: usize,
    seen_counts: std::collections::HashMap<String, usize>,
}

impl GuardState {
    pub fn new(max_steps: usize) -> Self {
        Self {
            max_steps,
            steps_taken: 0,
            seen_counts: std::collections::HashMap::new(),
        }
    }

    pub fn check_step(&mut self, action: &DesktopAction) -> Result<(), String> {
        if self.steps_taken >= self.max_steps {
            return Err(format!("Paused after {} steps.", self.max_steps));
        }
        let sig = serde_json::to_string(action).unwrap_or_default();
        if !matches!(action, DesktopAction::Wait { .. } | DesktopAction::Scroll { .. }) {
            let count = self.seen_counts.entry(sig).or_insert(0);
            *count += 1;
            if *count > 2 {
                return Err("Paused · Duplicate action detected.".to_string());
            }
        }
        self.steps_taken += 1;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_keys_do_not_require_review_in_matters_mode() {
        assert!(!needs_review(
            &DesktopAction::Press {
                key: "enter".to_string()
            },
            ReviewMode::Matters
        ));
        assert!(needs_review(
            &DesktopAction::Press {
                key: "ctrl+w".to_string()
            },
            ReviewMode::Matters
        ));
        assert!(needs_review(
            &DesktopAction::Click { x: 10, y: 20 },
            ReviewMode::Matters
        ));
        assert!(!needs_review(
            &DesktopAction::Click { x: 10, y: 20 },
            ReviewMode::Never
        ));
    }

    #[test]
    fn guard_blocks_duplicate_actions_and_enforces_max_steps() {
        let mut guard = GuardState::new(4);
        let click = DesktopAction::Click { x: 100, y: 200 };
        assert!(guard.check_step(&click).is_ok());
        assert!(guard.check_step(&click).is_ok()); // 1 retry allowed
        assert!(guard.check_step(&click).is_err()); // 3rd time blocked

        let mut guard2 = GuardState::new(2);
        assert!(guard2
            .check_step(&DesktopAction::Scroll { dy: -5 })
            .is_ok());
        assert!(guard2
            .check_step(&DesktopAction::Scroll { dy: -5 })
            .is_ok());
        assert!(guard2
            .check_step(&DesktopAction::Scroll { dy: -5 })
            .is_err());
    }
}
