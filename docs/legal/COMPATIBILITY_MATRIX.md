# Technical Status vs Legal Status

**Status:** informational matrix — not legal advice
**Last reviewed:** 2026-11-29

This matrix deliberately separates two questions that are often confused:

- **Technical:** does xHoly implement or demonstrate the item?
- **Legal:** is there a verified basis for the activity or material?

A "yes" in one column never implies a "yes" in the other.

| Area | Technical status | Legal basis | Notes |
|---|---|---|---|
| Own Rust implementation | Implemented | Verified — Apache-2.0 project licence | [LICENSE](../../LICENSE) |
| Open-source dependencies | Implemented | Verified by crate metadata; see [THIRD_PARTY_LICENSES.md](../../THIRD_PARTY_LICENSES.md) | Transitive licences not individually legal-reviewed |
| Bundled Inter font | Implemented | Verified — SIL OFL 1.1 text bundled | `assets/fonts/OFL-Inter.txt` |
| Public GDK documentation research | Implemented | Uncertain — interoperability exceptions are narrow and fact-specific | [LEGAL.md](../../LEGAL.md) §1; no claim of clearance |
| Xbox HLE APIs (2 implemented) | Implemented | Verified source is public documentation; legal effect of reimplementation not adjudicated here | Evidence strings in registry |
| Xbox HLE APIs (4 partial) | Partially implemented | Same as above; failure paths only | No fabricated success |
| Xbox HLE APIs (16 unknown) | Not implemented | No implementation, no legal assessment needed | Evidence gate not passed |
| GDK / NDA reference pages | Not used | Permission required — valid GDK Agreement and NDA onboarding | Microsoft official download notice |
| Microsoft trademarks in text | Implemented (descriptive) | Project policy: nominative identification only | [TRADEMARKS.md](../../TRADEMARKS.md) |
| Xbox / Microsoft logos | Not distributed | Not permitted by project policy | No official artwork in repository |
| Retail game files or dumps | Not distributed | Not permitted by project policy | Users bear responsibility for their own material |
| Rockstar / Take-Two assets | Not distributed | Not permitted by project policy | No approval or contact claimed |
| Firmware / console keys | Not distributed | Not permitted by project policy | No circumvention instructions |
| Retail Xbox boot | Not demonstrated | Not applicable | No compatibility claim |
| Gen9 GPU / D3D12-XS | Not implemented | Not applicable | Research target only |
| SSE/AVX execution | Not implemented | Not applicable | No XMM/YMM state |
| GUI PE launch | Not implemented | Not applicable | GUI imports exported traces only |

## Interpretation categories

- **Technically implemented** — code exists and is tested.
- **Technically experimental** — code exists but is incomplete or unstable.
- **Not implemented** — no code path.
- **Legal basis verified** — a licence or explicit permission is documented.
- **Legal basis uncertain** — law may apply, but no clearance is claimed.
- **Permission required** — an agreement is needed before use.
- **Not permitted by project policy** — xHoly will not distribute or assist.

Questions marked uncertain require case-specific review by qualified counsel.
