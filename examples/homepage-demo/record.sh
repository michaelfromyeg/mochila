#!/usr/bin/env bash
# Record the homepage's terminal demo (docs/assets/demo.*) in a throwaway home.
# Usage: record.sh [path to a mochila binary]. Needs vhs and ffmpeg.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
assets="$here/../../docs/assets"
mochila="${1:-$here/../../target/debug/mochila}"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

mkdir -p "$work/bin" "$work/home/code" "$work/home/.claude/skills/review" "$work/home/.claude/agents"
cp "$mochila" "$work/bin/mochila"
cp "$here/demo.tape" "$work/"
printf '# Me\n\nUse plain words. Run the tests before you say you are done.\n' > "$work/home/.claude/CLAUDE.md"
printf -- '---\nname: review\ndescription: Reviews a diff for bugs before it is committed.\n---\nRead the diff.\n' > "$work/home/.claude/skills/review/SKILL.md"
printf -- '---\nname: tester\ndescription: Runs the tests and reports what failed.\n---\nRun the tests.\n' > "$work/home/.claude/agents/tester.md"
printf '{"mcpServers":{"linear":{"type":"http","url":"https://mcp.linear.app/mcp"}}}' > "$work/home/.claude.json"

cat > "$work/rc" << 'EOF'
PS1='\[\e[38;5;173m\]$ \[\e[0m\]'
clear
EOF
# A new shell, so that ~ is the throwaway home.
cat > "$work/start.sh" << EOF
cd "$work/home/code"
exec env -i TERM=xterm-256color LANG=en_US.UTF-8 HOME="$work/home" PATH="$work/bin:/usr/bin:/bin" \\
  BASH_SILENCE_DEPRECATION_WARNING=1 bash --noprofile --rcfile "$work/rc"
EOF

cd "$work"
vhs demo.tape
cp demo.gif "$assets/demo.gif"
ffmpeg -v error -y -i demo.mp4 -an -c:v libx264 -crf 24 -preset veryslow -pix_fmt yuv420p \
  -movflags +faststart "$assets/demo.mp4"
ffmpeg -v error -y -ss 10 -i demo.mp4 -frames:v 1 "$assets/demo.png"
