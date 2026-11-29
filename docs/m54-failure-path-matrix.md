# M54-B - Failure-Path Matrix

## Generic emulator/runtime failures
- Invalid guest memory access: handled by GuestMemory bounds checks (see memory tests).
- Step exhaustion: `StopReason::StepsExhausted` (synthetic_guest_runtime_tests).
- HLE failure propagation: `StopReason::HleFailure` (synthetic_guest_runtime_tests).
- Trace round-trip: export/import validated (synthetic_guest_runtime_tests).

## Xbox HLE failure behavior
- XMemGetWin32HeapStatistics / XMemGetWin32HeapName: FALSE path (m46_memory_hle_tests).
- XMemFreePhysicalPages: FALSE, no count write (m52_physical_page_tests).
- XMemMapPhysicalPages: NULL (m52_physical_page_tests).
- XMemMapPhysicalPagesScatter: FALSE, no GetLastError (m52_physical_page_tests).
- XMemVirtualAlloc / XMemAllocatePhysicalPages: blocked (Unknown) - no documented failure condition.
- All other Unknown entries: blocked per M53-REASSESSMENT.md.

See docs/research/hle/M53-REASSESSMENT.md and M54-IMPLEMENTATION-ROADMAP.md.
