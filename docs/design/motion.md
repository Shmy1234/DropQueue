# Lottery ticket choreography

In Live drop, open **How lottery ranking works** and select **Play**. The example shows why earlier arrival inside the lottery window does not determine priority. Opening the explanation alone keeps the arrival frame still.

| Beat | Visible state | Source |
|---|---|---|
| Context | A, B, C in example arrival order, with a SHA-256 prefix on each ticket | Conceptual illustration with deterministic hash inputs |
| Transformation | A and C cross on separate paths while B holds its slot | Conceptual illustration, interpolated between the two orders |
| Resolution | C, B, A in ascending ticket order, with the same hashes | Conceptual illustration using the computed order |

The references are the UTF-8 strings `A`, `B`, and `C`, and the seed is 32 zero bytes. The immutable example displays the first four hex digits of each digest. These prefixes differ, so their order agrees with the full byte comparison in [the Rust ranking implementation](../../crates/domain/src/lottery.rs). The browser check independently computes the prefixes with Node SHA-256. The example has no service clock, customer records, inventory changes, or performance measurements. The live proof above it remains sourced from the service.

The strip moves only `transform` over 460 ms with `cubic-bezier(0.55, 0, 0.35, 1)`. The finished visual and its ordered list use the same order. Pause freezes the current animation frame and Play resumes it. Step selects the final stable frame. Reset selects the arrival frame. Scrolling the strip out of view or hiding the document pauses playback, and returning leaves it paused until Play. Closing the disclosure resets the scene. Changing drops or dashboard views unmounts it.

Keyboard and touch use the same native buttons. The status announces the current order or transport state, and the ordered list exposes the actual prefixes. With reduced motion, Step and Reset switch between static frames. CSS prevents the animation, and enabling the preference during playback settles the scene on the ranked frame.

The strip uses a bounded, one-shot CSS animation and retains text at rest and at either step. A CSS animation avoids a playback timer, per-frame React renders, and optional renderer dependencies. The scene has no sound or autoplay.
