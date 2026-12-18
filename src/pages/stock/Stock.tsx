import { ReactNode, useState } from "react";
import Sections from "../../components/Sections";
import { Feature } from "../../api/business";
import { useAuth } from "../../auth";
import { useBusiness } from "../../business";
import { Key, useT } from "../../i18n";
import Adjustments from "./Adjustments";
import History from "./History";
import Inventories from "./Inventories";
import Levels from "./Levels";
import Lots from "./Lots";
import Markdowns from "./Markdowns";
import Receipts from "./Receipts";
import Serials from "./Serials";
import Shelves from "./Shelves";
import ToOrder from "./ToOrder";
import Transform from "./Transform";
import Transfers from "./Transfers";
import Valuation from "./Valuation";
import "./stock.css";

type Tab = { id: string; label: Key; perm: string; feature?: Feature; view: (go: (tab: string, productId?: number) => void, productId: number | null) => ReactNode };

const TABS: Tab[] = [
  { id: "levels", label: "stk_tab_levels", perm: "stock.view", view: (go) => <Levels onHistory={(id) => go("history", id)} /> },
  { id: "receipts", label: "stk_tab_receipts", perm: "stock.view", view: () => <Receipts /> },
  { id: "transfers", label: "stk_tab_transfers", perm: "stock.view", view: () => <Transfers /> },
  { id: "adjustments", label: "stk_tab_adjustments", perm: "stock.view", view: () => <Adjustments /> },
  { id: "transform", label: "stk_tab_transform", perm: "stock.view", feature: "cutting", view: () => <Transform /> },
  { id: "inventories", label: "stk_tab_inventories", perm: "stock.view", view: () => <Inventories /> },
  { id: "shelves", label: "stk_tab_shelves", perm: "stock.view", view: () => <Shelves /> },
  { id: "serials", label: "ser_tab", perm: "stock.view", feature: "serials", view: () => <Serials /> },
  { id: "lots", label: "stk_tab_lots", perm: "stock.view", feature: "expiry", view: () => <Lots /> },
  { id: "markdowns", label: "stk_tab_markdowns", perm: "stock.view", feature: "expiry", view: () => <Markdowns /> },
  { id: "order", label: "stk_tab_order", perm: "stock.view", view: () => <ToOrder /> },
  { id: "valuation", label: "stk_tab_valuation", perm: "report.stock", view: () => <Valuation /> },
  { id: "history", label: "stk_tab_history", perm: "stock.view", view: (_, id) => <History productId={id} /> },
];

export default function Stock() {
  const { t } = useT();
  const { allowed } = useAuth();
  const { on } = useBusiness();
  const tabs = TABS.filter((tab) => allowed(tab.perm) && (!tab.feature || on(tab.feature)));
  const [active, setActive] = useState("levels");
  const [productId, setProductId] = useState<number | null>(null);
  const current = tabs.find((tab) => tab.id === active) ?? tabs[0];
  const go = (tab: string, id?: number) => {
    setProductId(id ?? null);
    setActive(tab);
  };

  if (!current) return <p className="empty">{t("err_forbidden")}</p>;

  return (
    <div className="page stock">
      <Sections items={tabs.map((tab) => ({ id: tab.id, label: t(tab.label) }))} current={current.id} onPick={(id) => go(id)} />
      <div key={current.id + (productId ?? "")}>{current.view(go, productId)}</div>
    </div>
  );
}
