use super::*;

pub(super) const LIFETIME: Duration = Duration::from_secs(5);
const QUICK_LIFETIME: Duration = Duration::from_millis(1500);
const ERROR_LIFETIME: Duration = Duration::from_secs(8);

pub(super) struct Notification {
    pub title: String,
    pub detail: Option<String>,
    pub kind: view::ToastKind,
    pub started: Instant,
    pub lifetime: Duration,
}

impl Notification {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            detail: None,
            kind: view::ToastKind::Success,
            started: Instant::now(),
            lifetime: LIFETIME,
        }
    }

    pub fn quick(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            detail: None,
            kind: view::ToastKind::Success,
            started: Instant::now(),
            lifetime: QUICK_LIFETIME,
        }
    }

    pub fn error(title: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            detail: Some(detail.into()),
            kind: view::ToastKind::Error,
            started: Instant::now(),
            lifetime: ERROR_LIFETIME,
        }
    }

    pub fn view(&self, reduced_motion: bool) -> view::ToastView<'_> {
        view::ToastView {
            title: &self.title,
            detail: self.detail.as_deref(),
            kind: self.kind,
            elapsed: self.started.elapsed(),
            reduced_motion,
            lifetime: self.lifetime,
        }
    }
}

impl App {
    pub(super) fn toast(&self, reduced_motion: bool) -> Option<view::ToastView<'_>> {
        self.operation
            .as_ref()
            .map(|operation| operation.view(reduced_motion))
            .or_else(|| {
                self.notification
                    .as_ref()
                    .map(|notification| notification.view(reduced_motion))
            })
    }
}

impl PendingOperation {
    pub(super) fn view(&self, reduced_motion: bool) -> view::ToastView<'_> {
        view::ToastView {
            title: &self.label,
            detail: None,
            kind: view::ToastKind::Loading,
            elapsed: self.started.elapsed(),
            reduced_motion,
            lifetime: LIFETIME,
        }
    }
}

pub(super) fn success_message(label: &str) -> String {
    let message = match label.to_ascii_lowercase().as_str() {
        "commit" => "Committed!",
        "amend" => "Amended!",
        "push" => "Pushed!",
        "pull" => "Pulled!",
        "fetch" => "Fetched!",
        "merge" => "Merged!",
        "rebase" => "Rebased!",
        "cherry-pick" | "cherry-pick merge" => "Cherry-picked!",
        "revert" | "revert merge" => "Reverted!",
        "switch branch" => "Branch switched!",
        "create branch" => "Branch created!",
        "delete branch" | "delete remote branch" => "Branch deleted!",
        "rename branch" => "Branch renamed!",
        "set upstream" => "Upstream updated!",
        "push branch" => "Pushed!",
        "save stash" => "Stashed!",
        "apply stash" => "Stash applied!",
        "pop stash" => "Stash popped!",
        "drop stash" => "Stash dropped!",
        "discard selected changes" => "Changes discarded!",
        "continue operation" => "Continued!",
        "abort operation" => "Aborted!",
        "toggle all staging" => "Staging updated!",
        "stage files" | "stage selection" => "Staged!",
        "unstage files" | "unstage selection" => "Unstaged!",
        _ => return format!("{} finished!", capitalize(label)),
    };
    message.into()
}

pub(super) fn capitalize(label: &str) -> String {
    let label = label.trim();
    let mut letters = label.chars();
    letters.next().map_or_else(
        || "Operation".into(),
        |first| first.to_uppercase().collect::<String>() + letters.as_str(),
    )
}
