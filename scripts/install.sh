#!/usr/bin/env bash
# Build academia_search in release mode, copy it to a bin dir and link the Claude Code skill.
# Usage: scripts/install.sh [--bin-dir DIR] [--skills-dir DIR]. Safe to re-run; never uses sudo.
set -euo pipefail

readonly REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
readonly BINARY_NAME="academia_search"
readonly SKILL_NAME="academia-search"
readonly SKILL_SOURCE="$REPO_ROOT/skills/$SKILL_NAME"

bin_dir="$HOME/.local/bin"
skills_dir="$HOME/.claude/skills"

fail() {
    echo "install: $1" >&2
    exit 1
}

parse_args() {
    while [[ $# -gt 0 ]]; do
        case "$1" in
            --bin-dir)
                [[ $# -ge 2 ]] || fail "--bin-dir needs a value."
                bin_dir="$2"
                shift 2
                ;;
            --skills-dir)
                [[ $# -ge 2 ]] || fail "--skills-dir needs a value."
                skills_dir="$2"
                shift 2
                ;;
            *)
                fail "unknown option: $1. Use --bin-dir DIR and --skills-dir DIR."
                ;;
        esac
    done
}

install_binary() {
    cargo build --release --manifest-path "$REPO_ROOT/Cargo.toml"
    mkdir -p "$bin_dir"
    # install replaces the file, so a running old binary does not give "Text file busy".
    install -m 755 "$REPO_ROOT/target/release/$BINARY_NAME" "$bin_dir/$BINARY_NAME"
    echo "install: binary -> $bin_dir/$BINARY_NAME"
}

refuse_real_folder_at_skill_path() {
    local link_path="$skills_dir/$SKILL_NAME"
    # Only our own symlink may be replaced; a real file or folder is the user's.
    if [[ -e "$link_path" && ! -L "$link_path" ]]; then
        fail "$link_path exists and is not a symlink. Move it away, then re-run."
    fi
}

link_skill() {
    local link_path="$skills_dir/$SKILL_NAME"
    mkdir -p "$skills_dir"
    # -n replaces our own symlink instead of linking inside the folder it points at.
    ln -sfn "$SKILL_SOURCE" "$link_path"
    echo "install: skill  -> $link_path -> $SKILL_SOURCE"
}

warn_if_bin_dir_not_on_path() {
    case ":$PATH:" in
        *":$bin_dir:"*) ;;
        *) echo "install: warning: $bin_dir is not on PATH. Add it to your shell profile." >&2 ;;
    esac
}

parse_args "$@"
refuse_real_folder_at_skill_path
install_binary
link_skill
warn_if_bin_dir_not_on_path
