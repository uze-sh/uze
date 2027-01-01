#!/bin/sh
# Asks the rules engine about the tool call that just ran and keeps its
# answer for the next model call: nothing this event answers reaches a model.
#
#   usage: after-tool <engine> <sessions-dir> <clones-file> <checkout> <pending-dir>
#
# It answers `{}` whatever happens, which is all the event takes.
printf '{}'
engine=$1 sessions=$2 clones=$3 checkout=$4 pending=$5
umask 077
JQ=${HOOK_JQ:-jq}
payload=$(cat) || exit 0
cd "$checkout" 2>/dev/null || exit 0
conversation=$(printf '%s' "$payload" | "$JQ" -r '.conversationId | strings' 2>/dev/null) || exit 0
case $conversation in ''|*[!A-Za-z0-9_-]*) exit 0 ;; esac
answer=$(printf '%s' "$payload" | "$JQ" -c --arg cwd "$checkout" '{
  hook_event_name: "PostToolUse", session_id: .conversationId, cwd: $cwd,
  tool_input: (.toolCall.args // {}
    | if type == "object" and has("CommandLine") then .command = .CommandLine | del(.CommandLine) else . end)
}' 2>/dev/null | sh "$engine" "$sessions" '' "$clones" 2>/dev/null \
  | "$JQ" -r '.hookSpecificOutput.additionalContext // empty' 2>/dev/null)
[ -n "$answer" ] || exit 0

# Written aside and moved in whole. The model call takes the directory away,
# so a move that finds it gone makes it again.
mkdir -p "$pending" 2>/dev/null && kept=$(mktemp "$pending/.answer.XXXXXX" 2>/dev/null) || exit 0
printf '%s\n' "$answer" > "$kept"
for attempt in 1 2 3; do
  mkdir -p "$pending/$conversation" 2>/dev/null
  mv "$kept" "$pending/$conversation/${kept##*.}" 2>/dev/null && exit 0
done
rm -f "$kept"
