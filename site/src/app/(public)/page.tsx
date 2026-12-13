import Rain from "@/components/scenery/Rain";
import { Demo } from "@/components/brand";
import Cases from "@/components/scenery/Cases";
export default function Home() {
  return (
    <>
      <section className="hero">
        <div>
          <strong>Fair admission, one ticket at a time.</strong>
          <h1>
            Who gets <br />
            the drop?
          </h1>
          <p>
            Replay a limited release. See how a fast connection changes your
            odds, then swap the queue for a lottery.
          </p>
          <Demo />
        </div>
        <Rain />
      </section>
      <Cases />
    </>
  );
}
