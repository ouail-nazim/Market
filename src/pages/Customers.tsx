import { useState } from "react";
import Sections from "../components/Sections";
import { useAuth } from "../auth";
import { useBusiness } from "../business";
import { Key, useT } from "../i18n";
import { CREDIT, READ } from "./customers/common";
import Credit from "./customers/Credit";
import Invoices from "./customers/Invoices";
import List from "./customers/List";
import Promotions from "./customers/Promotions";
import Settings from "./customers/Settings";
import Sheet from "./customers/Sheet";
import "./customers/customers.css";

type Tab = "customers" | "credit" | "invoices" | "promotions" | "settings";
const PROMO_READ = ["stock.view", "product.edit", "product.price", "pos.sell", "customer.edit"];

const TABS: { id: Tab; label: Key; perms: string[] }[] = [
  { id: "customers", label: "cli_tab_customers", perms: READ },
  { id: "credit", label: "cli_tab_credit", perms: CREDIT },
  { id: "invoices", label: "cli_tab_invoices", perms: READ },
  { id: "promotions", label: "cli_tab_promotions", perms: PROMO_READ },
  { id: "settings", label: "cli_tab_settings", perms: ["admin.settings"] },
];

// The Clients app: the list and each customer's notebook, debts to collect, invoices, promotions and loyalty settings.
export default function Customers() {
  const { t } = useT();
  const { allowed } = useAuth();
  const { on } = useBusiness();
  const tabs = TABS.filter((x) => x.perms.some(allowed) && (x.id !== "credit" || on("credit")));
  const [tab, setTab] = useState<Tab>("customers");
  // Open customer sheet: a number, "new", or none (the list).
  const [sheet, setSheet] = useState<number | "new" | null>(null);
  const current = tabs.find((x) => x.id === tab) ?? tabs[0];

  if (!current) return <p className="empty">{t("err_forbidden")}</p>;
  const open = (id: number) => {
    setTab("customers");
    setSheet(id);
  };

  return (
    <div className="page cli">
      <Sections
        items={tabs.map((x) => ({ id: x.id, label: t(x.label) }))}
        current={current.id}
        onPick={(id) => {
          setTab(id as Tab);
          setSheet(null);
        }}
      />
      {current.id === "customers" &&
        (sheet === null ? (
          <List onOpen={setSheet} onNew={() => setSheet("new")} />
        ) : (
          <Sheet key={sheet} id={sheet === "new" ? null : sheet} onBack={() => setSheet(null)} onCreated={setSheet} />
        ))}
      {current.id === "credit" && <Credit onOpen={open} />}
      {current.id === "invoices" && <Invoices onOpen={open} />}
      {current.id === "promotions" && <Promotions />}
      {current.id === "settings" && <Settings />}
    </div>
  );
}
