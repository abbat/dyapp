#!/bin/bash
# Called on the hosted macOS runner after XcodeGen and simulator core preparation.
set -euo pipefail

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
cd "$root"
reports="$root/build/ios-swiftlint-analyze"
mkdir -p "$reports"
lint="$1"
source="$root/clients/ios/DYApp"
fixture="$reports/AnalyzerProbe.swift"
config="$reports/swiftlint.yml"
cat >"$config" <<'YAML'
analyzer_rules:
  - unused_declaration
  - unused_import
unused_import:
  allowed_transitive_imports:
    - module: Darwin
      allowed_transitive_imports:
        - _DarwinFoundation1
        - _DarwinFoundation2
        - _DarwinFoundation3
    - module: SwiftUI
      allowed_transitive_imports:
        - SwiftUICore
YAML
cat >"$fixture" <<'SWIFT'
import Darwin
import Foundation
import SwiftUI

private func unusedAnalyzerProbe() -> Int { 42 }

public func analyzerClockProbe() -> UInt64 { clock_gettime_nsec_np(CLOCK_MONOTONIC) }

@MainActor public func analyzerViewProbe() -> some View { Color.clear }
SWIFT
sdk=$(xcrun --sdk macosx --show-sdk-path)
swiftc=$(xcrun --sdk macosx --find swiftc)
printf '%s -sdk "%s" -module-name AnalyzerProbe -parse-as-library "%s"\n' \
    "$swiftc" "$sdk" "$fixture" >"$reports/probe-compiler.log"
"$swiftc" -sdk "$sdk" -module-name AnalyzerProbe -parse-as-library \
    -c "$fixture" -o "$reports/AnalyzerProbe.o" >"$reports/probe-build.log" 2>&1

probe_status=0
"$lint" analyze --config "$config" --strict --reporter json \
    --compiler-log-path "$reports/probe-compiler.log" "$fixture" \
    >"$reports/probe.json" 2>"$reports/probe.log" || probe_status=$?
test "$probe_status" -ne 0
jq -e 'map([.rule_id, .line]) | sort == [["unused_declaration", 5], ["unused_import", 2]]' \
    "$reports/probe.json"

derived="$reports/DerivedData"
test ! -e "$derived"
xcodebuild -project clients/ios/DYApp.xcodeproj -scheme DYApp -configuration Debug \
    -destination 'generic/platform=iOS Simulator' -derivedDataPath "$derived" \
    ARCHS=arm64 ONLY_ACTIVE_ARCH=NO CODE_SIGNING_ALLOWED=NO \
    "OTHER_SWIFT_FLAGS=\$(inherited) -DIOS_UI_FIXTURES" build \
    >"$reports/compiler.log" 2>&1
analysis_status=0
"$lint" analyze --config "$config" --strict --reporter json \
    --compiler-log-path "$reports/compiler.log" "$source" \
    >"$reports/analyzer.json" 2>"$reports/analyzer.log" || analysis_status=$?
python3 -B tests/scripts/check-ios-analyzer-coverage.py \
    "$reports/compiler.log" "$derived" "$source" "$reports/analyzer.log"
exit "$analysis_status"
