use std::ops::Range;

use super::*;

impl App {
    pub(super) fn batchable_input(&self, waited: &crate::terminal::Waited) -> bool {
        match waited {
            crate::terminal::Waited::Event(Event::Mouse(MouseEvent {
                kind:
                    MouseEventKind::Moved
                    | MouseEventKind::ScrollUp
                    | MouseEventKind::ScrollDown
                    | MouseEventKind::ScrollLeft
                    | MouseEventKind::ScrollRight,
                ..
            })) => true,
            crate::terminal::Waited::Event(Event::Key(key))
                if self.dialog.as_ref().and_then(Dialog::editor).is_some() =>
            {
                !self.config.keybinds.dialogs.close.matches(*key)
                    && !self.config.keybinds.dialogs.confirm.matches(*key)
            }
            crate::terminal::Waited::Event(Event::Key(key))
                if self.dialog.is_none() && self.view.focus == Focus::Navigator =>
            {
                let selected_is_commit = matches!(self.selected(), Some(Target::Commit(_)));
                matches!(
                    self.config.keybinds.resolve_main(
                        *key,
                        self.view.workspace,
                        self.view.focus,
                        selected_is_commit,
                    ),
                    Some(
                        crate::config::MainCommand::MoveUp
                            | crate::config::MainCommand::MoveDown
                            | crate::config::MainCommand::PageUp
                            | crate::config::MainCommand::PageDown
                            | crate::config::MainCommand::MoveTop
                            | crate::config::MainCommand::MoveBottom
                    )
                )
            }
            _ => false,
        }
    }

    pub(super) fn available_actions(
        &self,
        query: &str,
    ) -> Vec<&'static crate::actions::Definition> {
        ACTIONS
            .iter()
            .filter(|definition| {
                let available = match definition.action {
                    Action::Inspect => self.history.current().is_some(),
                    Action::Commit | Action::Compose => self.staged_count > 0,
                    Action::Stage
                    | Action::Unstage
                    | Action::StageFile
                    | Action::UnstageFile
                    | Action::ToggleStage
                    | Action::ToggleStageAll
                    | Action::Discard
                    | Action::ShowStaged
                    | Action::ShowUnstaged
                    | Action::ToggleSide => self.view.workspace == Workspace::Changes,
                    Action::ToggleFiles => {
                        self.view.workspace == Workspace::Changes || self.branches.open.is_some()
                    }
                    Action::DeleteBranch => {
                        self.focused_branch().is_some_and(|branch| !branch.current)
                    }
                    Action::RenameBranch | Action::SetUpstream => {
                        self.focused_branch().is_some_and(|branch| !branch.remote)
                    }
                    Action::StashApply | Action::StashPop | Action::StashDrop => {
                        matches!(self.selected(), Some(Target::Stash(..)))
                    }
                    Action::CherryPick
                    | Action::Revert
                    | Action::CompareSelected
                    | Action::FollowParent
                    | Action::FollowChild
                    | Action::PinCommit => matches!(self.selected(), Some(Target::Commit(_))),
                    Action::Switch => {
                        self.branch_target().is_some()
                            || matches!(self.selected(), Some(Target::Worktree(_)))
                    }
                    Action::Continue | Action::Abort => self.snapshot.operation.is_some(),
                    Action::LoadMore => self.view.workspace == Workspace::History,
                    Action::Edit => self.view.workspace == Workspace::Changes,
                    _ => true,
                };
                available
                    && definition
                        .label
                        .to_lowercase()
                        .contains(&query.to_lowercase())
            })
            .collect()
    }

    pub(super) fn key(
        &mut self,
        key: KeyEvent,
        terminal: &mut Option<crate::session::Session>,
        signals: &mut Option<crate::terminal::SignalGuard>,
    ) -> Result<(), String> {
        if key.kind == KeyEventKind::Release {
            return Ok(());
        }
        self.view.nav_hovered = None;
        self.view.path_hovered = None;
        if !matches!(key.code, KeyCode::Modifier(_)) {
            self.scroll.stop();
            self.reset_scrollbar();
            self.view.overlay_scroll.editor_manual = false;
            self.view.overlay_scroll.commands_manual = false;
        }
        self.dirty = true;
        if self.dialog.is_some() {
            return self.dialog_key(key, terminal, signals);
        }
        if self.config.keybinds.back.matches(key) && self.notification.take().is_some() {
            return Ok(());
        }
        let selected_is_commit = matches!(self.selected(), Some(Target::Commit(_)));
        let command = self
            .config
            .keybinds
            .resolve_main(
                key,
                self.view.workspace,
                self.view.focus,
                selected_is_commit,
            )
            .or_else(|| {
                (key.code == KeyCode::Char('h') && key.modifiers == KeyModifiers::CONTROL)
                    .then(|| {
                        self.config.keybinds.resolve_main(
                            KeyEvent::new(KeyCode::Backspace, KeyModifiers::NONE),
                            self.view.workspace,
                            self.view.focus,
                            selected_is_commit,
                        )
                    })
                    .flatten()
            });
        let Some(command) = command else {
            return Ok(());
        };
        use crate::config::MainCommand;
        match command {
            MainCommand::Workspace(workspace) => self.workspace(workspace),
            MainCommand::Quit => {
                if self.operation.is_none() {
                    self.quit = true;
                } else {
                    self.note("An operation is still running");
                }
            }
            MainCommand::Back => {
                if !self.marked.is_empty() {
                    self.marked.clear();
                } else if !self.query.is_empty() {
                    self.query.clear();
                    self.rebuild();
                    self.load_content(true);
                } else if self.history_commit.is_some() {
                    self.leave_commit();
                } else if self.branches.open.is_some() {
                    self.leave_branch();
                } else if self.operation.is_none() {
                    self.quit = true;
                } else {
                    self.note("An operation is still running");
                }
            }
            MainCommand::Leave => {
                if self.history_commit.is_some() {
                    self.leave_commit();
                } else {
                    self.leave_branch();
                }
            }
            MainCommand::CommandPalette => self.open_actions(),
            MainCommand::Search => self.prompt(Prompt::Search, "Search", &self.query.clone()),
            MainCommand::Confirm => {
                if key.kind != KeyEventKind::Repeat {
                    return self.enter(terminal, signals);
                }
            }
            MainCommand::FocusNext => self.cycle_focus(false),
            MainCommand::FocusPrev => self.cycle_focus(true),
            MainCommand::ShrinkNavigator => {
                self.view.nav_width = self.view.nav_width.saturating_sub(2).max(18);
            }
            MainCommand::GrowNavigator => {
                self.view.nav_width = self.view.nav_width.saturating_add(2);
            }
            MainCommand::MoveDown => self.move_cursor(1, false),
            MainCommand::MoveUp => self.move_cursor(-1, false),
            MainCommand::SelectDown => self.move_cursor(1, true),
            MainCommand::SelectUp => self.move_cursor(-1, true),
            MainCommand::MoveLeft => self.horizontal_navigation(false, terminal, signals)?,
            MainCommand::MoveRight => self.horizontal_navigation(true, terminal, signals)?,
            MainCommand::PageDown => self.page_navigation(true),
            MainCommand::PageUp => self.page_navigation(false),
            MainCommand::MoveTop => self.move_to_edge(false),
            MainCommand::MoveBottom => self.move_to_edge(true),
            MainCommand::JumpTop => self.jump_navigator_edge(false),
            MainCommand::JumpBottom => self.jump_navigator_edge(true),
            MainCommand::PrevHunk => self.jump_hunk(false),
            MainCommand::NextHunk => self.jump_hunk(true),
            MainCommand::MarkLine => self.mark_current(false),
            MainCommand::Action(action) => {
                if key.kind == KeyEventKind::Repeat
                    && matches!(
                        action,
                        Action::ToggleStage
                            | Action::ToggleStageAll
                            | Action::ShowStaged
                            | Action::ShowUnstaged
                    )
                {
                    return Ok(());
                }
                return self.action(action, terminal, signals);
            }
        }
        Ok(())
    }

    fn jump_navigator_edge(&mut self, end: bool) {
        let edge = if !end {
            0
        } else if self.history_incomplete() {
            usize::MAX
        } else {
            self.entries.len().saturating_sub(1)
        };
        self.move_to_edge(if self.view.selected == edge {
            !end
        } else {
            end
        });
    }

    fn page_navigation(&mut self, down: bool) {
        if self.branch_panel_focused() {
            let page = self.geometry.as_ref().map_or(5, |geometry| {
                (geometry.branch_commits.len().saturating_sub(1)).max(1) as isize
            });
            self.move_branch_cursor(if down { page } else { -page });
            return;
        }
        if self.view.focus != Focus::Navigator
            && self
                .geometry
                .as_ref()
                .is_some_and(|geometry| geometry.commit_height > 0)
        {
            self.page_scroll(view::ScrollRegion::Canvas, down);
            return;
        }
        if self.view.focus == Focus::CommitDetails {
            self.page_scroll(view::ScrollRegion::CommitDetails, down);
            return;
        }
        let page = if self.view.focus == Focus::Navigator {
            self.geometry.as_ref().map_or(15, |geometry| {
                geometry.nav_items.len().saturating_sub(1).max(1) as isize
            })
        } else {
            15
        };
        self.move_cursor(if down { page } else { -page }, false);
    }

    fn cycle_focus(&mut self, backwards: bool) {
        let panes: &[Focus] = if self.history.current().is_some() || self.branches.open.is_some() {
            &[Focus::Navigator, Focus::CommitDetails, Focus::Canvas]
        } else {
            &[Focus::Navigator, Focus::Canvas]
        };
        let index = panes
            .iter()
            .position(|focus| *focus == self.view.focus)
            .unwrap_or(0);
        self.view.focus =
            panes[(index + if backwards { panes.len() - 1 } else { 1 }) % panes.len()];
        self.view.commit_field = self.view.commit_field.min(self.commit_field_count() - 1);
    }

    fn horizontal_navigation(
        &mut self,
        right: bool,
        terminal: &mut Option<crate::session::Session>,
        signals: &mut Option<crate::terminal::SignalGuard>,
    ) -> Result<(), String> {
        match self.view.focus {
            Focus::Navigator => {
                if right {
                    if matches!(self.selected(), Some(Target::Commit(_))) {
                        return self.enter(terminal, signals);
                    }
                    self.view.focus = Focus::Canvas;
                    return Ok(());
                }
                let root = self.entries.get(self.view.selected).is_some_and(|entry| {
                    entry.item.depth == 0 && entry.item.kind == NavKind::Folder
                });
                if !root && self.collapse_selected() {
                    return Ok(());
                }
            }
            Focus::Canvas if right && self.view.workspace == Workspace::History => {}
            Focus::Canvas => {
                if self.scroll_canvas_horizontal(if right { 8 } else { -8 }) {
                    return Ok(());
                }
                if !right {
                    self.view.focus = Focus::Navigator;
                    return Ok(());
                }
            }
            Focus::CommitDetails => {
                let docked = self.history_commit.is_some() || self.branches.open.is_some();
                if docked && right {
                    self.view.focus = Focus::Canvas;
                    return Ok(());
                }
                if !docked && !right {
                    self.view.focus = Focus::Navigator;
                    return Ok(());
                }
            }
        }
        let index = Workspace::ALL
            .iter()
            .position(|workspace| *workspace == self.view.workspace)
            .unwrap_or(0);
        let next =
            (index + if right { 1 } else { Workspace::ALL.len() - 1 }) % Workspace::ALL.len();
        self.workspace(Workspace::ALL[next]);
        self.view.focus = if right {
            Focus::Navigator
        } else {
            Focus::Canvas
        };
        Ok(())
    }

    pub(super) fn canvas_horizontal_limit(&self) -> usize {
        self.geometry
            .as_ref()
            .and_then(|geometry| {
                let width = geometry.canvas.width;
                if let Some(text) = &self.structural {
                    Some(view::text_horizontal_limit(text.lines(), width))
                } else if let Some(diff) = &self.diff {
                    Some(view::configured_diff_horizontal_limit(
                        diff,
                        width,
                        self.view.split,
                        self.diff_config(),
                    ))
                } else if !self.text.is_empty() {
                    Some(view::text_horizontal_limit(
                        self.text.iter().map(String::as_str),
                        width,
                    ))
                } else {
                    None
                }
            })
            .unwrap_or(0)
    }

    fn scroll_canvas_horizontal(&mut self, amount: isize) -> bool {
        let previous = self.view.horizontal;
        self.view.horizontal = previous
            .saturating_add_signed(amount)
            .min(self.canvas_horizontal_limit());
        previous != self.view.horizontal
    }

    pub(super) fn move_cursor(&mut self, amount: isize, select: bool) {
        if self.branch_panel_focused() {
            self.move_branch_cursor(amount);
            return;
        }
        if self.view.focus == Focus::CommitDetails {
            self.view.commit_manual_scroll = false;
            self.view.commit_field = (self.view.commit_field as isize + amount)
                .rem_euclid(self.commit_field_count() as isize)
                as usize;
            return;
        }
        if self.view.focus == Focus::Navigator {
            self.view.nav_manual_scroll = false;
            let old = self.view.selected;
            let last = self.entries.len().saturating_sub(1);
            if amount == -1 && old == 0 && self.defer_history_end() {
                return;
            }
            self.history_end = false;
            self.view.selected = match (amount, old) {
                (-1, 0) => last,
                (1, index) if index >= last => 0,
                _ => old.saturating_add_signed(amount).min(last),
            };
            if old != self.view.selected {
                self.load_content(true);
            }
        } else {
            if !select && matches!(amount, -1 | 1) && self.has_diff_hunks() {
                self.navigate_hunk(amount > 0);
                return;
            }
            if select {
                self.mark_current(true);
            }
            self.view.diff_cursor = self.view.diff_cursor.saturating_add_signed(amount);
            self.clamp_cursor();
            if select {
                self.mark_current(true);
            }
            self.follow_canvas_cursor();
        }
    }

    fn move_to_edge(&mut self, end: bool) {
        if self.branch_panel_focused() {
            self.view.branch_cursor = 0;
            self.move_branch_cursor(if end { isize::MAX } else { 0 });
            return;
        }
        if self.view.focus == Focus::Canvas
            && self
                .geometry
                .as_ref()
                .is_some_and(|geometry| geometry.commit_height > 0)
        {
            self.canvas_edge(end);
            return;
        }
        if self.view.focus == Focus::CommitDetails {
            self.view.commit_manual_scroll = false;
            self.view.commit_field = if end {
                self.commit_field_count() - 1
            } else {
                0
            };
            return;
        }
        if self.view.focus == Focus::Navigator {
            self.view.nav_manual_scroll = false;
            if end && self.defer_history_end() {
                return;
            }
            self.history_end = false;
            let old = self.view.selected;
            self.view.selected = if end {
                self.entries.len().saturating_sub(1)
            } else {
                0
            };
            if old != self.view.selected {
                self.load_content(true);
            }
        } else {
            self.view.diff_cursor = if end && self.has_diff_hunks() {
                self.row_map
                    .iter()
                    .rposition(view::DiffRow::is_hunk_header)
                    .unwrap_or(0)
            } else if end {
                self.row_map
                    .len()
                    .max(self.content_line_count)
                    .saturating_sub(1)
            } else {
                0
            };
            if self.has_diff_hunks() {
                self.view.diff_offset = self.view.diff_cursor;
            }
            self.follow_canvas_cursor();
        }
    }

    fn defer_history_end(&mut self) -> bool {
        self.history_end = self.history_incomplete();
        if self.history_end {
            self.note("Loading the rest of the history");
        }
        self.history_end
    }

    fn follow_canvas_cursor(&mut self) {
        self.view.canvas_manual_scroll = false;
        let inline_commit = self
            .geometry
            .as_ref()
            .is_some_and(|geometry| geometry.commit_height > 0);
        let height = self.geometry.as_ref().map_or(1, |geometry| {
            usize::from(if inline_commit {
                geometry.canvas_viewport.height
            } else {
                geometry.canvas.height
            })
            .max(1)
        });
        if self.view.diff_cursor < self.view.diff_offset {
            self.view.diff_offset = self.view.diff_cursor;
        } else if self.view.diff_cursor >= self.view.diff_offset.saturating_add(height) {
            self.view.diff_offset = self.view.diff_cursor + 1 - height;
        }
        self.view.diff_offset = self.view.diff_offset.min(
            self.row_map
                .len()
                .max(self.content_line_count)
                .saturating_sub(height),
        );
        if inline_commit {
            self.view.commit_manual_scroll = true;
            self.view.commit_offset = self
                .geometry
                .as_ref()
                .map_or(0, |geometry| geometry.commit_height)
                + self.view.diff_offset;
        }
    }

    pub(super) fn mark_current(&mut self, add: bool) {
        if self.structural.is_some() {
            return;
        }
        let Some(row) = self.row_map.get(self.view.diff_cursor).copied() else {
            return;
        };
        let ids: Vec<_> = [row.line, row.right_line]
            .into_iter()
            .flatten()
            .filter(|id| self.changed_lines.contains(id))
            .collect();
        let remove = !add && ids.iter().all(|id| self.marked.contains(id));
        for id in ids {
            if remove {
                self.marked.remove(&id);
            } else {
                self.marked.insert(id);
            }
        }
    }

    fn has_diff_hunks(&self) -> bool {
        self.structural.is_none() && !self.row_map.is_empty()
    }

    fn navigate_hunk(&mut self, forward: bool) {
        let Some(current) = self.row_map.get(self.view.diff_cursor) else {
            return;
        };
        let rows = self.hunk_rows(current.hunk);
        let height = self
            .geometry
            .as_ref()
            .map_or(self.row_map.len(), |geometry| {
                let commit_rows = geometry
                    .commit_height
                    .saturating_sub(self.view.commit_offset);
                (usize::from(geometry.canvas.height) + commit_rows)
                    .min(usize::from(geometry.canvas_viewport.height))
                    .max(1)
            });
        let step = height.saturating_sub(2).max(1);
        let offset = self.view.diff_offset;
        let (cursor, offset) = if forward {
            if rows.end > offset.saturating_add(height) {
                match centered_offset(&rows, height) {
                    Some(centered) => (rows.start, centered),
                    None => {
                        let paged = offset
                            .saturating_add(step)
                            .min(rows.end - height)
                            .max(rows.start);
                        (paged, paged)
                    }
                }
            } else if rows.end < self.row_map.len() {
                let next = self.hunk_rows(self.row_map[rows.end].hunk);
                (
                    next.start,
                    centered_offset(&next, height).unwrap_or(next.start),
                )
            } else {
                return;
            }
        } else if offset > rows.start {
            match centered_offset(&rows, height) {
                Some(centered) => (rows.start, centered),
                None => {
                    let paged = offset.saturating_sub(step).max(rows.start);
                    (paged, paged)
                }
            }
        } else if let Some(previous) = rows.start.checked_sub(1) {
            let previous = self.hunk_rows(self.row_map[previous].hunk);
            match centered_offset(&previous, height) {
                Some(centered) => (previous.start, centered),
                None => (previous.end - height, previous.end - height),
            }
        } else {
            return;
        };
        self.view.diff_cursor = cursor;
        self.view.diff_offset = offset;
        self.follow_canvas_cursor();
    }

    fn hunk_rows(&self, hunk: usize) -> Range<usize> {
        self.row_map.partition_point(|row| row.hunk < hunk)
            ..self.row_map.partition_point(|row| row.hunk <= hunk)
    }

    pub(super) fn jump_hunk(&mut self, forward: bool) {
        if !self.has_diff_hunks() {
            return;
        }
        let rows = &self.row_map;
        let cursor = self.view.diff_cursor;
        let index = if forward {
            rows.iter()
                .enumerate()
                .find(|(index, row)| *index > cursor && row.is_hunk_header())
                .map(|(index, _)| index)
        } else {
            rows.iter()
                .enumerate()
                .rev()
                .find(|(index, row)| *index < cursor && row.is_hunk_header())
                .map(|(index, _)| index)
        };
        if let Some(index) = index {
            self.view.diff_cursor = index;
            self.view.diff_offset = index;
            self.view.focus = Focus::Canvas;
            self.follow_canvas_cursor();
        }
    }

    pub(super) fn toggle_folder(&mut self) {
        if let Some(Target::Path(path, true)) = self.selected().cloned() {
            let expanded = self.tree_collapsed().contains(&path);
            self.set_folder_expanded(path, expanded);
        }
    }

    pub(super) fn leave_commit(&mut self) {
        if self.history_commit.is_some()
            && let Some(origin) = self.branches.origin.take()
        {
            self.return_to_branch(origin);
            return;
        }
        if let Some(oid) = self.history_commit.take() {
            self.view.nav_manual_scroll = false;
            self.rebuild();
            if let Some(index) = self
                .entries
                .iter()
                .position(|entry| entry.target == Target::Commit(oid.clone()))
            {
                self.view.selected = index;
            }
            self.view.focus = Focus::Navigator;
            self.load_content(true);
        }
    }

    pub(super) fn collapse_selected(&mut self) -> bool {
        match self.selected().cloned() {
            Some(Target::Path(path, true))
                if self.query.is_empty() && !self.tree_collapsed().contains(&path) =>
            {
                self.set_folder_expanded(path, false);
                return true;
            }
            Some(Target::Path(path, _)) => {
                if let Some(index) = path.ancestors().skip(1).find_map(|parent| {
                    self.entries
                        .iter()
                        .position(|entry| entry.target == Target::Path(parent.to_owned(), true))
                }) {
                    self.view.selected = index;
                    self.load_content(true);
                    return true;
                }
            }
            _ => {}
        }
        false
    }

    pub(super) fn mouse(&mut self, event: MouseEvent) {
        if matches!(
            event.kind,
            MouseEventKind::ScrollDown
                | MouseEventKind::ScrollUp
                | MouseEventKind::ScrollLeft
                | MouseEventKind::ScrollRight
        ) {
            self.wheel(event);
            return;
        }
        if event.kind != MouseEventKind::Moved {
            self.scroll.stop();
        }
        let point = ratatui::layout::Position::new(event.column, event.row);
        if self.scrollbar_mouse(event) {
            return;
        }
        if self.dialog.is_some() {
            if self.dragging
                || self.view.divider_hovered
                || self.view.nav_hovered.is_some()
                || self.view.path_hovered.is_some()
            {
                self.dragging = false;
                self.view.nav_hovered = None;
                self.view.path_hovered = None;
                self.view.divider_hovered = false;
                self.view.divider_hover_row = None;
                self.dirty = true;
            }
            if event.kind == MouseEventKind::Down(MouseButton::Left)
                && let Some(geometry) = &self.geometry
            {
                if geometry
                    .overlay_close
                    .is_some_and(|area| area.contains(point))
                {
                    self.dialog = None;
                    self.dirty = true;
                } else if matches!(self.dialog, Some(Dialog::Confirm { .. }))
                    && geometry
                        .overlay_confirm
                        .is_some_and(|area| area.contains(point))
                {
                    self.confirm_active_dialog();
                    self.dirty = true;
                }
            }
            return;
        }
        if event.kind == MouseEventKind::Moved {
            let hovered = self.dragging
                || self
                    .geometry
                    .as_ref()
                    .and_then(|geometry| geometry.divider_hit)
                    .is_some_and(|area| area.contains(point));
            let hover_row = hovered.then_some(event.row);
            let nav_hovered = self.geometry.as_ref().and_then(|geometry| {
                if hovered || !geometry.nav.contains(point) {
                    return None;
                }
                let index = geometry
                    .nav_items
                    .iter()
                    .find(|(_, area)| area.contains(point))?
                    .0;
                self.entries
                    .get(index)
                    .filter(|entry| !entry.item.disabled)
                    .map(|_| index)
            });
            let path_hovered = self.geometry.as_ref().and_then(|geometry| {
                if hovered {
                    return None;
                }
                geometry
                    .path_links
                    .iter()
                    .find(|link| link.rect.contains(point))
                    .cloned()
            });
            if self.view.divider_hovered != hovered
                || self.view.divider_hover_row != hover_row
                || self.view.nav_hovered != nav_hovered
                || self.view.path_hovered != path_hovered
            {
                self.view.divider_hovered = hovered;
                self.view.divider_hover_row = hover_row;
                self.view.nav_hovered = nav_hovered;
                self.view.path_hovered = path_hovered;
                self.dirty = true;
            }
            return;
        }
        let Some(geometry) = self.geometry.clone() else {
            return;
        };
        match event.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                self.view.nav_hovered = None;
                if let Some((workspace, _)) =
                    geometry.tabs.iter().find(|(_, area)| area.contains(point))
                {
                    self.workspace(*workspace);
                } else if let Some((side, _)) = geometry
                    .diff_sides
                    .iter()
                    .find(|(_, area)| area.contains(point))
                {
                    self.select_diff_side(*side);
                } else if geometry
                    .divider_hit
                    .is_some_and(|area| area.contains(point))
                {
                    let now = Instant::now();
                    if self
                        .divider_click
                        .take()
                        .is_some_and(|last| now.duration_since(last) < DOUBLE_CLICK)
                    {
                        self.view.nav_width = default_nav_width(self.view.workspace);
                        if self.structure_enabled {
                            self.load_content(false);
                        }
                    } else {
                        self.divider_click = Some(now);
                        self.dragging = true;
                        self.view.divider_hovered = true;
                        self.view.divider_hover_row = Some(event.row);
                        self.drag_offset = i16::try_from(
                            i32::from(event.column)
                                - i32::from(geometry.divider_x.unwrap_or(event.column)),
                        )
                        .unwrap_or(0);
                    }
                } else if let Some(&(index, _)) = geometry
                    .branch_commits
                    .iter()
                    .find(|(_, area)| area.contains(point))
                {
                    let focus = if self.branches.open.is_some() {
                        Focus::CommitDetails
                    } else {
                        Focus::Canvas
                    };
                    let again = self.view.focus == focus && self.view.branch_cursor == index;
                    self.view.focus = focus;
                    self.view.branch_cursor = index;
                    if again {
                        self.open_branch_commit();
                    }
                } else if let Some((field, _)) = geometry
                    .commit_fields
                    .iter()
                    .find(|(_, area)| area.contains(point))
                {
                    self.view.focus = Focus::CommitDetails;
                    self.view.commit_manual_scroll = false;
                    self.view.commit_field = *field;
                } else if geometry.commit_details.contains(point) {
                    self.view.focus = Focus::CommitDetails;
                } else if geometry.commit_subject.contains(point) {
                    self.inspect_commit();
                } else if geometry.nav.contains(point) {
                    let Some(&(index, _)) = geometry
                        .nav_items
                        .iter()
                        .find(|(_, area)| area.contains(point))
                    else {
                        return;
                    };
                    if self
                        .entries
                        .get(index)
                        .is_some_and(|entry| entry.item.disabled)
                    {
                        return;
                    }
                    self.view.focus = Focus::Navigator;
                    self.view.nav_manual_scroll = false;
                    self.history_end = false;
                    if index < self.entries.len() {
                        let disclosure = geometry
                            .nav_disclosures
                            .iter()
                            .any(|(row, area)| *row == index && area.contains(point));
                        let was_selected = self.view.selected == index;
                        self.view.selected = index;
                        if (disclosure || was_selected)
                            && matches!(self.selected(), Some(Target::Path(_, true)))
                        {
                            self.toggle_folder();
                            if !was_selected {
                                self.load_content(true);
                            }
                        } else {
                            self.load_content(true);
                        }
                    }
                } else if let Some(link) = geometry
                    .path_links
                    .iter()
                    .find(|link| link.rect.contains(point))
                    .cloned()
                {
                    self.copy_text(link.path);
                } else if geometry.canvas.contains(point) {
                    self.view.focus = Focus::Canvas;
                    self.view.canvas_manual_scroll = false;
                    self.view.diff_cursor =
                        self.view.diff_offset + usize::from(event.row - geometry.canvas.y);
                    self.clamp_cursor();
                }
            }
            MouseEventKind::Drag(MouseButton::Left) if self.dragging => {
                self.divider_click = None;
                self.view.nav_width = (i32::from(event.column)
                    - i32::from(geometry.body.x)
                    - i32::from(self.drag_offset))
                .clamp(
                    22,
                    i32::from(geometry.body.width.saturating_sub(32).max(22)),
                ) as u16;
                self.view.divider_hovered = true;
                self.view.divider_hover_row = Some(event.row);
            }
            MouseEventKind::Up(MouseButton::Left) => {
                if self.dragging && self.structure_enabled {
                    self.load_content(false);
                }
                self.dragging = false;
                self.view.divider_hovered = geometry
                    .divider_hit
                    .is_some_and(|area| area.contains(point));
                self.view.divider_hover_row = self.view.divider_hovered.then_some(event.row);
            }
            _ => {}
        }
        self.dirty = true;
    }

    pub(super) fn paste(&mut self, text: &str) {
        self.view.overlay_scroll.editor_manual = false;
        self.view.overlay_scroll.commands_manual = false;
        if let Some(Dialog::Compose { editor, .. }) = &mut self.dialog {
            editor.paste(text);
        } else if let Some(Dialog::Input { editor, .. }) = &mut self.dialog {
            editor::paste_single_line(editor, text);
        } else if let Some(Dialog::Actions { editor, selected }) = &mut self.dialog {
            editor::paste_single_line(editor, text);
            *selected = 0;
        }
        if let Some(Dialog::Input {
            prompt: Prompt::Search,
            editor,
            ..
        }) = &self.dialog
            && self.query != editor.as_str()
        {
            self.query = editor.as_str().to_owned();
            self.rebuild();
            self.load_content(true);
        }
        self.dirty = true;
    }
}

fn centered_offset(rows: &Range<usize>, height: usize) -> Option<usize> {
    (rows.len() <= height).then(|| rows.start.saturating_sub((height - rows.len()) / 2))
}
