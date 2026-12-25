#!/usr/bin/env bash
# Runs the plug-in validators against target/bundled. Expects the tools on PATH, or
# in a Kick Surgeon checkout next to this one (or set CLAP_VALIDATOR and PLUGINVAL).
set -uo pipefail
cd "$(dirname "$0")/.."

CLAP_VALIDATOR="${CLAP_VALIDATOR:-$(command -v clap-validator || echo ../kick-surgeon/tools/clap-validator/clap-validator)}"
PLUGINVAL="${PLUGINVAL:-$(command -v pluginval || echo ../kick-surgeon/tools/pluginval/pluginval.app/Contents/MacOS/pluginval)}"

# Known failures inside nih-plug's CLAP wrapper (see README), excluded until patched.
CLAP_EXCLUDE='state-invalid-random|state-reproducibility-(basic|buffered|binary)'

status=0
echo "== clap-validator"
"$CLAP_VALIDATOR" validate --hide-output --only-failed -x "$CLAP_EXCLUDE" "target/bundled/Duck Surgeon.clap" || status=1
echo "== pluginval (VST3, strictness 10)"
"$PLUGINVAL" --strictness-level 10 --validate-in-process --validate "target/bundled/Duck Surgeon.vst3" || status=1
exit $status
