# Milestone 48 — Emulator Evolution, Feature Expansion & Complete README Rebuild

**Verification date:** 2026-11-29
**Previous commit:** `1e3f6b7` (M47)

## 1. Git

M47 was the only local commit ahead of `origin/main` (`fac426e`), so it was pushed and the remote HEAD verified. No force-push, reset or history rewrite. `Install.md` and `.vscode/settings.json` were protected and untouched.

## 2. Architecture audit

`docs/milestone-48-architecture-audit.md` documents the CPU layers, the connected PE/HLE path, the verified registry counts, GUI/CLI gaps and the trace schema. Two execution systems are explicitly separated: the PE/x86-64/HLE pipeline and the legacy AArch64 game scaffold.

## 3. CPU expansion

`docs/milestone-48-cpu-expansion.md`: added `NOT`, `NEG`, `IMUL` (2/3 operand), `CMOVcc`, `XCHG`, `CBW/CWDE/CDQE` and `CWD/CDQ/CQO` to the existing interpreter with full flag tests. x64 unit tests: 31 → **42**, all green. No new decoder or register model; SSE/AVX remain absent. Stale comments claiming LEA/PF were unsupported were corrected.

## 4. Guest execution

`docs/milestone-48-guest-execution.md`: confirmed loader → imports → relocations → memory → CPU → ABI → HLE → trace connectivity. Added `--trace-file-out`, which writes a versioned `xholy-trace` v2 document the GUI can import; `--json` remains backwards compatible. Two CLI integration tests cover both paths.

## 5. HLE research

`docs/milestone-48-hle-research.md`: all 16 Unknown entries rechecked; no class-A/B candidate with complete semantics and no NDA structure. The two implemented APIs and four partial APIs remain unchanged.

## 6. GUI

`docs/milestone-48-gui-improvements.md`: PERFORMANCE gauges now show `n/a` instead of fabricated zeros. CLI-produced traces are GUI-importable.

## 7. README

`docs/milestone-48-readme-audit.md`: complete 18-section rewrite from verified facts, with an architecture Mermaid diagram, honest feature table and byte-identical generated progress block.

## 8. Progress and registry

| Metric | Before M48 | After M48 |
|---|---:|---:|
| Xbox registry entries | 24 | 24 |
| Implemented / Partial / Unsupported / Unknown | 2 / 4 / 2 / 16 | 2 / 4 / 2 / 16 |
| HLE roadmap completion | 85.0 % | 85.0 % |
| Overall roadmap completion | 62.2 % | 62.2 % |
| x64 CPU unit tests | 31 | 42 |

CPU and GUI improvements are tracked in their own progress categories and are not counted as Xbox HLE.

## 9. Quality

`cargo fmt --all -- --check`, `cargo check --workspace`, `cargo test --workspace`, `cargo clippy --workspace --all-targets --all-features -- -D warnings` — all green. No tests removed or weakened.

## 10. Known limitations

No retail boot, no full x86-64, no Xbox kernel ABI, no Gen9 GPU, no D3D12-XS, no GDK dependency. GUI Launch does not run the PE/HLE pipeline. 95 % Xbox HLE remains unreachable with current public evidence.

## 11. M49 recommendation

Add synthetic guest programs combining several HLE calls with allocation/free comparisons and a defined exit state; investigate additional class-A/B scalar Xbox APIs; keep the evidence gate and the progress formula untouched.
