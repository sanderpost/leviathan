#!/usr/bin/env bash
# Compiles and runs a tiny Swift client against the generated UniFFI bindings.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-14.0}"
"$ROOT/scripts/generate-bindings.sh" debug
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
git init -q -b main "$TMP/repo"
git -C "$TMP/repo" config user.name Test
git -C "$TMP/repo" config user.email test@example.com
git -C "$TMP/repo" config commit.gpgsign false
printf 'hello\n' > "$TMP/repo/a.txt"
git -C "$TMP/repo" add a.txt
git -C "$TMP/repo" commit -qm initial
cat > "$TMP/main.swift" <<'SWIFT'
import Foundation

@main
struct Main {
    static func main() throws {
        let path = CommandLine.arguments[1]
        let info = try readRepoOpen(path: path)
        precondition(info.name == "repo")
        let graph = try readGraph(path: info.path, limit: 20, includeRefs: [], excludeRefs: [], pinRef: nil)
        precondition(graph.rows.count == 1)
        precondition(graph.rows[0].summary == "initial")
        let status = try readStatus(path: info.path)
        precondition(status.branch == "main")
        let journal = GitJournal(path: info.path)
        _ = try journal.run(action: .stageAll, label: "Stage", undo: [])
        do {
            _ = try readGraph(path: "/no/such/repo", limit: 1, includeRefs: [], excludeRefs: [], pinRef: nil)
            preconditionFailure("missing repository should fail")
        } catch GitError.Failed {
        }
        print("bindings ok")
    }
}
SWIFT
swiftc -parse-as-library \
  -I "$ROOT/app/Sources/LeviathanFFI" \
  -L "$ROOT/bindings/target/debug" -lleviathan_bindings -liconv -lz \
  -framework Security -framework CoreFoundation \
  "$ROOT/app/Sources/Leviathan/Generated/leviathan_bindings.swift" \
  "$TMP/main.swift" -o "$TMP/bindings-test"
"$TMP/bindings-test" "$TMP/repo"
