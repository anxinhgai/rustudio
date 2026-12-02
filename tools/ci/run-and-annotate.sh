#!/usr/bin/env bash
# Run a CI command with its output visible normally, and retain compiler
# diagnostics in Checks when the signed Actions log archive is unreachable.
set -uo pipefail

label=$1
shift
log="${RUNNER_TEMP:-/tmp}/rustudio-ci-$(echo "$label" | tr -cs 'A-Za-z0-9' '-').log"
set +e
"$@" 2>&1 | tee "$log"
status=${PIPESTATUS[0]}
set -e
if [[ $status -eq 0 ]]; then
    exit 0
fi

{
    echo "## $label failed"
    echo '```text'
    tail -n 240 "$log"
    echo '```'
} >> "${GITHUB_STEP_SUMMARY:-/dev/null}"

python3 - "$log" <<'PY'
import pathlib
import re
import sys

ansi = re.compile(r"\x1b\[[0-9;]*m")
lines = [ansi.sub("", line) for line in pathlib.Path(sys.argv[1]).read_text(errors="replace").splitlines()]
hits = [i for i, line in enumerate(lines) if (line.startswith("error[") or line.startswith("error:")) and "could not compile" not in line]
blocks = []
for hit in hits:
    end = next(
        (i for i in range(hit + 1, len(lines)) if lines[i].startswith(("error[", "error:", "warning:", "For more information"))),
        min(len(lines), hit + 100),
    )
    blocks.append("\n".join(lines[hit:end]))
detail = "\n\n".join(blocks) if blocks else "\n".join(lines[-100:])
detail = (detail + "\n" + "\n".join(lines[-12:]))[-20000:]
detail = detail.replace("%", "%25").replace("\r", "%0D").replace("\n", "%0A")
print("::error::" + detail)
PY
exit "$status"
