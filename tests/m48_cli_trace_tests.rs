//! M48 — CLI trace files must be importable by the GUI trace viewer.
//!
//! Before M48 the CLI only emitted a bare `ExecutionReport` for `--trace
//! --json`, which `trace::import_trace_file` rejects because it lacks the
//! format tag and schema version. `--trace-file-out` writes the versioned
//! document over the same core data, keeping `--json` output unchanged.

use std::process::Command;
use xholy::core::loader::pe64;
use xholy::core::pipeline::trace::{import_trace_file, TraceKind, TRACE_SCHEMA_VERSION};

fn temp_path(name: &str) -> std::path::PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("xholy-m48-{}-{}.bin", std::process::id(), name));
    path
}

#[test]
fn cli_trace_file_out_is_importable_by_the_gui() {
    let input = temp_path("guest.exe");
    let output = temp_path("trace.xholy-trace.json");
    let bytes = pe64::synthetic_pe_calling("xmem.dll", "XMemAlloc");
    std::fs::write(&input, &bytes).expect("write synthetic PE");

    let result = Command::new(env!("CARGO_BIN_EXE_xholy"))
        .arg("--trace")
        .arg(&input)
        .arg("--trace-file-out")
        .arg(&output)
        .arg("--json")
        .output()
        .expect("run xholy");
    assert!(
        result.status.success(),
        "CLI failed: {}",
        String::from_utf8_lossy(&result.stderr)
    );

    let text = std::fs::read_to_string(&output).expect("read versioned trace");
    let trace = import_trace_file(&text).expect("GUI must be able to import CLI trace");
    assert_eq!(trace.format, "xholy-trace");
    assert_eq!(trace.schema_version, TRACE_SCHEMA_VERSION);
    assert_eq!(trace.kind, TraceKind::Execution);
    assert_eq!(
        trace.report.image.name,
        input.file_name().unwrap().to_str().unwrap()
    );
    assert_eq!(trace.report.imports.len(), 1);
    assert_eq!(trace.report.imports[0].symbol, "XMemAlloc");

    let _ = std::fs::remove_file(input);
    let _ = std::fs::remove_file(output);
}

#[test]
fn synthetic_lifecycle_can_be_exported_from_cli_for_the_gui() {
    let output = temp_path("lifecycle.xholy-trace.json");
    let result = Command::new(env!("CARGO_BIN_EXE_xholy"))
        .arg("--guest-lifecycle")
        .arg("--lifecycle-trace-out")
        .arg(&output)
        .output()
        .expect("run xholy");
    assert!(
        result.status.success(),
        "CLI failed: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let text = std::fs::read_to_string(&output).expect("read lifecycle trace");
    let trace = import_trace_file(&text).expect("GUI must import lifecycle trace");
    assert_eq!(trace.kind, TraceKind::Execution);
    assert_eq!(trace.report.dispatches().count(), 3);
    let _ = std::fs::remove_file(output);
}

#[test]
fn bare_json_output_remains_schema_less_for_backward_compatibility() {
    let input = temp_path("bare.exe");
    let bytes = pe64::synthetic_pe_calling("xmem.dll", "XMemIsToolsMemAvailable");
    std::fs::write(&input, &bytes).expect("write synthetic PE");

    let result = Command::new(env!("CARGO_BIN_EXE_xholy"))
        .arg("--trace")
        .arg(&input)
        .arg("--json")
        .output()
        .expect("run xholy");
    assert!(result.status.success());
    let text = String::from_utf8(result.stdout).expect("utf8 output");
    // The legacy shape stays a bare report and is intentionally NOT a
    // versioned trace file; the new flag is the GUI-compatible path.
    assert!(text.trim_start().starts_with('{'));
    assert!(!text.contains("\"format\":\"xholy-trace\""));

    let _ = std::fs::remove_file(input);
}
