#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Changes,
    History,
    Inspect,
    Branches,
    Stashes,
    Worktrees,
    Compare,
    Edit,
    Stage,
    Unstage,
    StageFile,
    UnstageFile,
    ToggleStage,
    ToggleStageAll,
    Commit,
    Compose,
    Amend,
    Fetch,
    Pull,
    Push,
    Switch,
    CreateBranch,
    DeleteBranch,
    RenameBranch,
    SetUpstream,
    StashSave,
    StashApply,
    StashPop,
    StashDrop,
    CherryPick,
    Revert,
    Merge,
    Rebase,
    Continue,
    Abort,
    Discard,
    ToggleFiles,
    ToggleSide,
    ShowStaged,
    ShowUnstaged,
    ToggleStructural,
    ToggleSplit,
    Copy,
    Refresh,
    CompareSelected,
    FollowParent,
    FollowChild,
    PinCommit,
    LoadMore,
}

pub struct Definition {
    pub action: Action,
    pub label: &'static str,
}

pub const ACTIONS: &[Definition] = &[
    Definition {
        action: Action::Inspect,
        label: "Inspect full commit message",
    },
    Definition {
        action: Action::Changes,
        label: "Changes",
    },
    Definition {
        action: Action::History,
        label: "History",
    },
    Definition {
        action: Action::Branches,
        label: "Branches",
    },
    Definition {
        action: Action::Stashes,
        label: "Stashes",
    },
    Definition {
        action: Action::Worktrees,
        label: "Worktrees",
    },
    Definition {
        action: Action::Compare,
        label: "Compare revisions",
    },
    Definition {
        action: Action::Edit,
        label: "Edit file or directory",
    },
    Definition {
        action: Action::Stage,
        label: "Stage selected file, hunk, or lines",
    },
    Definition {
        action: Action::Unstage,
        label: "Unstage selected file, hunk, or lines",
    },
    Definition {
        action: Action::ShowStaged,
        label: "Toggle staged files filter",
    },
    Definition {
        action: Action::ShowUnstaged,
        label: "Toggle unstaged files filter",
    },
    Definition {
        action: Action::StageFile,
        label: "Stage whole selected file or directory",
    },
    Definition {
        action: Action::UnstageFile,
        label: "Unstage whole selected file or directory",
    },
    Definition {
        action: Action::ToggleStage,
        label: "Toggle staging for selected file or directory",
    },
    Definition {
        action: Action::ToggleStageAll,
        label: "Toggle staging for all repository changes",
    },
    Definition {
        action: Action::Commit,
        label: "Commit in Git editor",
    },
    Definition {
        action: Action::Compose,
        label: "Compose commit in dot-git",
    },
    Definition {
        action: Action::Amend,
        label: "Amend last commit in editor",
    },
    Definition {
        action: Action::Fetch,
        label: "Fetch remotes",
    },
    Definition {
        action: Action::Pull,
        label: "Pull upstream",
    },
    Definition {
        action: Action::Push,
        label: "Push branch",
    },
    Definition {
        action: Action::Switch,
        label: "Switch selected branch or worktree",
    },
    Definition {
        action: Action::CreateBranch,
        label: "Create branch",
    },
    Definition {
        action: Action::DeleteBranch,
        label: "Delete selected branch",
    },
    Definition {
        action: Action::RenameBranch,
        label: "Rename selected branch",
    },
    Definition {
        action: Action::SetUpstream,
        label: "Set upstream of selected branch",
    },
    Definition {
        action: Action::StashSave,
        label: "Stash tracked and untracked changes",
    },
    Definition {
        action: Action::StashApply,
        label: "Apply selected stash",
    },
    Definition {
        action: Action::StashPop,
        label: "Pop selected stash",
    },
    Definition {
        action: Action::StashDrop,
        label: "Drop selected stash",
    },
    Definition {
        action: Action::CherryPick,
        label: "Cherry-pick selected commit",
    },
    Definition {
        action: Action::Revert,
        label: "Revert selected commit",
    },
    Definition {
        action: Action::Merge,
        label: "Merge revision into current branch",
    },
    Definition {
        action: Action::Rebase,
        label: "Rebase current branch onto revision",
    },
    Definition {
        action: Action::Continue,
        label: "Continue merge, rebase, cherry-pick, or revert",
    },
    Definition {
        action: Action::Abort,
        label: "Abort ongoing Git operation",
    },
    Definition {
        action: Action::Discard,
        label: "Unstage selected changes or discard unstaged changes",
    },
    Definition {
        action: Action::ToggleFiles,
        label: "Toggle changed files / full file explorer",
    },
    Definition {
        action: Action::ToggleSide,
        label: "Switch unstaged / staged diff",
    },
    Definition {
        action: Action::ToggleStructural,
        label: "Toggle structural diff",
    },
    Definition {
        action: Action::ToggleSplit,
        label: "Toggle unified / split diff",
    },
    Definition {
        action: Action::Copy,
        label: "Copy selected path or commit hash",
    },
    Definition {
        action: Action::Refresh,
        label: "Refresh repository",
    },
    Definition {
        action: Action::CompareSelected,
        label: "Compare selected commit with pinned base or HEAD",
    },
    Definition {
        action: Action::FollowParent,
        label: "Follow selected commit's first parent",
    },
    Definition {
        action: Action::FollowChild,
        label: "Follow selected commit's child",
    },
    Definition {
        action: Action::PinCommit,
        label: "Pin commit as comparison base",
    },
    Definition {
        action: Action::LoadMore,
        label: "Load more history",
    },
];
