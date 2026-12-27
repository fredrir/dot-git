use std::io;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crossterm::event::KeyEvent;
use serde::Deserialize;

use crate::actions::Action;
use crate::view::{Focus, Workspace};

mod key;
mod watch;

pub use key::{KeyBinding, KeyBindings, MatchRank};
pub use watch::{WatchEvent, Watcher};

pub const DEFAULT_CONFIG_JSON: &str = include_str!("../../config.default.json");
pub const SCHEMA_JSON: &str = include_str!("../../config.schema.json");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MainCommand {
    Action(Action),
    Workspace(Workspace),
    Quit,
    Back,
    Leave,
    CommandPalette,
    Search,
    Confirm,
    FocusNext,
    FocusPrev,
    ShrinkNavigator,
    GrowNavigator,
    MoveUp,
    MoveDown,
    MoveLeft,
    MoveRight,
    PageUp,
    PageDown,
    MoveTop,
    MoveBottom,
    JumpTop,
    JumpBottom,
    PrevHunk,
    NextHunk,
    MarkLine,
    SelectUp,
    SelectDown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    pub keybinds: Keybinds,
}

impl Default for Config {
    fn default() -> Self {
        static DEFAULT: OnceLock<Config> = OnceLock::new();
        DEFAULT
            .get_or_init(|| {
                parse_default_config(DEFAULT_CONFIG_JSON)
                    .expect("embedded config.default.json must be valid")
            })
            .clone()
    }
}

impl Config {
    pub fn path() -> Option<PathBuf> {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
        Some(base.join("dot-git").join("config.json"))
    }

    pub fn load() -> (Self, Option<String>) {
        match Self::path() {
            Some(path) => Self::load_path(&path),
            None => (Self::default(), None),
        }
    }

    pub fn load_path(path: &Path) -> (Self, Option<String>) {
        let contents = match std::fs::read_to_string(path) {
            Ok(contents) => contents,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return (Self::default(), None);
            }
            Err(error) => {
                return (
                    Self::default(),
                    Some(format!("Could not read config: {error}")),
                );
            }
        };
        match Self::load_from_str(&contents) {
            Ok(config) => (config, None),
            Err(error) => (Self::default(), Some(error)),
        }
    }

    pub fn load_from_str(contents: &str) -> Result<Self, String> {
        let patch: ConfigPatch =
            serde_json::from_str(contents).map_err(|error| format_json_error(&error))?;
        let mut config = Self::default();
        if let Some(keybinds) = patch.keybinds {
            config.keybinds.apply_patch(keybinds)?;
        }
        Ok(config)
    }
}

fn format_json_error(error: &serde_json::Error) -> String {
    error.to_string()
}

fn default_ignore_case() -> bool {
    true
}

#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
enum RawKeyEntry {
    Short(String),
    Full(RawKeyObject),
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawKeyObject {
    key: String,
    #[serde(default = "default_ignore_case")]
    ignore_case: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
enum RawKeybindValue {
    Single(RawKeyEntry),
    Multiple(Vec<RawKeyEntry>),
}

impl RawKeybindValue {
    fn compile(self, path: &str, from_user: bool) -> Result<KeyBindings, String> {
        let entries = match self {
            Self::Single(entry) => vec![entry],
            Self::Multiple(entries) => entries,
        };
        let mut compiled = Vec::with_capacity(entries.len());
        for entry in entries {
            let (raw, ignore_case) = match entry {
                RawKeyEntry::Short(key) => (key, true),
                RawKeyEntry::Full(object) => (object.key, object.ignore_case),
            };
            let binding = KeyBinding::parse(&raw, ignore_case, from_user)
                .map_err(|error| format!("{path}: {error}"))?;
            compiled.push(binding);
        }
        Ok(KeyBindings::new(compiled, from_user))
    }
}

#[derive(Clone, Debug, Default)]
enum Patch<T> {
    #[default]
    Keep,
    Unbind,
    Set(T),
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Patch<T> {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        match Option::<T>::deserialize(deserializer)? {
            Some(value) => Ok(Self::Set(value)),
            None => Ok(Self::Unbind),
        }
    }
}

fn compile_default_field(
    value: Option<RawKeybindValue>,
    path: &str,
) -> Result<KeyBindings, String> {
    match value {
        Some(value) => value.compile(path, false),
        None => Ok(KeyBindings::unbound(false)),
    }
}

fn apply_field_patch(
    slot: &mut KeyBindings,
    patch: Patch<RawKeybindValue>,
    path: &str,
) -> Result<(), String> {
    match patch {
        Patch::Keep => Ok(()),
        Patch::Unbind => {
            *slot = KeyBindings::unbound(true);
            Ok(())
        }
        Patch::Set(value) => {
            *slot = value.compile(path, true)?;
            Ok(())
        }
    }
}

macro_rules! keybind_group {
    (
        $name:ident,
        $raw_name:ident,
        $patch_name:ident,
        $prefix:literal,
        {
            $($field:ident => $json_key:literal),* $(,)?
        }
    ) => {
        #[derive(Clone, Debug, PartialEq, Eq)]
        pub struct $name {
            $(pub $field: KeyBindings,)*
        }

        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct $raw_name {
            $(
                #[serde(rename = $json_key)]
                $field: Option<RawKeybindValue>,
            )*
        }

        #[derive(Default, Deserialize)]
        #[serde(default, deny_unknown_fields)]
        struct $patch_name {
            $(
                #[serde(rename = $json_key)]
                $field: Patch<RawKeybindValue>,
            )*
        }

        impl $name {
            fn compile(raw: $raw_name) -> Result<Self, String> {
                Ok(Self {
                    $($field: compile_default_field(raw.$field, concat!($prefix, ".", $json_key))?,)*
                })
            }

            fn apply_patch(&mut self, patch: $patch_name) -> Result<(), String> {
                $(apply_field_patch(&mut self.$field, patch.$field, concat!($prefix, ".", $json_key))?;)*
                Ok(())
            }

            pub fn uses_enhanced_keys(&self) -> bool {
                false $(|| self.$field.uses_enhanced_keys())*
            }
        }
    };
}

keybind_group!(ChangesKeybinds, RawChangesKeybinds, ChangesKeybindsPatch, "keybinds.changes", {
    toggle_stage => "toggle_stage",
    toggle_stage_all => "toggle_stage_all",
    stage => "stage",
    unstage => "unstage",
    stage_file => "stage_file",
    unstage_file => "unstage_file",
    show_staged => "show_staged",
    show_unstaged => "show_unstaged",
    discard => "discard",
    toggle_side => "toggle_side",
    edit => "edit",
});

keybind_group!(DiffKeybinds, RawDiffKeybinds, DiffKeybindsPatch, "keybinds.diff", {
    prev_hunk => "prev_hunk",
    next_hunk => "next_hunk",
    mark_line => "mark_line",
    select_up => "select_up",
    select_down => "select_down",
    toggle_split => "toggle_split",
    toggle_structural => "toggle_structural",
});

keybind_group!(HistoryKeybinds, RawHistoryKeybinds, HistoryKeybindsPatch, "keybinds.history", {
    inspect => "inspect",
    pin_commit => "pin_commit",
    compare_selected => "compare_selected",
    follow_parent => "follow_parent",
    follow_child => "follow_child",
    load_more => "load_more",
    cherry_pick => "cherry_pick",
    revert => "revert",
});

keybind_group!(BranchesKeybinds, RawBranchesKeybinds, BranchesKeybindsPatch, "keybinds.branches", {
    switch => "switch",
    rename => "rename",
    set_upstream => "set_upstream",
    delete => "delete",
});

keybind_group!(StashesKeybinds, RawStashesKeybinds, StashesKeybindsPatch, "keybinds.stashes", {
    apply => "apply",
    pop => "pop",
    drop => "drop",
});

keybind_group!(WorktreesKeybinds, RawWorktreesKeybinds, WorktreesKeybindsPatch, "keybinds.worktrees", {
    switch => "switch",
});

keybind_group!(DialogKeybinds, RawDialogKeybinds, DialogKeybindsPatch, "keybinds.dialogs", {
    close => "close",
    confirm => "confirm",
    close_inspect => "close_inspect",
    copy => "copy",
    copy_selection => "copy_selection",
    scroll_up => "scroll_up",
    scroll_down => "scroll_down",
    page_up => "page_up",
    page_down => "page_down",
    scroll_top => "scroll_top",
    scroll_bottom => "scroll_bottom",
    palette_up => "palette_up",
    palette_down => "palette_down",
    palette_page_up => "palette_page_up",
    palette_page_down => "palette_page_down",
    newline => "newline",
    undo => "undo",
    redo => "redo",
});

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keybinds {
    pub quit: KeyBindings,
    pub back: KeyBindings,
    pub leave: KeyBindings,
    pub command_palette: KeyBindings,
    pub search: KeyBindings,
    pub confirm: KeyBindings,
    pub focus_next: KeyBindings,
    pub focus_prev: KeyBindings,
    pub shrink_navigator: KeyBindings,
    pub grow_navigator: KeyBindings,
    pub move_up: KeyBindings,
    pub move_down: KeyBindings,
    pub move_left: KeyBindings,
    pub move_right: KeyBindings,
    pub page_up: KeyBindings,
    pub page_down: KeyBindings,
    pub move_top: KeyBindings,
    pub move_bottom: KeyBindings,
    pub jump_top: KeyBindings,
    pub jump_bottom: KeyBindings,
    pub workspace_changes: KeyBindings,
    pub workspace_history: KeyBindings,
    pub workspace_branches: KeyBindings,
    pub workspace_stashes: KeyBindings,
    pub workspace_worktrees: KeyBindings,
    pub workspace_compare: KeyBindings,
    pub compare: KeyBindings,
    pub refresh: KeyBindings,
    pub copy: KeyBindings,
    pub toggle_files: KeyBindings,
    pub compose: KeyBindings,
    pub commit: KeyBindings,
    pub amend: KeyBindings,
    pub fetch: KeyBindings,
    pub pull: KeyBindings,
    pub push: KeyBindings,
    pub create_branch: KeyBindings,
    pub stash_save: KeyBindings,
    pub merge: KeyBindings,
    pub rebase: KeyBindings,
    pub continue_op: KeyBindings,
    pub abort: KeyBindings,
    pub changes: ChangesKeybinds,
    pub diff: DiffKeybinds,
    pub history: HistoryKeybinds,
    pub branches: BranchesKeybinds,
    pub stashes: StashesKeybinds,
    pub worktrees: WorktreesKeybinds,
    pub dialogs: DialogKeybinds,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawConfig {
    #[serde(rename = "$schema")]
    _schema: Option<String>,
    keybinds: RawKeybinds,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawKeybinds {
    quit: Option<RawKeybindValue>,
    back: Option<RawKeybindValue>,
    leave: Option<RawKeybindValue>,
    command_palette: Option<RawKeybindValue>,
    search: Option<RawKeybindValue>,
    confirm: Option<RawKeybindValue>,
    focus_next: Option<RawKeybindValue>,
    focus_prev: Option<RawKeybindValue>,
    shrink_navigator: Option<RawKeybindValue>,
    grow_navigator: Option<RawKeybindValue>,
    move_up: Option<RawKeybindValue>,
    move_down: Option<RawKeybindValue>,
    move_left: Option<RawKeybindValue>,
    move_right: Option<RawKeybindValue>,
    page_up: Option<RawKeybindValue>,
    page_down: Option<RawKeybindValue>,
    move_top: Option<RawKeybindValue>,
    move_bottom: Option<RawKeybindValue>,
    jump_top: Option<RawKeybindValue>,
    jump_bottom: Option<RawKeybindValue>,
    workspace_changes: Option<RawKeybindValue>,
    workspace_history: Option<RawKeybindValue>,
    workspace_branches: Option<RawKeybindValue>,
    workspace_stashes: Option<RawKeybindValue>,
    workspace_worktrees: Option<RawKeybindValue>,
    workspace_compare: Option<RawKeybindValue>,
    compare: Option<RawKeybindValue>,
    refresh: Option<RawKeybindValue>,
    copy: Option<RawKeybindValue>,
    toggle_files: Option<RawKeybindValue>,
    compose: Option<RawKeybindValue>,
    commit: Option<RawKeybindValue>,
    amend: Option<RawKeybindValue>,
    fetch: Option<RawKeybindValue>,
    pull: Option<RawKeybindValue>,
    push: Option<RawKeybindValue>,
    create_branch: Option<RawKeybindValue>,
    stash_save: Option<RawKeybindValue>,
    merge: Option<RawKeybindValue>,
    rebase: Option<RawKeybindValue>,
    #[serde(rename = "continue")]
    continue_op: Option<RawKeybindValue>,
    abort: Option<RawKeybindValue>,
    changes: RawChangesKeybinds,
    diff: RawDiffKeybinds,
    history: RawHistoryKeybinds,
    branches: RawBranchesKeybinds,
    stashes: RawStashesKeybinds,
    worktrees: RawWorktreesKeybinds,
    dialogs: RawDialogKeybinds,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct ConfigPatch {
    #[serde(rename = "$schema")]
    _schema: Option<String>,
    keybinds: Option<KeybindsPatch>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct KeybindsPatch {
    quit: Patch<RawKeybindValue>,
    back: Patch<RawKeybindValue>,
    leave: Patch<RawKeybindValue>,
    command_palette: Patch<RawKeybindValue>,
    search: Patch<RawKeybindValue>,
    confirm: Patch<RawKeybindValue>,
    focus_next: Patch<RawKeybindValue>,
    focus_prev: Patch<RawKeybindValue>,
    shrink_navigator: Patch<RawKeybindValue>,
    grow_navigator: Patch<RawKeybindValue>,
    move_up: Patch<RawKeybindValue>,
    move_down: Patch<RawKeybindValue>,
    move_left: Patch<RawKeybindValue>,
    move_right: Patch<RawKeybindValue>,
    page_up: Patch<RawKeybindValue>,
    page_down: Patch<RawKeybindValue>,
    move_top: Patch<RawKeybindValue>,
    move_bottom: Patch<RawKeybindValue>,
    jump_top: Patch<RawKeybindValue>,
    jump_bottom: Patch<RawKeybindValue>,
    workspace_changes: Patch<RawKeybindValue>,
    workspace_history: Patch<RawKeybindValue>,
    workspace_branches: Patch<RawKeybindValue>,
    workspace_stashes: Patch<RawKeybindValue>,
    workspace_worktrees: Patch<RawKeybindValue>,
    workspace_compare: Patch<RawKeybindValue>,
    compare: Patch<RawKeybindValue>,
    refresh: Patch<RawKeybindValue>,
    copy: Patch<RawKeybindValue>,
    toggle_files: Patch<RawKeybindValue>,
    compose: Patch<RawKeybindValue>,
    commit: Patch<RawKeybindValue>,
    amend: Patch<RawKeybindValue>,
    fetch: Patch<RawKeybindValue>,
    pull: Patch<RawKeybindValue>,
    push: Patch<RawKeybindValue>,
    create_branch: Patch<RawKeybindValue>,
    stash_save: Patch<RawKeybindValue>,
    merge: Patch<RawKeybindValue>,
    rebase: Patch<RawKeybindValue>,
    #[serde(rename = "continue")]
    continue_op: Patch<RawKeybindValue>,
    abort: Patch<RawKeybindValue>,
    changes: Option<ChangesKeybindsPatch>,
    diff: Option<DiffKeybindsPatch>,
    history: Option<HistoryKeybindsPatch>,
    branches: Option<BranchesKeybindsPatch>,
    stashes: Option<StashesKeybindsPatch>,
    worktrees: Option<WorktreesKeybindsPatch>,
    dialogs: Option<DialogKeybindsPatch>,
}

fn parse_default_config(json: &str) -> Result<Config, String> {
    let raw: RawConfig = serde_json::from_str(json).map_err(|error| format_json_error(&error))?;
    let kb = raw.keybinds;
    let keybinds = Keybinds {
        quit: compile_default_field(kb.quit, "keybinds.quit")?,
        back: compile_default_field(kb.back, "keybinds.back")?,
        leave: compile_default_field(kb.leave, "keybinds.leave")?,
        command_palette: compile_default_field(kb.command_palette, "keybinds.command_palette")?,
        search: compile_default_field(kb.search, "keybinds.search")?,
        confirm: compile_default_field(kb.confirm, "keybinds.confirm")?,
        focus_next: compile_default_field(kb.focus_next, "keybinds.focus_next")?,
        focus_prev: compile_default_field(kb.focus_prev, "keybinds.focus_prev")?,
        shrink_navigator: compile_default_field(kb.shrink_navigator, "keybinds.shrink_navigator")?,
        grow_navigator: compile_default_field(kb.grow_navigator, "keybinds.grow_navigator")?,
        move_up: compile_default_field(kb.move_up, "keybinds.move_up")?,
        move_down: compile_default_field(kb.move_down, "keybinds.move_down")?,
        move_left: compile_default_field(kb.move_left, "keybinds.move_left")?,
        move_right: compile_default_field(kb.move_right, "keybinds.move_right")?,
        page_up: compile_default_field(kb.page_up, "keybinds.page_up")?,
        page_down: compile_default_field(kb.page_down, "keybinds.page_down")?,
        move_top: compile_default_field(kb.move_top, "keybinds.move_top")?,
        move_bottom: compile_default_field(kb.move_bottom, "keybinds.move_bottom")?,
        jump_top: compile_default_field(kb.jump_top, "keybinds.jump_top")?,
        jump_bottom: compile_default_field(kb.jump_bottom, "keybinds.jump_bottom")?,
        workspace_changes: compile_default_field(
            kb.workspace_changes,
            "keybinds.workspace_changes",
        )?,
        workspace_history: compile_default_field(
            kb.workspace_history,
            "keybinds.workspace_history",
        )?,
        workspace_branches: compile_default_field(
            kb.workspace_branches,
            "keybinds.workspace_branches",
        )?,
        workspace_stashes: compile_default_field(
            kb.workspace_stashes,
            "keybinds.workspace_stashes",
        )?,
        workspace_worktrees: compile_default_field(
            kb.workspace_worktrees,
            "keybinds.workspace_worktrees",
        )?,
        workspace_compare: compile_default_field(
            kb.workspace_compare,
            "keybinds.workspace_compare",
        )?,
        compare: compile_default_field(kb.compare, "keybinds.compare")?,
        refresh: compile_default_field(kb.refresh, "keybinds.refresh")?,
        copy: compile_default_field(kb.copy, "keybinds.copy")?,
        toggle_files: compile_default_field(kb.toggle_files, "keybinds.toggle_files")?,
        compose: compile_default_field(kb.compose, "keybinds.compose")?,
        commit: compile_default_field(kb.commit, "keybinds.commit")?,
        amend: compile_default_field(kb.amend, "keybinds.amend")?,
        fetch: compile_default_field(kb.fetch, "keybinds.fetch")?,
        pull: compile_default_field(kb.pull, "keybinds.pull")?,
        push: compile_default_field(kb.push, "keybinds.push")?,
        create_branch: compile_default_field(kb.create_branch, "keybinds.create_branch")?,
        stash_save: compile_default_field(kb.stash_save, "keybinds.stash_save")?,
        merge: compile_default_field(kb.merge, "keybinds.merge")?,
        rebase: compile_default_field(kb.rebase, "keybinds.rebase")?,
        continue_op: compile_default_field(kb.continue_op, "keybinds.continue")?,
        abort: compile_default_field(kb.abort, "keybinds.abort")?,
        changes: ChangesKeybinds::compile(kb.changes)?,
        diff: DiffKeybinds::compile(kb.diff)?,
        history: HistoryKeybinds::compile(kb.history)?,
        branches: BranchesKeybinds::compile(kb.branches)?,
        stashes: StashesKeybinds::compile(kb.stashes)?,
        worktrees: WorktreesKeybinds::compile(kb.worktrees)?,
        dialogs: DialogKeybinds::compile(kb.dialogs)?,
    };
    Ok(Config { keybinds })
}

impl Keybinds {
    fn apply_patch(&mut self, patch: KeybindsPatch) -> Result<(), String> {
        apply_field_patch(&mut self.quit, patch.quit, "keybinds.quit")?;
        apply_field_patch(&mut self.back, patch.back, "keybinds.back")?;
        apply_field_patch(&mut self.leave, patch.leave, "keybinds.leave")?;
        apply_field_patch(
            &mut self.command_palette,
            patch.command_palette,
            "keybinds.command_palette",
        )?;
        apply_field_patch(&mut self.search, patch.search, "keybinds.search")?;
        apply_field_patch(&mut self.confirm, patch.confirm, "keybinds.confirm")?;
        apply_field_patch(
            &mut self.focus_next,
            patch.focus_next,
            "keybinds.focus_next",
        )?;
        apply_field_patch(
            &mut self.focus_prev,
            patch.focus_prev,
            "keybinds.focus_prev",
        )?;
        apply_field_patch(
            &mut self.shrink_navigator,
            patch.shrink_navigator,
            "keybinds.shrink_navigator",
        )?;
        apply_field_patch(
            &mut self.grow_navigator,
            patch.grow_navigator,
            "keybinds.grow_navigator",
        )?;
        apply_field_patch(&mut self.move_up, patch.move_up, "keybinds.move_up")?;
        apply_field_patch(&mut self.move_down, patch.move_down, "keybinds.move_down")?;
        apply_field_patch(&mut self.move_left, patch.move_left, "keybinds.move_left")?;
        apply_field_patch(
            &mut self.move_right,
            patch.move_right,
            "keybinds.move_right",
        )?;
        apply_field_patch(&mut self.page_up, patch.page_up, "keybinds.page_up")?;
        apply_field_patch(&mut self.page_down, patch.page_down, "keybinds.page_down")?;
        apply_field_patch(&mut self.move_top, patch.move_top, "keybinds.move_top")?;
        apply_field_patch(
            &mut self.move_bottom,
            patch.move_bottom,
            "keybinds.move_bottom",
        )?;
        apply_field_patch(&mut self.jump_top, patch.jump_top, "keybinds.jump_top")?;
        apply_field_patch(
            &mut self.jump_bottom,
            patch.jump_bottom,
            "keybinds.jump_bottom",
        )?;
        apply_field_patch(
            &mut self.workspace_changes,
            patch.workspace_changes,
            "keybinds.workspace_changes",
        )?;
        apply_field_patch(
            &mut self.workspace_history,
            patch.workspace_history,
            "keybinds.workspace_history",
        )?;
        apply_field_patch(
            &mut self.workspace_branches,
            patch.workspace_branches,
            "keybinds.workspace_branches",
        )?;
        apply_field_patch(
            &mut self.workspace_stashes,
            patch.workspace_stashes,
            "keybinds.workspace_stashes",
        )?;
        apply_field_patch(
            &mut self.workspace_worktrees,
            patch.workspace_worktrees,
            "keybinds.workspace_worktrees",
        )?;
        apply_field_patch(
            &mut self.workspace_compare,
            patch.workspace_compare,
            "keybinds.workspace_compare",
        )?;
        apply_field_patch(&mut self.compare, patch.compare, "keybinds.compare")?;
        apply_field_patch(&mut self.refresh, patch.refresh, "keybinds.refresh")?;
        apply_field_patch(&mut self.copy, patch.copy, "keybinds.copy")?;
        apply_field_patch(
            &mut self.toggle_files,
            patch.toggle_files,
            "keybinds.toggle_files",
        )?;
        apply_field_patch(&mut self.compose, patch.compose, "keybinds.compose")?;
        apply_field_patch(&mut self.commit, patch.commit, "keybinds.commit")?;
        apply_field_patch(&mut self.amend, patch.amend, "keybinds.amend")?;
        apply_field_patch(&mut self.fetch, patch.fetch, "keybinds.fetch")?;
        apply_field_patch(&mut self.pull, patch.pull, "keybinds.pull")?;
        apply_field_patch(&mut self.push, patch.push, "keybinds.push")?;
        apply_field_patch(
            &mut self.create_branch,
            patch.create_branch,
            "keybinds.create_branch",
        )?;
        apply_field_patch(
            &mut self.stash_save,
            patch.stash_save,
            "keybinds.stash_save",
        )?;
        apply_field_patch(&mut self.merge, patch.merge, "keybinds.merge")?;
        apply_field_patch(&mut self.rebase, patch.rebase, "keybinds.rebase")?;
        apply_field_patch(
            &mut self.continue_op,
            patch.continue_op,
            "keybinds.continue",
        )?;
        apply_field_patch(&mut self.abort, patch.abort, "keybinds.abort")?;
        if let Some(changes) = patch.changes {
            self.changes.apply_patch(changes)?;
        }
        if let Some(diff) = patch.diff {
            self.diff.apply_patch(diff)?;
        }
        if let Some(history) = patch.history {
            self.history.apply_patch(history)?;
        }
        if let Some(branches) = patch.branches {
            self.branches.apply_patch(branches)?;
        }
        if let Some(stashes) = patch.stashes {
            self.stashes.apply_patch(stashes)?;
        }
        if let Some(worktrees) = patch.worktrees {
            self.worktrees.apply_patch(worktrees)?;
        }
        if let Some(dialogs) = patch.dialogs {
            self.dialogs.apply_patch(dialogs)?;
        }
        Ok(())
    }

    pub fn workspace_key(&self, workspace: Workspace) -> Option<&str> {
        match workspace {
            Workspace::Changes => self.workspace_changes.primary_display(),
            Workspace::History => self.workspace_history.primary_display(),
            Workspace::Branches => self.workspace_branches.primary_display(),
            Workspace::Stashes => self.workspace_stashes.primary_display(),
            Workspace::Worktrees => self.workspace_worktrees.primary_display(),
            Workspace::Compare => self.workspace_compare.primary_display(),
        }
    }

    pub fn display_for_action(&self, action: Action, workspace: Workspace) -> String {
        match action {
            Action::Changes => self.workspace_changes.display(),
            Action::History => self.workspace_history.display(),
            Action::Branches => self.workspace_branches.display(),
            Action::Stashes => self.workspace_stashes.display(),
            Action::Worktrees => self.workspace_worktrees.display(),
            Action::Compare => self.compare.display(),
            Action::Inspect => self.history.inspect.display(),
            Action::Edit => self.changes.edit.display(),
            Action::Stage => self.changes.stage.display(),
            Action::Unstage => self.changes.unstage.display(),
            Action::ShowStaged => self.changes.show_staged.display(),
            Action::ShowUnstaged => self.changes.show_unstaged.display(),
            Action::StageFile => self.changes.stage_file.display(),
            Action::UnstageFile => self.changes.unstage_file.display(),
            Action::ToggleStage => {
                let key = self.changes.toggle_stage.display();
                if key.is_empty() {
                    key
                } else {
                    format!("{key} (tree)")
                }
            }
            Action::ToggleStageAll => self.changes.toggle_stage_all.display(),
            Action::Commit => self.commit.display(),
            Action::Compose => self.compose.display(),
            Action::Amend => self.amend.display(),
            Action::Fetch => self.fetch.display(),
            Action::Pull => self.pull.display(),
            Action::Push => self.push.display(),
            Action::Switch => {
                if workspace == Workspace::Worktrees {
                    self.worktrees.switch.display()
                } else {
                    self.branches.switch.display()
                }
            }
            Action::CreateBranch => self.create_branch.display(),
            Action::DeleteBranch => self.branches.delete.display(),
            Action::RenameBranch => self.branches.rename.display(),
            Action::SetUpstream => self.branches.set_upstream.display(),
            Action::StashSave => self.stash_save.display(),
            Action::StashApply => self.stashes.apply.display(),
            Action::StashPop => self.stashes.pop.display(),
            Action::StashDrop => self.stashes.drop.display(),
            Action::CherryPick => self.history.cherry_pick.display(),
            Action::Revert => self.history.revert.display(),
            Action::Merge => self.merge.display(),
            Action::Rebase => self.rebase.display(),
            Action::Continue => self.continue_op.display(),
            Action::Abort => self.abort.display(),
            Action::Discard => self.changes.discard.display(),
            Action::ToggleFiles => self.toggle_files.display(),
            Action::ToggleSide => self.changes.toggle_side.display(),
            Action::ToggleStructural => self.diff.toggle_structural.display(),
            Action::ToggleSplit => self.diff.toggle_split.display(),
            Action::Copy => self.copy.display(),
            Action::Refresh => self.refresh.display(),
            Action::CompareSelected => self.history.compare_selected.display(),
            Action::FollowParent => self.history.follow_parent.display(),
            Action::FollowChild => self.history.follow_child.display(),
            Action::PinCommit => self.history.pin_commit.display(),
            Action::LoadMore => self.history.load_more.display(),
        }
    }

    pub fn needs_enhanced_keys(&self, workspace: Workspace, focus: Focus) -> bool {
        if workspace == Workspace::Changes && focus == Focus::Navigator {
            return true;
        }
        let workspace_needs = match workspace {
            Workspace::Changes => self.changes.uses_enhanced_keys(),
            Workspace::History => self.history.uses_enhanced_keys(),
            Workspace::Branches => self.branches.uses_enhanced_keys(),
            Workspace::Stashes => self.stashes.uses_enhanced_keys(),
            Workspace::Worktrees => self.worktrees.uses_enhanced_keys(),
            Workspace::Compare => false,
        };
        workspace_needs
            || self.diff.uses_enhanced_keys()
            || self.quit.uses_enhanced_keys()
            || self.back.uses_enhanced_keys()
            || self.leave.uses_enhanced_keys()
            || self.command_palette.uses_enhanced_keys()
            || self.search.uses_enhanced_keys()
            || self.confirm.uses_enhanced_keys()
            || self.shrink_navigator.uses_enhanced_keys()
            || self.grow_navigator.uses_enhanced_keys()
            || self.move_up.uses_enhanced_keys()
            || self.move_down.uses_enhanced_keys()
            || self.move_left.uses_enhanced_keys()
            || self.move_right.uses_enhanced_keys()
            || self.page_up.uses_enhanced_keys()
            || self.page_down.uses_enhanced_keys()
            || self.move_top.uses_enhanced_keys()
            || self.move_bottom.uses_enhanced_keys()
            || self.jump_top.uses_enhanced_keys()
            || self.jump_bottom.uses_enhanced_keys()
            || self.workspace_changes.uses_enhanced_keys()
            || self.workspace_history.uses_enhanced_keys()
            || self.workspace_branches.uses_enhanced_keys()
            || self.workspace_stashes.uses_enhanced_keys()
            || self.workspace_worktrees.uses_enhanced_keys()
            || self.workspace_compare.uses_enhanced_keys()
            || self.compare.uses_enhanced_keys()
            || self.refresh.uses_enhanced_keys()
            || self.copy.uses_enhanced_keys()
            || self.toggle_files.uses_enhanced_keys()
            || self.compose.uses_enhanced_keys()
            || self.commit.uses_enhanced_keys()
            || self.amend.uses_enhanced_keys()
            || self.fetch.uses_enhanced_keys()
            || self.pull.uses_enhanced_keys()
            || self.push.uses_enhanced_keys()
            || self.create_branch.uses_enhanced_keys()
            || self.stash_save.uses_enhanced_keys()
            || self.merge.uses_enhanced_keys()
            || self.rebase.uses_enhanced_keys()
            || self.abort.uses_enhanced_keys()
    }

    pub fn resolve_main(
        &self,
        event: KeyEvent,
        workspace: Workspace,
        focus: Focus,
        selected_is_commit: bool,
    ) -> Option<MainCommand> {
        if focus == Focus::Canvas
            && let Some(command) = resolve_tier(
                event,
                &[
                    (MainCommand::MarkLine, &self.diff.mark_line),
                    (MainCommand::SelectDown, &self.diff.select_down),
                    (MainCommand::SelectUp, &self.diff.select_up),
                    (MainCommand::PrevHunk, &self.diff.prev_hunk),
                    (MainCommand::NextHunk, &self.diff.next_hunk),
                ],
            )
        {
            return Some(command);
        }

        let workspace_match = match workspace {
            Workspace::Changes => resolve_tier(
                event,
                &[
                    (
                        MainCommand::Action(Action::ToggleStageAll),
                        &self.changes.toggle_stage_all,
                    ),
                    (
                        MainCommand::Action(Action::ToggleStage),
                        &self.changes.toggle_stage,
                    ),
                    (
                        MainCommand::Action(Action::ShowStaged),
                        &self.changes.show_staged,
                    ),
                    (
                        MainCommand::Action(Action::ShowUnstaged),
                        &self.changes.show_unstaged,
                    ),
                    (
                        MainCommand::Action(Action::StageFile),
                        &self.changes.stage_file,
                    ),
                    (
                        MainCommand::Action(Action::UnstageFile),
                        &self.changes.unstage_file,
                    ),
                    (MainCommand::Action(Action::Stage), &self.changes.stage),
                    (MainCommand::Action(Action::Unstage), &self.changes.unstage),
                    (MainCommand::Action(Action::Discard), &self.changes.discard),
                    (
                        MainCommand::Action(Action::ToggleSide),
                        &self.changes.toggle_side,
                    ),
                    (MainCommand::Action(Action::Edit), &self.changes.edit),
                ],
            ),
            Workspace::History => {
                let mut candidates: Vec<(MainCommand, &KeyBindings)> = vec![
                    (MainCommand::Action(Action::Inspect), &self.history.inspect),
                    (
                        MainCommand::Action(Action::CompareSelected),
                        &self.history.compare_selected,
                    ),
                    (
                        MainCommand::Action(Action::LoadMore),
                        &self.history.load_more,
                    ),
                    (
                        MainCommand::Action(Action::CherryPick),
                        &self.history.cherry_pick,
                    ),
                    (MainCommand::Action(Action::Revert), &self.history.revert),
                ];
                if focus == Focus::Navigator && selected_is_commit {
                    candidates.push((
                        MainCommand::Action(Action::PinCommit),
                        &self.history.pin_commit,
                    ));
                    candidates.push((
                        MainCommand::Action(Action::FollowParent),
                        &self.history.follow_parent,
                    ));
                    candidates.push((
                        MainCommand::Action(Action::FollowChild),
                        &self.history.follow_child,
                    ));
                }
                resolve_tier(event, &candidates)
            }
            Workspace::Branches => resolve_tier(
                event,
                &[
                    (MainCommand::Action(Action::Switch), &self.branches.switch),
                    (
                        MainCommand::Action(Action::RenameBranch),
                        &self.branches.rename,
                    ),
                    (
                        MainCommand::Action(Action::SetUpstream),
                        &self.branches.set_upstream,
                    ),
                    (
                        MainCommand::Action(Action::DeleteBranch),
                        &self.branches.delete,
                    ),
                ],
            ),
            Workspace::Stashes => resolve_tier(
                event,
                &[
                    (MainCommand::Action(Action::StashApply), &self.stashes.apply),
                    (MainCommand::Action(Action::StashPop), &self.stashes.pop),
                    (MainCommand::Action(Action::StashDrop), &self.stashes.drop),
                ],
            ),
            Workspace::Worktrees => resolve_tier(
                event,
                &[(MainCommand::Action(Action::Switch), &self.worktrees.switch)],
            ),
            Workspace::Compare => None,
        };
        if workspace_match.is_some() {
            return workspace_match;
        }

        if focus == Focus::Navigator
            && let Some(command) = resolve_tier(
                event,
                &[
                    (MainCommand::JumpTop, &self.jump_top),
                    (MainCommand::JumpBottom, &self.jump_bottom),
                ],
            )
        {
            return Some(command);
        }

        if let Some(command) = resolve_tier(
            event,
            &[
                (MainCommand::PrevHunk, &self.diff.prev_hunk),
                (MainCommand::NextHunk, &self.diff.next_hunk),
                (
                    MainCommand::Action(Action::ToggleSplit),
                    &self.diff.toggle_split,
                ),
                (
                    MainCommand::Action(Action::ToggleStructural),
                    &self.diff.toggle_structural,
                ),
            ],
        ) {
            return Some(command);
        }

        resolve_tier(
            event,
            &[
                (
                    MainCommand::Workspace(Workspace::Changes),
                    &self.workspace_changes,
                ),
                (
                    MainCommand::Workspace(Workspace::History),
                    &self.workspace_history,
                ),
                (
                    MainCommand::Workspace(Workspace::Branches),
                    &self.workspace_branches,
                ),
                (
                    MainCommand::Workspace(Workspace::Stashes),
                    &self.workspace_stashes,
                ),
                (
                    MainCommand::Workspace(Workspace::Worktrees),
                    &self.workspace_worktrees,
                ),
                (
                    MainCommand::Workspace(Workspace::Compare),
                    &self.workspace_compare,
                ),
                (MainCommand::Action(Action::Compare), &self.compare),
                (MainCommand::Quit, &self.quit),
                (MainCommand::Back, &self.back),
                (MainCommand::Leave, &self.leave),
                (MainCommand::CommandPalette, &self.command_palette),
                (MainCommand::Search, &self.search),
                (MainCommand::Confirm, &self.confirm),
                (MainCommand::FocusNext, &self.focus_next),
                (MainCommand::FocusPrev, &self.focus_prev),
                (MainCommand::ShrinkNavigator, &self.shrink_navigator),
                (MainCommand::GrowNavigator, &self.grow_navigator),
                (MainCommand::MoveDown, &self.move_down),
                (MainCommand::MoveUp, &self.move_up),
                (MainCommand::MoveLeft, &self.move_left),
                (MainCommand::MoveRight, &self.move_right),
                (MainCommand::PageDown, &self.page_down),
                (MainCommand::PageUp, &self.page_up),
                (MainCommand::MoveTop, &self.move_top),
                (MainCommand::MoveBottom, &self.move_bottom),
                (MainCommand::Action(Action::Refresh), &self.refresh),
                (MainCommand::Action(Action::Copy), &self.copy),
                (MainCommand::Action(Action::ToggleFiles), &self.toggle_files),
                (MainCommand::Action(Action::Compose), &self.compose),
                (MainCommand::Action(Action::Commit), &self.commit),
                (MainCommand::Action(Action::Amend), &self.amend),
                (MainCommand::Action(Action::Fetch), &self.fetch),
                (MainCommand::Action(Action::Pull), &self.pull),
                (MainCommand::Action(Action::Push), &self.push),
                (
                    MainCommand::Action(Action::CreateBranch),
                    &self.create_branch,
                ),
                (MainCommand::Action(Action::StashSave), &self.stash_save),
                (MainCommand::Action(Action::Merge), &self.merge),
                (MainCommand::Action(Action::Rebase), &self.rebase),
                (MainCommand::Action(Action::Continue), &self.continue_op),
                (MainCommand::Action(Action::Abort), &self.abort),
            ],
        )
    }
}

fn resolve_tier<T: Copy>(event: KeyEvent, candidates: &[(T, &KeyBindings)]) -> Option<T> {
    let mut best: Option<(MatchRank, T)> = None;
    for &(command, bindings) in candidates {
        if let Some(rank) = bindings.match_rank(event)
            && best.is_none_or(|(best_rank, _)| rank > best_rank)
        {
            best = Some((rank, command));
        }
    }
    best.map(|(_, command)| command)
}
