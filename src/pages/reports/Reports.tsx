import { ComponentType, useEffect, useState } from "react";
import { Filters, reportsApi } from "../../api/reports";
import { useAuth } from "../../auth";
import Sections from "../../components/Sections";
import { Key, useT } from "../../i18n";
import { FiltersContext } from "./common";
import Dashboard from "./Dashboard";
import Income from "./Income";
import Losses from "./Losses";
import Products from "./Products";
import "./reports.css";
import Sales from "./Sales";
import Vat from "./Vat";
import Zakat from "./Zakat";
import ZReports from "./ZReports";

export type Section = "dashboard" | "sales" | "z" | "income" | "vat" | "products" | "losses" | "zakat";
const SECTIONS: { id: Section; key: Key; view: ComponentType }[] = [
  { id: "dashboard", key: "rep_s_dashboard", view: Dashboard },
  { id: "sales", key: "rep_s_sales", view: Sales },
  { id: "z", key: "rep_s_z", view: ZReports },
  { id: "income", key: "rep_s_income", view: Income },
  { id: "vat", key: "rep_s_vat", view: Vat },
  { id: "products", key: "rep_s_products", view: Products },
  { id: "losses", key: "rep_s_losses", view: Losses },
  { id: "zakat", key: "rep_s_zakat", view: Zakat },
];
const STORAGE = "reports.section";

export default function Reports({ initial }: { initial?: Section }) {
  const { t } = useT();
  const auth = useAuth();
  // Without the sales reports, a cashier sees only the Z reports of his own registers.
  const all = auth.allowed("report.sales");
  const shown = SECTIONS.filter((s) => (all ? s.id !== "zakat" || auth.allowed("report.zakat") : s.id === "z"));
  const [current, setCurrent] = useState<Section>(() => initial ?? (localStorage.getItem(STORAGE) as Section) ?? "dashboard");
  const [filters, setFilters] = useState<Filters>({ stores: [], registers: [], cashiers: [] });
  useEffect(() => {
    if (all) reportsApi.filters().then(setFilters, () => {});
  }, [all]);
  const pick = (id: string) => {
    localStorage.setItem(STORAGE, id);
    setCurrent(id as Section);
  };
  const section = shown.find((s) => s.id === current) ?? shown[0];
  const View = section.view;
  return (
    <FiltersContext.Provider value={filters}>
      <Sections items={shown.map((s) => ({ id: s.id, label: t(s.key) }))} current={section.id} onPick={pick} />
      <div className="rp">
        <View key={section.id} />
      </div>
    </FiltersContext.Provider>
  );
}
