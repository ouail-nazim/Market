import { createContext, useContext } from "react";
import { Business, Feature } from "./api/business";

// Every feature on: an older server, or the moment before the settings arrive, hides nothing.
export const ALL_ON: Business = {
  kind: "general",
  features: {
    serials: true, sav: true, services: true, variants: true, seasons: true, reservations: true, expiry: true,
    weighed: true, unit_price: true, cutting: true, loyalty: true, credit: true,
  },
  defaults: {
    tva: 19, uom: "unit", label_format: "medium", receipt_footer: "", receipt_footer_ar: "", warranty_months: 0,
    track_lots: false, serial_category_ids: [],
  },
};

export const BusinessContext = createContext<{ business: Business; reload: () => void }>({ business: ALL_ON, reload: () => {} });

// Last settings read: the printed receipt is drawn outside the app (its own frame) and reads its footer here.
let last: Business = ALL_ON;
export const lastBusiness = () => last;
export const keepBusiness = (b: Business) => {
  last = b;
};

export function useBusiness() {
  const { business, reload } = useContext(BusinessContext);
  return { business, reload, on: (f: Feature) => business.features[f] !== false };
}
