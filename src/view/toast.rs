use std::time::Duration;

use ratatui::widgets::{Block, BorderType};

use super::*;

const ENTER: Duration = Duration::from_millis(180);
const EXIT: Duration = Duration::from_millis(140);
const FRAME: Duration = Duration::from_millis(16);
const LOADING_DELAY: Duration = Duration::from_millis(250);
const MAX_DETAIL_LINES: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
    Loading,
    Success,
    Error,
}

pub struct ToastView<'a> {
    pub title: &'a str,
    pub detail: Option<&'a str>,
    pub kind: ToastKind,
    pub elapsed: Duration,
    pub reduced_motion: bool,
    pub lifetime: Duration,
}

impl ToastView<'_> {
    fn loading(&self) -> bool {
        self.kind == ToastKind::Loading
    }

    pub fn expired(&self) -> bool {
        !self.loading() && self.elapsed >= self.lifetime
    }

    pub fn visible(&self) -> bool {
        !self.expired() && (!self.loading() || self.elapsed >= LOADING_DELAY)
    }

    pub fn animating(&self) -> bool {
        !self.reduced_motion
            && self.visible()
            && (self.loading()
                || self.elapsed < ENTER
                || self.elapsed >= self.lifetime.saturating_sub(EXIT))
    }

    pub fn next_transition(&self) -> Duration {
        if self.loading() && !self.visible() {
            LOADING_DELAY.saturating_sub(self.elapsed)
        } else if self.animating() {
            if self.loading() && self.animation_elapsed() >= ENTER {
                Duration::from_millis(80)
            } else {
                FRAME
            }
        } else if self.loading() {
            Duration::MAX
        } else {
            let next = if self.reduced_motion {
                self.lifetime
            } else {
                self.lifetime.saturating_sub(EXIT)
            };
            next.saturating_sub(self.elapsed)
        }
    }

    fn animation_elapsed(&self) -> Duration {
        if self.loading() {
            self.elapsed.saturating_sub(LOADING_DELAY)
        } else {
            self.elapsed
        }
    }

    fn visibility(&self) -> f64 {
        let elapsed = self.animation_elapsed();
        if !self.visible() {
            0.0
        } else if self.reduced_motion {
            1.0
        } else if elapsed < ENTER {
            let progress = elapsed.as_secs_f64() / ENTER.as_secs_f64();
            1.0 - (1.0 - progress).powi(3)
        } else if !self.loading() && self.elapsed > self.lifetime.saturating_sub(EXIT) {
            let progress = (self.elapsed - self.lifetime.saturating_sub(EXIT)).as_secs_f64()
                / EXIT.as_secs_f64();
            1.0 - progress.powi(3)
        } else {
            1.0
        }
    }
}

pub(super) fn render(buffer: &mut Buffer, area: Rect, toast: &ToastView<'_>) {
    if area.width < 4 || area.height < 4 || !toast.visible() {
        return;
    }
    let margin = u16::from(area.width >= 24) * 2;
    let room = Rect::new(
        area.x + margin,
        area.y,
        area.width - margin * 2,
        area.height - 1,
    );
    let title = safe_text(toast.title);
    let detail = toast.detail.map(safe_text).filter(|text| !text.is_empty());
    let desired_width = title
        .width()
        .max(detail.as_ref().map_or(0, |text| text.width()))
        + 10;
    let max_width = if detail.is_some() { 72 } else { 64 };
    let width = desired_width
        .clamp(26, max_width)
        .min(usize::from(room.width)) as u16;
    let inner_width = width.saturating_sub(4).max(1);
    let detail_lines = detail
        .as_deref()
        .map(|text| wrap_toast_detail(text, inner_width))
        .unwrap_or_default();
    let height = if toast.loading() {
        5
    } else {
        3 + detail_lines.len() as u16
    }
    .min(room.height);
    let card = Rect::new(0, 0, width, height);
    let role = match toast.kind {
        ToastKind::Loading => Role::Accent,
        ToastKind::Success => Role::DiffAdded,
        ToastKind::Error => Role::DiffRemoved,
    };
    let appearance = chrome::badge_style(style(role), color_depth());
    let mut painted = Buffer::empty(card);
    Block::bordered()
        .border_type(BorderType::Rounded)
        .style(appearance)
        .render(card, &mut painted);
    let phase = (toast.animation_elapsed().as_millis() / 80) as u64;
    let symbol = match toast.kind {
        ToastKind::Loading => spinner(phase, toast.reduced_motion),
        ToastKind::Success => "✓",
        ToastKind::Error => "✕",
    };
    let label = format!("{symbol} {title}{}", if toast.loading() { "…" } else { "" });
    let (x, y, text_width) = if height >= 3 {
        (2, 1, inner_width)
    } else {
        (0, 0, width)
    };
    put(
        &mut painted,
        x,
        y,
        text_width,
        &elide_end(&label, usize::from(text_width)),
        appearance.add_modifier(Modifier::BOLD),
    );
    if !toast.loading() && height >= 4 {
        let available_rows = usize::from(height.saturating_sub(3));
        for (index, line) in detail_lines.iter().take(available_rows).enumerate() {
            put(
                &mut painted,
                2,
                2 + index as u16,
                inner_width,
                &elide_end(line, usize::from(inner_width)),
                appearance,
            );
        }
    }
    if toast.loading() && height >= 5 {
        put(&mut painted, 2, 2, inner_width, "Working", appearance);
        let span = usize::from(inner_width);
        let position = if toast.reduced_motion {
            span / 2
        } else {
            let travel = span.saturating_sub(1).max(1);
            let step = phase as usize % (travel * 2);
            step.min(travel * 2 - step)
        };
        for column in 0..span {
            let distance = column.abs_diff(position);
            let symbol = if distance == 0 { "━" } else { "─" };
            let paint = if distance <= 1 {
                appearance.add_modifier(Modifier::BOLD)
            } else {
                appearance.add_modifier(Modifier::DIM)
            };
            put(&mut painted, 2 + column as u16, 3, 1, symbol, paint);
        }
    }
    let offset = (f64::from(height) * (1.0 - toast.visibility())).round() as u16;
    let left = room.x + (room.width - width) / 2;
    for row in offset..height {
        for column in 0..width {
            let cell = &painted[(column, row)];
            if cell.symbol().width() <= usize::from(width - column) {
                buffer[(left + column, room.y + row - offset)] = cell.clone();
            }
        }
    }
}

fn wrap_toast_detail(text: &str, width: u16) -> Vec<String> {
    let mut rows = overlay::wrap_detail(text, width);
    if rows.len() > MAX_DETAIL_LINES {
        rows.truncate(MAX_DETAIL_LINES);
        if let Some(last) = rows.last_mut() {
            *last = elide_end(&format!("{last}…"), usize::from(width));
        }
    }
    rows
}

fn spinner(phase: u64, reduced_motion: bool) -> &'static str {
    const FRAMES: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
    if reduced_motion {
        return "◌";
    }
    FRAMES[phase as usize % FRAMES.len()]
}
