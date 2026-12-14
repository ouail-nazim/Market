import { useState } from "react";
import Sections from "../../components/Sections";
import { useAuth } from "../../auth";
import { Key, useT } from "../../i18n";
import Debts from "./Debts";
import Expenses, { EXPENSES_EDIT, EXPENSES_VIEW } from "./Expenses";
import Orders from "./Orders";
import Register from "./Register";
import Suppliers from "./Suppliers";
import "./purchases.css";

type Tab = "suppliers" | "orders" | "debts" | "expenses" | "register";
const TABS: { id: Tab; label: Key }[] = [
  { id: "suppliers", label: "pur_tab_suppliers" },
  { id: "orders", label: "pur_tab_orders" },
  { id: "debts", label: "pur_tab_debts" },
  { id: "expenses", label: "pur_tab_expenses" },
  { id: "register", label: "pur_tab_register" },
];

export default function Purchases() {
  const { t } = useT();
  const { allowed } = useAuth();
  const [tab, setTab] = useState<Tab>("suppliers");
  // A new order started from a supplier sheet; the key remounts the orders section.
  const [start, setStart] = useState<{ supplier: number | null; n: number }>({ supplier: null, n: 0 });

  if (!allowed("purchase.view")) return <p className="empty">{t("err_forbidden")}</p>;

  const pick = (id: string) => {
    setStart({ supplier: null, n: start.n + 1 });
    setTab(id as Tab);
  };

  return (
    <div className="page pur">
      <Sections
        items={TABS.filter((x) => x.id !== "expenses" || allowed(EXPENSES_EDIT) || allowed(EXPENSES_VIEW)).map((x) => ({ id: x.id, label: t(x.label) }))}
        current={tab}
        onPick={pick}
      />
      <div key={`${tab}-${start.n}`}>
        {tab === "suppliers" && (
          <Suppliers
            onOrder={(supplier) => {
              setStart({ supplier, n: start.n + 1 });
              setTab("orders");
            }}
          />
        )}
        {tab === "orders" && <Orders start={start.supplier} />}
        {tab === "debts" && <Debts />}
        {tab === "expenses" && <Expenses />}
        {tab === "register" && <Register />}
      </div>
    </div>
  );
}
