<div align="center">

# dot-git

**Yet another responsive Git CLI**

[![Rust 1.97+](https://img.shields.io/badge/rust-1.97%2B-dea584?logo=rust&logoColor=white)](rust-toolchain.toml)
[![License: MIT](https://img.shields.io/badge/license-MIT-82d7e9)](Cargo.toml)
[![Platforms](https://img.shields.io/badge/platform-macOS%20%7C%20Linux-53667e)](Cargo.toml)
[![unsafe forbidden](https://img.shields.io/badge/unsafe-forbidden-83dca2)](src/lib.rs)

<sub><a href="#install">Install</a> · <a href="#usage">Usage</a> · <a href="#keybindings">Keybindings</a> · <a href="#configuration">Configuration</a></sub>

<img src="docs/screenshots/demo.gif" alt="dot-git's history view: a commit graph, a conventional-commit badge, the selected commit's preview and its syntax-highlighted diff" width="100%">

</div>

**dot-git** is a yet another Git CLI with some nice functionality, ergonomic behaviour, and integrations with Github.

## Installation

```sh
git clone https://github.com/fredrir/dot-git.git
cd dot-git
cargo install --path . --locked
```

## Demo

### Diff

![dot-git comparing main with a feature branch](docs/screenshots/compare.png)

### Shell completions

```sh
# zsh
mkdir -p ~/.zfunc && dot-git --completions zsh > ~/.zfunc/_dot-git

# bash
dot-git --completions bash > ~/.local/share/bash-completion/completions/dot-git

# fish
dot-git --completions fish > ~/.config/fish/completions/dot-git.fish
```

### Multi-hunk Diff

![dot-git changes view with a file tree on the left and a multi-hunk diff on the right](docs/screenshots/changes.png)

### Branches

![dot-git branches view with a branch card list and its recent commits](docs/screenshots/branches.png)

### + More

![animated tour of dot-git](docs/screenshots/demo.gif)

## Keybinds (WiP)

### Main view

| Key | Action |
| --- | --- |
| `1` … `6` | Changes, History, Branches, Stashes, Worktrees, Compare |
| `Tab` / `Shift+Tab` | Cycle pane focus |
| `:` / `?` / `Ctrl+P` | Open the command palette (also the searchable key reference) |
| `/` | Search the current list |
| `y` | Copy the selected path, branch, stash ref or short commit hash |
| `Ctrl+R` | Refresh the repository and re-read diff settings |
| `Ctrl+←` / `Ctrl+→` | Shrink or grow the navigator |
| `Ctrl+G` / `Ctrl+Enter` | Continue an in-progress merge, rebase, cherry-pick or revert |
| `Esc` | Dismiss toast, clear marks, clear search, leave commit/branch, then quit |
| `q` / `Ctrl+C` | Quit when no Git operation is running |

### Changes

| Key | Action |
| --- | --- |
| `Space` | Stage/unstage the selected file or directory |
| `Shift+Space` | Stage all changes, or unstage all if nothing is unstaged |
| `S` / `U` | Stage or unstage the whole file or directory |
| `s` / `u` | Filter to staged / unstaged files |
| `d` | Unstage a staged file, or discard unstaged changes after confirmation |
| `b` | Switch between the unstaged and staged diff |
| `v` | Toggle changed files / full file explorer |
| `[` / `]` | Previous / next hunk |
| `Space` (in diff) | Mark the changed line under the cursor |
| `Shift+↓` / `Shift+↑` | Walk the diff and mark changed lines |
| `: stage` / `: unstage` | Stage/unstage the current hunk, or the marked lines |
| `t` / `D` | Unified or split diff / structural diff with difftastic |
| `e` | Open the selected path in `$GIT_EDITOR` |
| `c` / `C` / `a` | Compose commit / commit in Git's editor / amend |
| `f` / `p` / `P` | Fetch / pull / push |
| `z` | Stash tracked and untracked changes |
| `n` | Create a branch |

### History

| Key | Action |
| --- | --- |
| `Enter` | Open the selected commit |
| `i` | Inspect the full commit message |
| `Space` | Pin/unpin the commit as the comparison base |
| `=` | Compare the selection with the pinned base (or `HEAD`) |
| `[` / `]` | Follow the selected commit's first parent / child |
| `+` | Load more history |
| `x` / `r` | Cherry-pick / revert the selected commit |
| `m` / `R` | Merge the selection / rebase onto it |

### Branches

| Key | Action |
| --- | --- |
| `Enter` | Open the branch: file tree, per-file line stats and commits |
| `v` | Toggle changed files / full file explorer |
| `s` | Switch to the selected branch |
| `n` | Create a branch, optionally from the selected one |
| `r` / `u` | Rename the branch / set or clear its upstream |
| `d` | Delete the branch, with confirmation |
| `P` / `p` | Push / pull the selected branch |
| `m` / `R` | Merge the selection / rebase onto it |

### Stashes and Worktrees

| Key | Action |
| --- | --- |
| `Enter` | Focus the selected stash diff, or open a worktree |
| `s` | Apply the stash, or switch to a worktree |
| `p` | Pop the selected stash |
| `d` | Drop the selected stash, with confirmation |
| `y` | Copy the stash ref or worktree path |

### Dialogs

| Key | Action |
| --- | --- |
| `Enter` | Confirm, submit, copy a field, or open the GitHub link |
| `Esc` | Cancel or close |
| `Shift+Enter` | New line in the commit composer |
| `Ctrl+Z` / `Ctrl+Shift+Z` | Undo / redo in the commit composer |
| `PageUp` / `PageDown` | Page through long messages, errors and confirmations |

### Optional Integrations

- **Images:**
  - iTerm2
- **Diff:**
  - [`delta`](https://github.com/dandavison/delta)
  - [`difft`](https://github.com/Wilfred/difftastic)
- **Remote:**
  - `gh`
  - `curl`
- **OS:**
  - `open` / `xdg-open`

## Configuration



dot-git is of course configurable, and be configured trough `$XDG_CONFIG_HOME/dot-git/config.json`. Full config-reference can be found in [`config.default.json`](./config.default.json).

Example config (`~/.config/dot-git/config.json`):
```json
{
  "$schema": "./config.schema.json",
  "keybinds": {
    "quit": ["q", "ctrl+c"],
    "changes": {
      "stage_file": "s",
      "discard": { "key": "d", "ignore_case": true }
    }
  }
}
```

JSON Schema lives in [`config.schema.json`](./config.schema.json). You can also print either from the CLI:

A JSON-schema for the config can also be optionally trough:
```sh
dot-git --schema > ~/.config/dot-git/config.schema.json
```

## MIT License

[MIT License](./LICENSE)