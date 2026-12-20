#!/usr/bin/env bash
set -euo pipefail

src=$(cd "$(dirname "$0")" && pwd)
case "${1:-}" in
  project)
    root=${2:?Pass the target project directory}
    [[ -d "$root" ]] || { echo "Project directory missing" >&2; exit 1; }
    skill="$(cd "$root" && pwd)/.agents/skills/rosemary"
    bin="$skill/bin"
    ;;
  global)
    skill="$HOME/.agents/skills/rosemary"
    bin="${CARGO_HOME:-$HOME/.cargo}/bin"
    ;;
  *) echo "Usage: bash install.sh project DIRECTORY | global" >&2; exit 2 ;;
esac
exe="$bin/rosemary-cli"
for path in "$skill" "$exe"; do
  if [[ -e "$path" || -L "$path" ]]; then
    echo "Already exists, leaving untouched: $path" >&2
    exit 1
  fi
done
cargo build --manifest-path "$src/Cargo.toml" --target-dir "$src/target" --release --locked
mkdir -p "$(dirname "$skill")"
mkdir "$skill"
mkdir -p "$bin"
cp -R "$src/skills/rosemary/." "$skill/"
if [[ "$1" == project ]]; then
  printf '/bin/\n' > "$skill/.gitignore"
fi
install -m 755 "$src/target/release/rosemary-cli" "$exe"
"$exe" --version
printf 'Skill: %s\nCLI: %s\n' "$skill" "$exe"
