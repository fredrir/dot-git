use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct MatchRank {
    pub from_user: bool,
    pub exact: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyBinding {
    pub code: KeyCode,
    pub modifiers: KeyModifiers,
    pub ignore_case: bool,
    pub explicit_shift: bool,
    pub display: String,
    pub from_user: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyBindings {
    bindings: Vec<KeyBinding>,
    from_user: bool,
}

impl KeyBindings {
    pub fn new(bindings: Vec<KeyBinding>, from_user: bool) -> Self {
        Self {
            bindings,
            from_user,
        }
    }

    pub fn unbound(from_user: bool) -> Self {
        Self {
            bindings: Vec::new(),
            from_user,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.bindings.is_empty()
    }

    pub fn matches(&self, event: KeyEvent) -> bool {
        self.bindings.iter().any(|binding| binding.matches(event))
    }

    pub fn match_rank(&self, event: KeyEvent) -> Option<MatchRank> {
        self.bindings
            .iter()
            .filter(|binding| binding.matches(event))
            .map(|binding| MatchRank {
                from_user: self.from_user || binding.from_user,
                exact: binding.is_exact(),
            })
            .max()
    }

    pub fn display(&self) -> String {
        let mut labels: Vec<&str> = Vec::new();
        for binding in &self.bindings {
            if !labels.contains(&binding.display.as_str()) {
                labels.push(&binding.display);
            }
        }
        labels.join(" / ")
    }

    pub fn primary_display(&self) -> Option<&str> {
        self.bindings
            .first()
            .map(|binding| binding.display.as_str())
    }

    pub fn uses_enhanced_keys(&self) -> bool {
        self.bindings.iter().any(KeyBinding::uses_enhanced_keys)
    }
}

impl KeyBinding {
    pub fn parse(raw: &str, ignore_case: bool, from_user: bool) -> Result<Self, String> {
        if raw.is_empty() {
            return Err("key binding cannot be empty".into());
        }
        if raw.chars().all(char::is_whitespace) {
            return Err("key binding cannot be whitespace (use \"space\" for Space)".into());
        }

        let mut modifiers = KeyModifiers::NONE;
        let mut explicit_shift = false;
        let mut rest = raw;

        while let Some((prefix, remainder)) = split_modifier_prefix(rest) {
            let modifier = match prefix {
                ModifierToken::Control => KeyModifiers::CONTROL,
                ModifierToken::Shift => {
                    explicit_shift = true;
                    KeyModifiers::SHIFT
                }
                ModifierToken::Alt => KeyModifiers::ALT,
                ModifierToken::Super => KeyModifiers::SUPER,
                ModifierToken::Meta => KeyModifiers::META,
            };
            if modifiers.contains(modifier) {
                return Err(format!("duplicate modifier in '{raw}'"));
            }
            modifiers |= modifier;
            rest = remainder;
        }

        let code =
            parse_key_code(rest).ok_or_else(|| format!("unknown key '{rest}' in '{raw}'"))?;
        if code == KeyCode::BackTab {
            modifiers |= KeyModifiers::SHIFT;
            explicit_shift = true;
        }
        let code = if code == KeyCode::Tab && modifiers.contains(KeyModifiers::SHIFT) {
            KeyCode::BackTab
        } else {
            code
        };

        let display = format_display(code, modifiers);
        Ok(Self {
            code,
            modifiers,
            ignore_case,
            explicit_shift,
            display,
            from_user,
        })
    }

    pub fn is_exact(&self) -> bool {
        !self.ignore_case || self.explicit_shift
    }

    pub fn uses_enhanced_keys(&self) -> bool {
        matches!(self.code, KeyCode::Char(' ')) && !self.modifiers.is_empty()
    }

    pub fn matches(&self, event: KeyEvent) -> bool {
        match self.code {
            KeyCode::Char(bound) => self.matches_char(event, bound),
            KeyCode::BackTab => {
                let bound_other = self.modifiers - KeyModifiers::SHIFT;
                let actual_other = event.modifiers - KeyModifiers::SHIFT;
                if bound_other != actual_other {
                    return false;
                }
                event.code == KeyCode::BackTab
                    || (event.code == KeyCode::Tab && event.modifiers.contains(KeyModifiers::SHIFT))
            }
            KeyCode::Tab => event.code == KeyCode::Tab && event.modifiers == self.modifiers,
            code => event.code == code && event.modifiers == self.modifiers,
        }
    }

    fn matches_char(&self, event: KeyEvent, bound: char) -> bool {
        let KeyCode::Char(actual) = event.code else {
            return false;
        };
        let bound_other = self.modifiers - KeyModifiers::SHIFT;
        let actual_other = event.modifiers - KeyModifiers::SHIFT;
        if bound_other != actual_other {
            return false;
        }
        if bound == ' ' {
            return actual == ' '
                && self.modifiers.contains(KeyModifiers::SHIFT)
                    == event.modifiers.contains(KeyModifiers::SHIFT);
        }
        let has_case = bound.is_alphabetic() && bound.to_lowercase().ne(bound.to_uppercase());
        if !has_case {
            if actual != bound {
                return false;
            }
            return !self.explicit_shift || event.modifiers.contains(KeyModifiers::SHIFT);
        }
        if !chars_eq_ignore_case(actual, bound) {
            return false;
        }
        let actual_shift = event.modifiers.contains(KeyModifiers::SHIFT);
        let actual_upper = actual.is_uppercase() || actual_shift;
        if bound_other.is_empty() {
            if self.explicit_shift {
                actual_upper
            } else if self.ignore_case {
                true
            } else if bound.is_uppercase() {
                actual_upper
            } else {
                !actual_upper
            }
        } else if self.explicit_shift {
            actual_shift
        } else if self.ignore_case {
            !actual_shift
        } else if bound.is_uppercase() {
            actual_upper
        } else {
            !actual_upper
        }
    }
}

#[derive(Clone, Copy)]
enum ModifierToken {
    Control,
    Shift,
    Alt,
    Super,
    Meta,
}

fn split_modifier_prefix(input: &str) -> Option<(ModifierToken, &str)> {
    let (prefix, remainder) = input.split_once('+')?;
    if remainder.is_empty() {
        return None;
    }
    let token = match prefix.to_ascii_lowercase().as_str() {
        "ctrl" | "control" => ModifierToken::Control,
        "shift" => ModifierToken::Shift,
        "alt" | "opt" | "option" => ModifierToken::Alt,
        "super" | "cmd" | "command" | "win" => ModifierToken::Super,
        "meta" => ModifierToken::Meta,
        _ => return None,
    };
    Some((token, remainder))
}

fn parse_key_code(token: &str) -> Option<KeyCode> {
    let lower = token.to_ascii_lowercase();
    match lower.as_str() {
        "space" => return Some(KeyCode::Char(' ')),
        "enter" | "return" | "cr" => return Some(KeyCode::Enter),
        "esc" | "escape" => return Some(KeyCode::Esc),
        "tab" => return Some(KeyCode::Tab),
        "backtab" => return Some(KeyCode::BackTab),
        "backspace" | "bs" => return Some(KeyCode::Backspace),
        "delete" | "del" => return Some(KeyCode::Delete),
        "insert" | "ins" => return Some(KeyCode::Insert),
        "up" => return Some(KeyCode::Up),
        "down" => return Some(KeyCode::Down),
        "left" => return Some(KeyCode::Left),
        "right" => return Some(KeyCode::Right),
        "home" => return Some(KeyCode::Home),
        "end" => return Some(KeyCode::End),
        "pageup" | "page_up" | "pgup" => return Some(KeyCode::PageUp),
        "pagedown" | "page_down" | "pgdn" => return Some(KeyCode::PageDown),
        "plus" => return Some(KeyCode::Char('+')),
        _ => {}
    }
    if let Some(number) = lower.strip_prefix('f')
        && !number.is_empty()
        && number.bytes().all(|byte| byte.is_ascii_digit())
        && let Ok(index) = number.parse::<u8>()
        && (1..=24).contains(&index)
    {
        return Some(KeyCode::F(index));
    }
    let mut chars = token.chars();
    let character = chars.next()?;
    if chars.next().is_some() || character.is_control() || character.is_whitespace() {
        return None;
    }
    Some(KeyCode::Char(character))
}

fn chars_eq_ignore_case(left: char, right: char) -> bool {
    if left.is_ascii() && right.is_ascii() {
        left.eq_ignore_ascii_case(&right)
    } else {
        left.to_lowercase().eq(right.to_lowercase())
    }
}

fn format_display(code: KeyCode, modifiers: KeyModifiers) -> String {
    let mut parts = Vec::new();
    if modifiers.contains(KeyModifiers::CONTROL) {
        parts.push("Ctrl".to_owned());
    }
    if modifiers.contains(KeyModifiers::ALT) {
        parts.push("Alt".to_owned());
    }
    if modifiers.contains(KeyModifiers::SHIFT) || code == KeyCode::BackTab {
        parts.push("Shift".to_owned());
    }
    if modifiers.contains(KeyModifiers::SUPER) {
        parts.push("Super".to_owned());
    }
    if modifiers.contains(KeyModifiers::META) {
        parts.push("Meta".to_owned());
    }
    let key = match code {
        KeyCode::Char(' ') => "Space".to_owned(),
        KeyCode::Char(character) => character.to_string(),
        KeyCode::Enter => "Enter".to_owned(),
        KeyCode::Esc => "Esc".to_owned(),
        KeyCode::Tab | KeyCode::BackTab => "Tab".to_owned(),
        KeyCode::Backspace => "Backspace".to_owned(),
        KeyCode::Delete => "Delete".to_owned(),
        KeyCode::Insert => "Insert".to_owned(),
        KeyCode::Up => "Up".to_owned(),
        KeyCode::Down => "Down".to_owned(),
        KeyCode::Left => "Left".to_owned(),
        KeyCode::Right => "Right".to_owned(),
        KeyCode::Home => "Home".to_owned(),
        KeyCode::End => "End".to_owned(),
        KeyCode::PageUp => "PageUp".to_owned(),
        KeyCode::PageDown => "PageDown".to_owned(),
        KeyCode::F(number) => format!("F{number}"),
        other => format!("{other:?}"),
    };
    parts.push(key);
    parts.join("+")
}
