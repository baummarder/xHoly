# M46 — Roadmap zu 95 % Xbox-HLE

**Status:** analyzed roadmap
**Verification date:** 2026-11-29
**Current:** HLE 85.0 %, overall 62.2 %, 7 modules / 24 entries,
(2 Implemented, 4 PartiallyImplemented, 2 Unsupported, 16 Unknown)

## 1. Wie die Metrik tatsächlich funktioniert

`src/progress.rs` berechnet `completion = Σ(weight × credit)` pro Kategorie.
Credits: `Planned/Blocked = 0`, `PartiallyImplemented = 0.5`,
`Implemented/Verified = 1`. Jede Kategorie muss genau 100 Gewicht enthalten,
jeder Task `weight > 0`. Die HLE-Kategorie wiegt 20 % am Gesamtergebnis.

| Task | Gewicht | Status | Beitrag |
|---|---:|---|---:|
| hle-registry | 15 | Verified | 15.0 |
| hle-import-analyzer | 15 | Verified | 15.0 |
| hle-gen9-runtime | 25 | Verified | 25.0 |
| hle-xmem | 5 | Partial | 2.5 |
| hle-syscalls | 5 | Partial | 2.5 |
| hle-xmem-query | 10 | Verified | 10.0 |
| hle-title-heap-query | 10 | Verified | 10.0 |
| hle-xam | 5 | Blocked | 0 |
| hle-pte | 10 | Partial | 5.0 |
| **Summe** | **100** | | **85.0** |

Ein neuer Verified-Task mit Gewicht `d` muss Gewicht `d` von bestehenden
Tasks abziehen. Der Zuwachs ist `d × (1 − credit_donor)`:

- Spender `Blocked` (hle-xam): Faktor 1.0, maximal 4.5 (Task darf nicht 0 werden).
- Spender `PartiallyImplemented`: Faktor 0.5, ins maximal ~19 (verteilt auf
  hle-xmem/hle-syscalls/hle-pte, jeweils ≥ 0.5 Restgewicht).
- Spender `Verified`: Faktor 0 — reine Umgewichtung ändert nichts und ist
  unzulässig.

**M44/M45-Muster ist nicht wiederholbar:** `hle-xmem` und `hle-syscalls`
wiegen jeweils nur noch 5; weitere 5 Abzug würde `weight > 0` verletzen.

## 2. Ist 95 % mit aktueller öffentlicher Evidenz erreichbar?

**Nein — nicht seriös.** Der einzige ehrliche Weg zu +5 HLE-Punkten wäre ein
weiterer *vollständig* implementierter, klassen-A/B-belegter Xbox-API-Task
mit Gewicht 10. Dafür gibt es heute **keinen identifizierten Kandidaten**:

- Die zwei M46-Neuzugänge sind bewusst `PartiallyImplemented` (Erfolgspfad
  braucht echte Xbox-Win32-Heaps) und ändern die Quote nicht.
- Alle übrigen öffentlich dokumentierten XMem-APIs scheitern an NDA-Strukturen,
  nicht veröffentlichten Werten oder fehlender Guest-MMU (siehe
  `m46-memory-api-evidence.md`).
- `XMemMakeTag` hat eine öffentliche Signatur, aber das 24-Bit-Packing ist
  nicht veröffentlicht — ein Raten wäre eine erfundene Semantik.
- `XMemVirtualQuery`, `XMemGetWorkingSetStatistics` und die physischen
  Seiten-APIs haben teilweise öffentliche Signaturen, aber NDA-Ergebnisstrukturen
  bzw. keinen MMU-Status in xHoly.
- XAM, XG, d3d12_xs und GameInput bleiben durch NDA-Signaturen, IIDs/Vtable-Slots
  oder nicht verifizierte Exporte blockiert; `XInputGetState` ist ein Header-Wrapper
  ohne belegten PE-DLL-Export.

Rein rechnerisch wäre 95 % erreichbar, indem man `hle-xam`, `hle-pte`,
`hle-xmem` und `hle-syscalls` fast auf 0 kürzt und die Gewichte auf neue
Verified-Tasks überträgt. Das würde aber nicht-blockierte, nicht-Xbox-Tasks
(PTE-Modell, simulierte Syscalls) als "erledigt" ausgeben — genau die
künstliche Coverage, die die Leitlinie untersagt.

## 3. Kandidatenmatrix (M47 / M48)

| API | Modul | Evidenz | Status | Aufwand | Abhängigkeiten | Zielmeilenstein | Erwarteter Fortschritt |
|---|---|---|---|---|---|---|---|
| `XMemGetWin32HeapStatistics` | `xmem.dll` | A ABI / A struct / D host | Partial (M46) | Hoch | Echtes Xbox-Win32-Heap-Objekt mit Commit-Größen (kein xHoly-GuestHeap) | M48 (nur bei neuer Evidenz) | 0 bis Erfolgspfad belegt ist |
| `XMemGetWin32HeapName` | `xmem.dll` | A ABI / D host | Partial (M46) | Hoch | Heap-Handle-Modell + `GetLastError`-Semantik | M48 | 0 |
| `XMemMakeTag` | `xmem.dll` | A ABI / **C packing** (M47: nur Third-Party-RE, "never a release") | Unknown (M47 bestätigt) | Mittel | Offizielle Zeichen→Bit-Abbildung (Klasse A/B); Drittanbieter reicht nicht | M48 Forschung, blockiert | 0 ohne Spezifikation |
| `XMemVirtualQuery` | `xmem.dll` | A ABI / D struct (M47: NDA-Struktur direkt verifiziert) | Unknown (M47 bestätigt) | Hoch | `XMEM_BASIC_INFORMATION` öffentlich + MMU | M48, blockiert | 0 |
| `XMemGetWorkingSetStatistics` | `xmem.dll` | A ABI / D struct | Unknown | Hoch | `XMEM_WORKING_SET_STATISTICS` + numerische Flags | M48 | 0 |
| `XMemAlloc` / `XMemFree` Upgrade | `xmem.dll` | B/D | Partial | Mittel | `XALLOC_ATTRIBUTES` öffentlich | M48 | +2.5 nur bei vollständiger Evidenz |
| Physische Seiten-APIs | `xmem.dll` | A ABI / D MMU | Unknown | Hoch | Guest-MMU, PFNs, Reservierungen | M48+ | 0 |
| `XMemAllocDefault` / `XMemFreeDefault` | `xmem.dll` | B/D | Unknown | Mittel | Hook-Zustand + Attributlayout | M48 | 0 |
| `XMemGetAllocationHysteresis` | `xmem.dll` | D | Unknown | Hoch | NDA-Seite muss öffentlich werden | M48+ | 0 |
| `GameInputCreate` | `gameinput.dll` | A Factory / C–D Vtable | Unsupported | Hoch | IIDs, Vtable-Slots, Methodensignaturen | M48+ | 0 |
| `XInputGetState` | `xgameruntime.lib` (Header-Wrapper) | A ABI / D Export | Nicht registriert | Mittel | Belegter PE-DLL-Export + Host-Input | M48+ | 0 ohne Exportevidenz |
| d3d12_xs-Exporte | `d3d12_xs.dll` | A PC / D Xbox | Unknown/Unsupported | Hoch | Verifizierte Xbox-Exporte + Guest-GPU | M48+ | 0 |

## 4. Empfohlene M47-Arbeiten (ohne Quotenerhöhung)

1. Abschluss der Failure-Path-Tests für die beiden M46-APIs (erledigt).
2. Öffentliche Quellen für `XMemMakeTag`-Packing und
   `XMEM_BASIC_INFORMATION` weiterverfolgen; NDA-Funde als Blockers dokumentieren.
3. Keine Registry-Änderung ohne vollständige Evidenz; keine Gewichtsumschichtung
   ohne echte Implementierung.
4. Metrik bei 85.0 % / 62.2 % belassen, bis ein echter Kandidat present ist.

**M47-Ergebnis (abgeschlossen):** Alle vier Punkte wurden ausgeführt. Das
`XMemMakeTag`-Packing ist nur über Third-Party-Reverse-Engineering belegt
(`evidence-model.md` §4: Klasse C, „never a release"); `XMEM_BASIC_INFORMATION`
ist NDA-gesperrt (direkt verifiziert). Beide APIs bleiben Unknown, die vier
Partials bleiben Partial, die Metrik bleibt 85.0 % / 62.2 %. Siehe
`docs/milestone-47.md` und `docs/research/m47-memory-evidence-matrix.md`.

## 5. Bedingter Pfad zu 90 % / 95 %

Nur wenn M47/M48 **zwei weitere vollständig belegte, scalar/argumentfreie
Xbox-APIs** findet (heute nicht identifiziert):

- **90.0 %** — ein Verified-Task (Gewicht 10) aus `hle-pte 10→5`,
  `hle-xmem 5→2.5`, `hle-syscalls 5→2.5` (Summe 10, alle ≥ 0.5).
  Overall: 62.25 + 1.0 = 63.25 → **63.2 %**.
- **95.0 %** — ein zweiter Verified-Task (Gewicht 10) aus `hle-xam 5→1`
  (4, Faktor 1.0 → +4) und 12 Gewicht aus den drei Partial-Tasks
  (Faktor 0.5 → +6): netto +10 → 95.0 %. Overall 64.25 → **64.2 %**.
  **Voraussetzung:** zwei echte neue Implementierungen. Ohne sie ist diese
  Rechnung eine reine Gewichtsumschichtung und damit unzulässig.

## 6. Fazit

Die 95-%-Marke ist ein Entwicklungsziel, keine Tatsache. Mit der heute
verfügbaren öffentlichen Evidenz ist sie **nicht erreichbar**, ohne entweder
NDA-Semantik zu erfinden oder nicht-Xbox-/blockierte Tasks künstlich
umzugewichten. Der ehrliche Stand bleibt 85.0 % HLE / 62.2 % overall.
