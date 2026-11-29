# M48 — GUI and Developer Experience

**Verification date:** 2026-11-29

## 1. Existing GUI capabilities (audited, unchanged)

Windowed GUI: library with search and cached covers; emulation preview from the AArch64 scaffold; console log; HLE trace viewer with timeline, registers, imports, HLE calls, faults and boot trace; settings; versioned trace open/save. Terminal UI: library, detail and settings views.

## 2. Honest-gauge fix

Before M48 the PERFORMANCE panel displayed `CPU 0 %`, `GPU 0 %` and `MEMORY 0 MB` while running, although those fields are never assigned by the core. That is a fabricated reading. The panel now shows `n/a` whenever a gauge has no measured value. FPS remains a real EMA of frame timing.

Source: `src/gui/windowed/ui.rs`. No new state was invented; no telemetry dependency was added.

## 3. CLI trace continuity

`--trace-file-out <PATH>` writes a versioned `xholy-trace` v2 document from the same `ExecutionReport` as the existing CLI output. The GUI already validates and imports that format, so a trace produced by the CLI is now openable in the trace viewer without manual editing. `--json` keeps its legacy bare shape.

## 4. Known limits (not fixed in M48)

- GUI Launch still runs the AArch64 game scaffold, not the PE/HLE pipeline.
- No in-GUI trace path picker; `--gui-trace` is required to preselect a file.
- `--gui-trace` does not affect the TUI (the help text is misleading).
- Save-state/load-state, cheats and eject are UI placeholders.
- `--analyze` compatibility reports have no GUI surface.
- TUI F1/F5/F9 are log-only.

These are documented rather than papered over with sample data.
