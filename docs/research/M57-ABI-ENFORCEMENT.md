# M57 - ABI Enforcement

Runtime dispatch now checks AbiKnowledge before invoking an implementation. Unknown ABI returns typed HleFault::InvalidArgument("unknown ABI") instead of executing. All current implementations have Verified ABI, so no behavior change.
