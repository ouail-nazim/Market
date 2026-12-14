import { createContext, useCallback, useContext, useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import Icon from "./Icon";

// The sections of the open app sit in the top bar, like an ERP menu; the shell gives the slot.
export const SectionSlot = createContext<HTMLElement | null>(null);

// Too many sections for the screen: the bar scrolls sideways (wheel, swipe, arrows at the ends)
// and always shows the open section. scrollBy works in screen pixels, so the same code serves RTL.
export default function Sections({
  items,
  current,
  onPick,
}: {
  items: { id: string; label: string }[];
  current: string;
  onPick: (id: string) => void;
}) {
  const slot = useContext(SectionSlot);
  const bar = useRef<HTMLDivElement>(null);
  const [more, setMore] = useState({ start: false, end: false });

  const measure = useCallback(() => {
    const el = bar.current;
    if (!el) return;
    const pos = Math.abs(el.scrollLeft);
    const max = el.scrollWidth - el.clientWidth;
    setMore((m) => {
      const next = { start: pos > 1, end: pos < max - 1 };
      return m.start === next.start && m.end === next.end ? m : next;
    });
  }, []);

  useEffect(() => {
    const el = bar.current;
    if (!el) return;
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    return () => ro.disconnect();
  }, [slot, measure]);

  useLayoutEffect(() => {
    const el = bar.current;
    const tab = el?.querySelector<HTMLElement>('[aria-selected="true"]');
    if (!el || !tab) return;
    const t = tab.getBoundingClientRect();
    const b = el.getBoundingClientRect();
    const margin = Math.min(48, b.width / 6);
    if (t.left < b.left + margin) el.scrollBy({ left: t.left - b.left - margin });
    else if (t.right > b.right - margin) el.scrollBy({ left: t.right - b.right + margin });
    measure();
  }, [current, slot, items.length, measure]);

  const page = (towardEnd: boolean) => {
    const el = bar.current;
    if (!el) return;
    const rtl = getComputedStyle(el).direction === "rtl";
    const step = el.clientWidth * 0.7 * (towardEnd ? 1 : -1) * (rtl ? -1 : 1);
    el.scrollBy({ left: step, behavior: "smooth" });
  };

  const overflow = more.start || more.end;
  const tabs = (
    <div className={`sections-bar${overflow ? " overflow" : ""}${more.start ? " more-start" : ""}${more.end ? " more-end" : ""}`}>
      {overflow && (
        <button type="button" className="sections-arrow start" tabIndex={-1} aria-hidden="true" disabled={!more.start} onClick={() => page(false)}>
          <Icon name="chevron" size={18} />
        </button>
      )}
      <div
        className="sections"
        role="tablist"
        ref={bar}
        onScroll={measure}
        onWheel={(e) => {
          const el = bar.current;
          if (!el || !overflow || Math.abs(e.deltaX) > Math.abs(e.deltaY)) return;
          const rtl = getComputedStyle(el).direction === "rtl";
          el.scrollBy({ left: e.deltaY * (rtl ? -1 : 1) });
        }}
      >
        {items.map((s) => (
          <button
            key={s.id}
            role="tab"
            aria-selected={s.id === current}
            className={s.id === current ? "active" : ""}
            onClick={() => onPick(s.id)}
          >
            {s.label}
          </button>
        ))}
      </div>
      {overflow && (
        <button type="button" className="sections-arrow end" tabIndex={-1} aria-hidden="true" disabled={!more.end} onClick={() => page(true)}>
          <Icon name="chevron" size={18} />
        </button>
      )}
    </div>
  );
  return slot ? createPortal(tabs, slot) : tabs;
}
