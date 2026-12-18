import { ReactNode, useState } from "react";
import Sections from "../components/Sections";
import { Feature } from "../api/business";
import { useAuth } from "../auth";
import { useBusiness } from "../business";
import { Key, useT } from "../i18n";
import Articles from "./catalog/Articles";
import Attributes from "./catalog/Attributes";
import Categories from "./catalog/Categories";
import Import from "./catalog/Import";
import PriceLists from "./catalog/PriceLists";
import Labels from "./catalog/Labels";
import ScaleSettings from "./catalog/ScaleSettings";
import "./catalog/catalog.css";

const READ = ["stock.view", "product.edit", "product.price", "product.import"];

const TABS: { id: string; label: Key; perms: string[]; view: () => ReactNode; feature?: Feature }[] = [
  { id: "articles", label: "cat_tab_articles", perms: READ, view: () => <Articles /> },
  { id: "categories", label: "cat_tab_categories", perms: READ, view: () => <Categories /> },
  { id: "attributes", label: "cat_tab_attributes", perms: READ, view: () => <Attributes />, feature: "variants" },
  { id: "prices", label: "cat_tab_prices", perms: READ, view: () => <PriceLists /> },
  { id: "labels", label: "lbl_tab", perms: ["product.labels"], view: () => <Labels /> },
  { id: "import", label: "cat_tab_import", perms: ["product.import"], view: () => <Import /> },
  { id: "settings", label: "cat_tab_settings", perms: ["admin.settings", "product.edit"], view: () => <ScaleSettings />, feature: "weighed" },
];

export default function Products() {
  const { t } = useT();
  const { allowed } = useAuth();
  const { on } = useBusiness();
  const tabs = TABS.filter((tab) => tab.perms.some(allowed) && (!tab.feature || on(tab.feature)));
  const [active, setActive] = useState<string | null>(null);
  const current = tabs.find((tab) => tab.id === active) ?? tabs[0];

  if (!current) return <p className="empty">{t("err_forbidden")}</p>;

  return (
    <div className="page catalog">
      <Sections items={tabs.map((tab) => ({ id: tab.id, label: t(tab.label) }))} current={current.id} onPick={setActive} />
      {current.view()}
    </div>
  );
}
