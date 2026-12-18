// One margin everywhere (article form and sheet, receipts, reports): sale prices include VAT, costs do not,
// so the margin is taken without VAT and given in % of the purchase price (taux de marge).
export const priceHt = (ttc: number, tva: number) => Math.round((ttc * 100) / (100 + tva));

export const marginRate = (ht: number, cost: number) => (cost > 0 ? ((ht - cost) / cost) * 100 : null);

export const priceMargin = (ttc: number, tva: number, cost: number) => marginRate(priceHt(ttc, tva), cost);
