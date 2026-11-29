# M48 — README Audit and Rebuild

**Verification date:** 2026-11-29

## 1. Stale claims found in the previous README

| Old claim | Reality |
|---|---|
| xHoly VM services: 4 modules / 17 functions | Code defines 5 modules / 22 functions |
| PF/AF not modelled | Modelled since M43; JP/JNP tested |
| "21 entries, none fully implemented" (older text) | 24 entries, 2 implemented |
| Generic compatibility percentages | The progress block is roadmap progress only |
| Unverified CLI flags implied | All documented flags checked against `xholy --help` |

## 2. Rebuild rules

- Complete rewrite of structure, language and presentation; not a patch of old sections.
- 18 sections: hero, overview, feature table, architecture diagram, CPU, guest execution, Xbox HLE, GUI, CLI, installation, build, testing, test results, roadmap, limitations, legal policy, contributing, license, acknowledgements.
- Every status is derived from code or verified tests. No roadmap item is presented as a feature.
- Mermaid diagram separates Xbox HLE from xHoly VM services and shows the GUI's trace-only link to the core.
- No screenshots: no real product screenshots are shipped, so none are shown.
- Installation defers to the existing protected `Install.md`.
- License information comes from `Cargo.toml` (`Apache-2.0`) and `LICENSE`.

## 3. Progress block

The generated block from `src/progress.rs::render_markdown()` is pasted byte-for-byte into the Roadmap section. The existing unit test `progress::tests::readme_contains_the_generated_progress_section` passes, confirming no drift: overall 62.2 %, HLE 85.0 %, date 2026-11-29.

## 4. Feature table policy

Statuses used: Implemented, Partial, Experimental, Planned, Not implemented. "Not implemented" is used for graphics translation, retail compatibility and SSE/AVX rather than omitting them.

## 5. Verification

`cargo test --lib progress::tests::readme_contains` green; full workspace suite and all quality gates green at M48.
