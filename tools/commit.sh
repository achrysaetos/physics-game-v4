#!/bin/bash
# commit.sh "message" path... : commits only the given paths, one agent at a time.
set -e
cd "$(git rev-parse --show-toplevel)"
msg="$1"; shift
exec 9>.git/agents.lock; flock 9
git add -A -- "$@"
git commit -q -m "$msg

Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01XUSPDL6P2gbN6UAdTaT6hp" -- "$@"
git log --oneline -1
