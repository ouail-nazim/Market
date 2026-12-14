// Barcodes drawn as SVG for the shelf labels: EAN-13 when the code is a valid EAN-13, Code 128-B otherwise.

const L = ["0001101", "0011001", "0010011", "0111101", "0100011", "0110001", "0101111", "0111011", "0110111", "0001011"];
const R = L.map((p) => [...p].map((b) => (b === "1" ? "0" : "1")).join(""));
const G = R.map((p) => [...p].reverse().join(""));
// Which of the 6 left digits use the G table, chosen by the first digit.
const PARITY = ["LLLLLL", "LLGLGG", "LLGGLG", "LLGGGL", "LGLLGG", "LGGLLG", "LGGGLL", "LGLGLG", "LGLGGL", "LGGLGL"];

export function ean13Valid(code: string) {
  if (!/^\d{13}$/.test(code)) return false;
  const sum = [...code.slice(0, 12)].reduce((s, d, i) => s + Number(d) * (i % 2 ? 3 : 1), 0);
  return (10 - (sum % 10)) % 10 === Number(code[12]);
}

// 95 modules: "1" bar, "0" space.
export function ean13Modules(code: string) {
  const d = [...code].map(Number);
  let out = "101";
  for (let i = 1; i <= 6; i++) out += (PARITY[d[0]][i - 1] === "G" ? G : L)[d[i]];
  out += "01010";
  for (let i = 7; i <= 12; i++) out += R[d[i]];
  return out + "101";
}

// Bar and space widths of the 107 Code 128 symbols (103 = start A, 104 = start B, 105 = start C, 106 = stop).
const C128 = (
  "212222 222122 222221 121223 121322 131222 122213 122312 132212 221213 221312 231212 112232 122132 122231 113222 " +
  "123122 123221 223211 221132 221231 213212 223112 312131 311222 321122 321221 312212 322112 322211 212123 212321 " +
  "232121 111323 131123 131321 112313 132113 132311 211313 231113 231311 112133 112331 132131 113123 113321 133121 " +
  "313121 211331 231131 213113 213311 213131 311123 311321 331121 312113 312311 332111 314111 221411 431111 111224 " +
  "111422 121124 121421 141122 141221 112214 112412 122114 122411 142112 142211 241211 221114 413111 241112 134111 " +
  "111242 121142 121241 114212 124112 124211 411212 421112 421211 212141 214121 412121 111143 111341 131141 114113 " +
  "114311 411113 411311 113141 114131 311141 411131 211412 211214 211232 2331112"
).split(" ");

export function code128Modules(text: string) {
  const values = [...text].map((c) => {
    const v = c.charCodeAt(0) - 32;
    return v >= 0 && v < 95 ? v : 31; // "?" for what Code 128-B cannot carry
  });
  const check = values.reduce((s, v, i) => s + v * (i + 1), 104) % 103;
  return [104, ...values, check, 106]
    .map((v) => [...C128[v]].map((w, i) => (i % 2 ? "0" : "1").repeat(Number(w))).join(""))
    .join("");
}

// Runs of bars as rectangles, shifted by the quiet zone.
function bars(modules: string, x0: number, height: (i: number) => number) {
  const out = [];
  for (let i = 0; i < modules.length; i++) {
    if (modules[i] !== "1") continue;
    let j = i;
    while (modules[j + 1] === "1" && height(j + 1) === height(i)) j++;
    out.push(<rect key={i} x={x0 + i} y={0} width={j - i + 1} height={height(i)} />);
    i = j;
  }
  return out;
}

// barHeight is in modules: the SVG keeps its ratio and fits the box it is given.
export function Barcode({ code, barHeight = 50, className }: { code: string; barHeight?: number; className?: string }) {
  const text = 9;
  if (ean13Valid(code)) {
    const m = ean13Modules(code);
    // Guard bars go down into the digit line.
    const guard = (i: number) => i < 3 || (i >= 45 && i < 50) || i >= 92;
    const w = 11 + 95 + 7;
    const h = barHeight + text;
    const digit = (s: string, x: number, anchor: "start" | "middle") => (
      <text
        x={x}
        y={h - 1}
        fontSize={text}
        textAnchor={anchor}
        {...(anchor === "middle" ? { textLength: 38, lengthAdjust: "spacing" } : {})}
      >
        {s}
      </text>
    );
    return (
      <svg className={className} viewBox={`0 0 ${w} ${h}`} preserveAspectRatio="xMidYMid meet" role="img" aria-label={code}>
        <g fill="#000">{bars(m, 11, (i) => (guard(i) ? barHeight + text / 2 : barHeight))}</g>
        <g fill="#000" fontFamily="'OCR-B', 'Consolas', monospace">
          {digit(code[0], 2, "start")}
          {digit(code.slice(1, 7), 11 + 3 + 21, "middle")}
          {digit(code.slice(7), 11 + 50 + 21, "middle")}
        </g>
      </svg>
    );
  }
  const m = code128Modules(code);
  const w = 10 + m.length + 10;
  const h = barHeight + text + 1;
  return (
    <svg className={className} viewBox={`0 0 ${w} ${h}`} preserveAspectRatio="xMidYMid meet" role="img" aria-label={code}>
      <g fill="#000">{bars(m, 10, () => barHeight)}</g>
      <text x={w / 2} y={h - 1} fontSize={text} textAnchor="middle" fontFamily="Consolas, monospace" fill="#000">
        {code}
      </text>
    </svg>
  );
}
