# Research Policy

**Status:** contributor rules — not legal advice
**Last reviewed:** 2026-11-29

This document defines how contributors conduct research and implement APIs in xHoly. It is a project policy, not a legal opinion. See [LEGAL.md](../../LEGAL.md) for sources and [evidence-model.md](../research/evidence-model.md) for the evidence gate.

## 1. Source hierarchy

1. Official Microsoft/Xbox public documentation for the exact API and platform.
2. Public Microsoft headers and sample code.
3. Other public technical material with a clear licence.
4. Third-party reverse engineering — **never sufficient for release**.
5. NDA-restricted or unverifiable material — **not usable**.

A Windows API is not evidence for an Xbox API. Xbox 360 behaviour is not evidence for Xbox One/Series without separate documentation.

## 2. Implementation rules

- No API is implemented unless signature, parameters, return semantics, error handling and platform assignment are verified.
- No NDA structure layout is guessed or substituted from a Windows analogue.
- No return value, HRESULT, IID, GUID, ordinal, vtable slot or structure offset is invented.
- If only a documented failure path is truthful, the API is registered as partially implemented with that limitation stated.
- xHoly VM services stay in the `xh_vm.*` namespace and are never counted as Xbox APIs.
- Registry state changes require tests, not research notes.

## 3. Material rules

Contributors must not add:

- proprietary source code, binaries or headers from any rightsholder;
- game files, dumps, firmware, keys or copyrighted assets;
- GDK/NDA material or documentation obtained under a restricted agreement;
- copied logos or official artwork;
- material whose licence is unknown.

Generated diagrams must be original and technically accurate.

## 4. Documentation rules

- Every Xbox API entry carries an evidence string with a source.
- Unverified claims are marked unknown, not presented as implemented.
- Percentages describe internal roadmap coverage only, never game compatibility.
- Legal claims link to official sources and distinguish text from interpretation.
- Unresolved legal questions are flagged, not silently resolved.

## 5. Review expectations

Pull requests should include tests, source links, and a clear statement of what remains unknown. A change that improves a metric without a real implementation will be rejected. Contributors are responsible for their own legal compliance; project policy does not replace qualified legal advice.
