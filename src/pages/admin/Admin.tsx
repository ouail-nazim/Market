import { ReactNode, useState } from "react";
import Sections from "../../components/Sections";
import { useAuth } from "../../auth";
import { hasKey, Key, useT } from "../../i18n";
import Activity from "../activity/Activity";
import Audit from "./Audit";
import Backup from "./Backup";
import Company from "./Company";
import Developer from "./Developer";
import Devices from "./Devices";
import Licence from "../licence/Licence";
import Roles from "./Roles";
import Shop from "./Shop";
import Stores from "./Stores";
import TillSettings from "./TillSettings";
import Users from "./Users";
import "./admin.css";

export { hasKey };

export function useRoleName() {
  const { t } = useT();
  return (role: { code: string | null; name: string }) => {
    const k = `role_${role.code}`;
    return role.code && hasKey(k) ? t(k) : role.name;
  };
}

const TABS: { id: string; label: Key; perm: string | null; view: () => ReactNode }[] = [
  { id: "users", label: "admin_users", perm: "admin.users", view: () => <Users /> },
  { id: "roles", label: "admin_roles", perm: "admin.roles", view: () => <Roles /> },
  { id: "stores", label: "admin_stores", perm: "admin.settings", view: () => <Stores /> },
  { id: "devices", label: "adm_devices_tab", perm: "admin.devices", view: () => <Devices /> },
  { id: "company", label: "admin_company", perm: "admin.settings", view: () => <Company /> },
  { id: "activity", label: "biz_tab", perm: "admin.settings", view: () => <Activity /> },
  { id: "shop", label: "shop_tab", perm: "admin.settings", view: () => <Shop /> },
  { id: "till", label: "adm_till_tab", perm: "admin.settings", view: () => <TillSettings /> },
  { id: "licence", label: "lic_tab", perm: "admin.settings", view: () => <Licence /> },
  { id: "backup", label: "adm_backup_tab", perm: "admin.settings", view: () => <Backup /> },
  { id: "audit", label: "admin_audit", perm: "admin.audit", view: () => <Audit /> },
  { id: "developer", label: "devinfo_tab", perm: null, view: () => <Developer /> },
];

export default function Admin() {
  const { t } = useT();
  const { can } = useAuth();
  const tabs = TABS.filter((tab) => tab.perm === null || can(tab.perm));
  const [active, setActive] = useState<string | null>(null);
  const current = tabs.find((tab) => tab.id === active) ?? tabs[0];

  if (!current) return <p className="empty">{t("err_forbidden")}</p>;

  return (
    <div className="page admin">
      <Sections items={tabs.map((tab) => ({ id: tab.id, label: t(tab.label) }))} current={current.id} onPick={setActive} />
      {current.view()}
    </div>
  );
}
