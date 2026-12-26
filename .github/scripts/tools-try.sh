#!/usr/bin/env bash
# Puts Claude Code and Codex on a clean machine by their makers' own installers and shows what
# their sign-in prints where there is no screen. No account is involved: each sign-in is left
# waiting and ended. The log of a public run is public, so codes and the values in the addresses
# are struck out.
set -u

work=$(mktemp -d)
export HOME=$work
# What the server hands a tool: no screen, no terminal, no sign of a build machine.
bare() { env -i HOME="$work" PATH="$work/.local/bin:/usr/bin:/bin" BROWSER=true "$@"; }
struck() {
    sed -E 's/([?&][A-Za-z_]+=)[^&[:space:]]+/\1…/g; s/[A-Z0-9]{4}-[A-Z0-9]{4,}/XXXX-XXXXX/g' | cat -v
}
show() {
    echo "===== $*"
}

show "installers"
curl -fsSL https://claude.ai/install.sh | bash 2>&1 | tail -5
curl -fsSL https://chatgpt.com/codex/install.sh | CODEX_NON_INTERACTIVE=1 sh 2>&1 | tail -5
(cd "$work" && find .local .codex -maxdepth 6 | grep -Ev '/(node_modules|share/zsh)/' | head -40)

show "versions"
bare claude --version
bare codex --version

show "help of the sign-ins"
bare claude auth login --help
bare codex login --help

show "claude auth login, stdin piped, a wrong code after a while"
{ sleep 8; printf 'wrong-code#wrong-state\n'; sleep 15; } | bare timeout 25 claude auth login 2>&1 | struck
echo "exit ${PIPESTATUS[1]}"

show "claude auth login, stdin closed"
bare timeout 12 claude auth login </dev/null 2>&1 | struck
echo "exit ${PIPESTATUS[0]}"

show "claude auth status and logout, nobody in"
bare claude auth status 2>&1 | struck
echo "exit ${PIPESTATUS[0]}"
bare claude auth logout 2>&1 | struck
echo "exit ${PIPESTATUS[0]}"

show "codex login --device-auth, stdin closed"
bare timeout 12 codex login --device-auth </dev/null 2>&1 | struck
echo "exit ${PIPESTATUS[0]}"

show "codex login status and logout, nobody in"
bare codex login status 2>&1 | struck
echo "exit ${PIPESTATUS[0]}"
bare codex logout 2>&1 | struck
echo "exit ${PIPESTATUS[0]}"

show "no network"
bare HTTPS_PROXY=http://127.0.0.1:9 timeout 30 claude auth login </dev/null 2>&1 | struck
echo "exit ${PIPESTATUS[0]}"
bare HTTPS_PROXY=http://127.0.0.1:9 timeout 30 codex login --device-auth </dev/null 2>&1 | struck
echo "exit ${PIPESTATUS[0]}"

show "what their releases list"
curl -fsSL https://downloads.claude.ai/claude-code-releases/latest; echo
curl -fsSL "https://downloads.claude.ai/claude-code-releases/$(curl -fsSL https://downloads.claude.ai/claude-code-releases/latest)/manifest.json" |
    jq '.platforms | to_entries | map({(.key): (.value | keys)}) | add'
curl -fsSL -H "Authorization: Bearer ${GITHUB_TOKEN:?}" https://api.github.com/repos/openai/codex/releases/latest |
    jq '{tag_name, assets: [.assets[] | select(.name | test("^codex(-package)?[-_](x86_64|aarch64|SHA)")) | {name, size, digest}]}'
