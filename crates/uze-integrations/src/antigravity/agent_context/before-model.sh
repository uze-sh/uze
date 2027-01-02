#!/bin/sh
# Hands the model the rules kept since its last call, in this conversation.
#
#   usage: before-model <pending-dir>
pending=$1
umask 077
JQ=${HOOK_JQ:-jq}
conversation=$("$JQ" -r '.conversationId | strings' 2>/dev/null) || exit 0
case $conversation in ''|*[!A-Za-z0-9_-]*) exit 0 ;; esac
[ -d "$pending/$conversation" ] || exit 0

# Taken whole before any of it is printed: what arrives meanwhile is the next
# call's, and nothing is given twice.
taken=$(mktemp -d "$pending/.taken.XXXXXX" 2>/dev/null) || exit 0
mv "$pending/$conversation" "$taken/answers" 2>/dev/null &&
  ls -tr "$taken/answers" | while IFS= read -r answer; do
    cat "$taken/answers/$answer"
  done | "$JQ" -Rsc 'select(length > 0) | {injectSteps: [{systemMessage: {systemMessage: .}}]}'
rm -rf "$taken"
