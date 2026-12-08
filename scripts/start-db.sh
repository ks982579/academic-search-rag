#!/usr/bin/env bash
# Start the SurrealDB server for academia_search in the foreground. Ctrl+C stops it.
set -euo pipefail

readonly REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
readonly ENV_FILE="$REPO_ROOT/.env"
readonly BIND_ADDRESS="127.0.0.1:8420"
readonly DATA_DIR="$HOME/.local/share/surrealdb"

fail() {
    echo "start-db: $1" >&2
    exit 1
}

[[ -f "$ENV_FILE" ]] || fail "$ENV_FILE not found. Copy .env.example to .env and fill it in."

set -a
# shellcheck source=/dev/null
source "$ENV_FILE"
set +a

[[ -n "${SURREAL_USER:-}" ]] || fail "SURREAL_USER is empty in $ENV_FILE."
[[ -n "${SURREAL_PASS:-}" ]] || fail "SURREAL_PASS is empty in $ENV_FILE."

command -v surreal > /dev/null || fail "surreal not found on PATH."

# No --username/--password flags: surreal reads the exported SURREAL_USER/SURREAL_PASS, keeping the password out of `ps`.
mkdir -p "$DATA_DIR"
echo "start-db: SurrealDB on $BIND_ADDRESS, data in $DATA_DIR"
exec surreal start --bind "$BIND_ADDRESS" "surrealkv://$DATA_DIR"
