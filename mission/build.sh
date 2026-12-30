#!/bin/sh
# Builds module.wasm: the crate, linked at the manifest's base, then the NaN pass and the fuel pass, then the name section dropped.
set -e
cd "$(dirname "$0")"
# The NaN and fuel passes in ../tools read the text of wasm-tools 1.262.0 (tools.wasm-tools of wasm/modules.json): stop on any other version.
# The one WASM_TOOLS names (else the one on PATH) is checked and exported, so it is the one the passes run.
WASM_TOOLS=${WASM_TOOLS:-wasm-tools}; export WASM_TOOLS
"$WASM_TOOLS" --version | grep -qE '^wasm-tools 1\.262\.0( |$)' || { echo "build: wasm-tools 1.262.0 is required" >&2; exit 1; }
cargo rustc --release --target wasm32-unknown-unknown -- -C linker="$PWD/ld-wrap.sh" -C target-cpu=mvp -C target-feature=+sign-ext,+bulk-memory,-nontrapping-fptoint,-multivalue,-reference-types \
 -C link-arg=--import-memory -C link-arg=--import-table -C link-arg=--global-base=655360 -C link-arg=--table-base=496 \
 -C link-arg=--no-entry -C link-arg=-zstack-size=4096 -C link-arg=--gc-sections
python3 -I ../tools/wasm_nan.py target/wasm32-unknown-unknown/release/mission.wasm -o target/nan.wasm
python3 -I ../tools/wasm_fuel.py target/nan.wasm -o module.wasm
python3 -I ../tools/wasm_fuel.py --check module.wasm
# The name section holds symbol hash suffixes that differ between builds: drop it (and only it), so that builds are reproducible. The producers section stays.
"$WASM_TOOLS" strip --delete "^name$" module.wasm -o module.wasm
# ABI 9.1 wants every manifest import and the table import to survive linking: fail the build if one was dropped.
P=$("$WASM_TOOLS" print module.wasm)
for need in '(import "env" "__indirect_function_table"' '(import "files" "LengthByName"' '(import "files" "ReadAt"' '(import "files" "FindFirst"' '(import "files" "FindNext"' \
  '(import "files" "FindClose"' '(import "players" "RegisterConditions"' '(import "players" "DeleteConditions"' '(import "players" "NewConditions"' \
  '(import "wind_meteors" "LoadMeteorDefaults"' '(import "services" "FatalError"' '(import "services" "TdfFile_Construct"' '(import "services" "TdfFile_Destruct"' \
  '(import "services" "TdfFile_LoadFile"' '(import "services" "TdfFile_SelectRecord"' '(import "services" "TdfFile_SelectRecordAt"' '(import "services" "TdfRecord_GetFieldString"' '(import "services" "SimAlloc"' '(import "services" "SimFree"' '(import "services" "Emit"'; do
  printf '%s\n' "$P" | grep -qF "$need" || { echo "build: $need was dropped" >&2; exit 1; }
done
python3 -I ../tools/manifest.py embed manifest.json module.wasm
python3 -I ../tools/wasm_nan.py module.wasm --check
