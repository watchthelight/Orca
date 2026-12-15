// <wtl> project: orca | file: apps/desktop/src/lib/reflow.ts | author: watchthelight </wtl>
// Moves the rows of a list to their new places instead of letting them jump there: the FLIP
// technique (first, last, invert, play) with the Web Animations API.
//
// `measure` notes where each row is on the screen, as drawn, before the list changes. `play`,
// after the change, starts each row from that place and lets it travel to where the layout put
// it. Because the place is read as drawn, a row that is still on its way from the last change
// starts from where it is right now, so a second change in quick succession bends the movement
// instead of restarting it. Rows that are new fade in where they are; rows that left fade out
// where they were, as a copy that takes no space, so their neighbours close the gap at once.
// Only `transform` and `opacity` move, which the compositor draws without new layout.
//
// The movement is added to whatever the row's own style says (`composite: "add"`), so a row
// that stands aside for a carried one keeps standing aside while it travels.
import { DURATION, EASE, SPRING_SMOOTH, reducedMotion, springDuration, springEasing } from "./motion";

interface Seen {
  element: HTMLElement;
  top: number;
  left: number;
  width: number;
  height: number;
}

const MOVE = { duration: springDuration(SPRING_SMOOTH), easing: springEasing(SPRING_SMOOTH) };
/** Movements smaller than this, in CSS pixels, are left alone. */
const STILL = 0.5;

export class Reflow {
  private seen = new Map<string, Seen>();
  private running = new Map<HTMLElement, Animation>();

  /**
   * @param root The list, positioned, so a leaving row's copy can be placed in it.
   * @param selector The rows, each with a `data-id`.
   */
  constructor(
    private readonly root: () => HTMLElement | null,
    private readonly selector = "[data-id]",
  ) {}

  private rows(): HTMLElement[] {
    return Array.from(this.root()?.querySelectorAll<HTMLElement>(this.selector) ?? []);
  }

  /** Notes where every row is drawn now. Call it before the list changes. */
  measure(): void {
    this.seen.clear();
    for (const element of this.rows()) {
      const id = element.dataset.id;
      if (id === undefined) continue;
      const box = element.getBoundingClientRect();
      this.seen.set(id, { element, top: box.top, left: box.left, width: box.width, height: box.height });
    }
  }

  /**
   * Moves every row from where it was drawn to where it is now. Call it after the change.
   * `except` names a row that is left alone: the one in the listener's hand.
   */
  play(except?: string): void {
    const root = this.root();
    if (root === null || this.seen.size === 0) return;
    const reduced = reducedMotion();

    // Where the layout puts each row, without what is still running from the last change.
    for (const animation of this.running.values()) animation.cancel();
    this.running.clear();

    // Every place is read before anything is started. A place read after a row was set
    // moving makes the browser lay the whole list out again for that one answer, once for
    // each row, and a skip in a long queue then stalls (docs/design/motion.md, "The queue").
    const present = new Set<string>();
    const fresh: HTMLElement[] = [];
    const moved: { element: HTMLElement; dy: number }[] = [];
    const frame = root.getBoundingClientRect();
    for (const element of this.rows()) {
      const id = element.dataset.id;
      if (id === undefined) continue;
      present.add(id);
      if (reduced || id === except) continue;
      const before = this.seen.get(id);
      if (before === undefined) {
        fresh.push(element);
        continue;
      }
      const now = element.getBoundingClientRect();
      const dy = before.top - now.top;
      if (Math.abs(dy) < STILL) continue;
      // A row that was out of sight and still is travels unseen: it is left where it lies.
      const seenBefore = before.top < frame.bottom && before.top + before.height > frame.top;
      const seenNow = now.top < frame.bottom && now.bottom > frame.top;
      if (!seenBefore && !seenNow) continue;
      moved.push({ element, dy });
    }

    for (const element of fresh) {
      this.track(
        element,
        element.animate([{ opacity: 0 }, { opacity: 1 }], {
          duration: DURATION.enter,
          easing: EASE.enter,
        }),
      );
    }
    for (const { element, dy } of moved) {
      this.track(
        element,
        element.animate(
          [{ transform: `translateY(${dy}px)` }, { transform: "translateY(0)" }],
          { ...MOVE, composite: "add" },
        ),
      );
    }

    if (!reduced) {
      for (const [id, before] of this.seen) {
        // A row whose element now stands for another row was reused, not removed: its copy
        // would show the wrong row.
        if (present.has(id) || before.element.isConnected) continue;
        this.leave(root, frame, before);
      }
    }
    this.seen.clear();
  }

  private track(element: HTMLElement, animation: Animation): void {
    this.running.set(element, animation);
    animation.onfinish = () => {
      if (this.running.get(element) === animation) this.running.delete(element);
    };
  }

  /** A copy of a row that left, fading where the row was. It takes no space in the list. */
  private leave(root: HTMLElement, origin: DOMRect, before: Seen): void {
    const copy = before.element.cloneNode(true) as HTMLElement;
    copy.removeAttribute("data-id");
    copy.removeAttribute("data-upcoming");
    copy.setAttribute("aria-hidden", "true");
    copy.inert = true;
    Object.assign(copy.style, {
      position: "absolute",
      top: `${before.top - origin.top + root.scrollTop}px`,
      left: `${before.left - origin.left + root.scrollLeft}px`,
      width: `${before.width}px`,
      height: `${before.height}px`,
      margin: "0",
      pointerEvents: "none",
      transform: "none",
    });
    root.append(copy);
    const fade = copy.animate([{ opacity: 1 }, { opacity: 0 }], {
      duration: DURATION.exit,
      easing: EASE.exit,
    });
    fade.onfinish = () => copy.remove();
    fade.oncancel = () => copy.remove();
  }
}
