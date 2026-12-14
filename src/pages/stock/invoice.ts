// The supplier invoice of a receipt, computed live on screen. Same rules as `invoice()` in src-tauri/src/purchase.rs:
// keep them in step. Amounts in centimes.
export const TVA_RATES = [0, 9, 19] as const;

export interface InvoiceHead {
  discount_pct: number;
  discount_amount: number;
  costs: number;
  costs_tva: number;
  costs_on_invoice: boolean | number;
  stamp: number;
}

export interface InvoiceLine {
  qty: number;
  free_qty: number;
  price: number;
  discount: number;
  tva_rate: number;
}

export interface Invoice {
  linesHt: number;
  discount: number;
  costs: number;
  ht: number;
  taxes: { rate: number; base: number; tva: number }[];
  tva: number;
  stamp: number;
  ttc: number;
  lineHt: number[];
  unitCost: number[];
}

const n = (x: number) => (Number.isFinite(x) ? x : 0);

export function computeInvoice(h: InvoiceHead, lines: InvoiceLine[]): Invoice {
  const net = lines.map((l) => n(l.qty) * n(l.price) * (1 - n(l.discount) / 100));
  const sum = net.reduce((a, b) => a + b, 0);
  const linesHt = Math.round(sum);
  const discount = h.discount_amount > 0 ? Math.min(h.discount_amount, Math.max(linesHt, 0)) : Math.round((sum * n(h.discount_pct)) / 100);
  const keep = sum > 0 ? 1 - discount / sum : 1;
  const base = net.map((x) => x * keep);
  const costs = h.costs_on_invoice ? n(h.costs) : 0;
  const rates = new Map<number, number>();
  lines.forEach((l, i) => rates.set(l.tva_rate, (rates.get(l.tva_rate) ?? 0) + base[i]));
  if (costs !== 0) rates.set(h.costs_tva, (rates.get(h.costs_tva) ?? 0) + costs);
  const ht = linesHt - discount + costs;
  const taxes = [...rates.entries()].sort((a, b) => a[0] - b[0]).map(([rate, b]) => ({ rate, base: Math.round(b), tva: 0 }));
  // The cent lost by rounding each base goes to the biggest one.
  const diff = ht - taxes.reduce((a, t) => a + t.base, 0);
  if (diff !== 0 && taxes.length) taxes.reduce((m, t) => (t.base >= m.base ? t : m)).base += diff;
  for (const t of taxes) t.tva = Math.round((t.base * t.rate) / 100);
  const kept = taxes.filter((t) => t.base !== 0 || t.tva !== 0);
  const tva = kept.reduce((a, t) => a + t.tva, 0);
  const sumBase = base.reduce((a, b) => a + b, 0);
  const unitCost = lines.map((l, i) => {
    const units = n(l.qty) + n(l.free_qty);
    const spread = sumBase > 0 ? (n(h.costs) * base[i]) / sumBase : 0;
    return units > 0 ? (base[i] + spread) / units : n(l.price) * (1 - n(l.discount) / 100);
  });
  const stamp = n(h.stamp);
  return { linesHt, discount, costs, ht, taxes: kept, tva, stamp, ttc: ht + tva + stamp, lineHt: net.map(Math.round), unitCost };
}
