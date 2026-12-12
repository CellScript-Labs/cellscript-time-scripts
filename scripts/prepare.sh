#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

checkout() {
  local path=$1 repository=$2 revision=$3
  if [[ ! -e "$path" ]]; then
    local temp
    temp=$(mktemp -d "$path.XXXXXXXX")
    git -C "$temp" init -q
    git -C "$temp" fetch -q --no-tags --depth 1 "$repository" "$revision"
    git -C "$temp" checkout -q --detach FETCH_HEAD
    mv -T "$temp" "$path"
  fi
  [[ "$(git -C "$path" rev-parse HEAD)" == "$revision" && -z "$(git -C "$path" status --porcelain)" ]] ||
    { echo "Unexpected revision or local changes in $path" >&2; exit 1; }
}
mkdir -p .deps
checkout .deps/cellscript https://github.com/CellScript-Labs/CellScript.git "$(cat compiler.rev)"
checkout .deps/time-scripts https://github.com/nervina-labs/ckb-time-scripts.git "$(cat upstream.rev)"
checkout .deps/ckb-binary-patcher https://github.com/xxuejie/ckb-binary-patcher.git "$(cat patcher.rev)"
for option in "$@"; do
  case "$option" in
    --node) checkout .deps/ckb https://github.com/nervosnetwork/ckb.git "$(cat node/ckb.rev)" ;;
    --sdk) checkout .deps/ckb-sdk-rust https://github.com/nervosnetwork/ckb-sdk-rust.git "$(cat research/admission/sdk.rev)" ;;
    *) echo "Unknown option $option" >&2; exit 1 ;;
  esac
done
