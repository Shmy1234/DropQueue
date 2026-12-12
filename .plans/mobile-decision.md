# DropQueue mobile decision

**Responsive web only for this release.** The React/Vite dashboard supports the operator's current mobile tasks: switch drops, read inventory and audit status, inspect queue entries and lottery proof, and read harness reports. These are already browser workflows. The repository has no Expo, React Native, or Flutter app. A native operator companion would need a distinct use case, such as authenticated incident alerts or on-call triage, and a hosted operator service with scoped sessions.

| Available width | Operator workflow |
|---|---|
| Compact (320 to 519 CSS px) | Two named dashboard tabs and a drop picker above a single column. Inventory and audit come before the queue. Queue and proof remain readable tables with their own scroll regions. Queue columns run position, customer, status, hold expiry, units, hold state, arrival, so a 375 px phone shows each entry's status without scrolling. At 320 px status needs a short horizontal scroll. |
| Medium (520 to 760 CSS px) | Keep the selected drop and the same reading order. Fit more queue columns before scrolling. Stack the fairness comparisons and proof steps. |
| Expanded (over 760 CSS px) | Use parallel fairness comparisons and proof steps. Give the live queue full width for customer references, status, and hold timing. Changing orientation keeps the current tab and drop. |

The compact view needs readable report units, visible keyboard focus and touch targets, and persistent stale or unavailable notices. Retain the last received snapshot for the selected drop when refresh fails. A hold countdown uses the browser clock for display and is subject to service confirmation. The lottery explanation plays only on request and provides a static step under reduced motion.

## Future customer companion

The service already provides public drop and lottery proof reads, idempotent join and hold requests, entry-scoped status and release, hold expiry, and signed simulated payment webhooks. These contracts are the starting point for the customer-facing web milestone. [Service spec and milestones](../docs/spec.md)

- Build the typed SDK and a hosted, accessible link-to-drop waiting room. Define identity and eligibility, secure entry-token persistence and recovery, and how a customer resumes the same entry after reconnect or process restart.
- Show joined, waiting, admitted, holding, expired or released, sold out, and confirmed as server states. Make a pending retry visibly distinct from confirmation. Use the server's hold deadline and reconcile the hold on reconnect. Keep queued requests tied to their original idempotency key.
- Define the checkout handoff, late payment and refund status, and receipt recovery against the simulated provider first. A production checkout would require a real provider integration and operational validation.
- Reassess a customer companion when there is a verified need for opt-in admission and expiry notifications, deep links, and resume from background. Test those workflows with VoiceOver and TalkBack, platform back navigation, text scaling, reduced motion, and interrupted connectivity before any native release.

Single-pane tasks, persistent selection on resize, and accessible named state updates inform the responsive layout and any future companion. [Apple layout](https://developer.apple.com/design/human-interface-guidelines/layout), [Apple accessibility](https://developer.apple.com/design/human-interface-guidelines/accessibility), [Apple motion](https://developer.apple.com/design/human-interface-guidelines/motion), [Android canonical layouts](https://developer.android.com/develop/ui/views/layout/canonical-layouts), [React Native accessibility](https://reactnative.dev/docs/accessibility)
