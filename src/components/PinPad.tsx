import { useEffect, useRef } from "react";

// The digit of a key press whatever the keyboard: AZERTY top row ("&é\"'…" without Shift, as on
// French and Algerian keyboards), numeric pad with Num Lock off, Arabic-Indic digits.
export function pinDigit(e: KeyboardEvent): string | null {
  if (e.ctrlKey || e.altKey || e.metaKey) return null;
  if (/^[0-9]$/.test(e.key)) return e.key;
  const arabic = "٠١٢٣٤٥٦٧٨٩۰۱۲۳۴۵۶۷۸۹".indexOf(e.key);
  if (arabic >= 0) return String(arabic % 10);
  const m = /^(?:Digit|Numpad)([0-9])$/.exec(e.code);
  return m ? m[1] : null;
}

// Touch-friendly PIN entry; the physical keyboard works too.
export default function PinPad({
  value,
  onChange,
  onSubmit,
  max = 6,
  disabled = false,
}: {
  value: string;
  onChange: (v: string) => void;
  // Gets the PIN typed, which can be newer than the last `value` rendered.
  onSubmit: (pin: string) => void;
  max?: number;
  disabled?: boolean;
}) {
  // Typed digits can come faster than a render: read and update the latest value, not the rendered one.
  const latest = useRef(value);
  latest.current = value;
  const set = (v: string) => {
    latest.current = v;
    onChange(v);
  };

  useEffect(() => {
    function onKey(e: KeyboardEvent) {
      if (disabled || e.repeat) return;
      const v = latest.current;
      const d = pinDigit(e);
      if (d !== null) v.length < max && set(v + d);
      else if (e.key === "Backspace") set(v.slice(0, -1));
      else if (e.key === "Enter" && v.length >= 4) onSubmit(v);
      else return;
      e.preventDefault();
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onChange, onSubmit, max, disabled]);

  const press = (d: string) => latest.current.length < max && set(latest.current + d);

  return (
    <div className="pinpad" dir="ltr">
      <div className="pin-dots" aria-label="PIN">
        {Array.from({ length: max }, (_, i) => (
          <span key={i} className={i < value.length ? "dot on" : "dot"} />
        ))}
      </div>
      <div className="pin-keys">
        {["1", "2", "3", "4", "5", "6", "7", "8", "9"].map((d) => (
          <button type="button" key={d} disabled={disabled} onClick={() => press(d)}>
            {d}
          </button>
        ))}
        <button type="button" disabled={disabled} onClick={() => set(latest.current.slice(0, -1))} aria-label="⌫">
          ⌫
        </button>
        <button type="button" disabled={disabled} onClick={() => press("0")}>
          0
        </button>
        <button type="button" className="primary" disabled={disabled || value.length < 4} onClick={() => onSubmit(latest.current)} aria-label="OK">
          OK
        </button>
      </div>
    </div>
  );
}
