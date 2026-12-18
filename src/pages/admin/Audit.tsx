import { useEffect, useState } from "react";
import { api, AuditEntry } from "../../api";
import { Key, money, useT } from "../../i18n";
import { hasKey } from "./Admin";

const PAGE = 200;
// Detail fields that hold centimes.
const MONEY = new Set([
  "amount", "amount_ht", "total", "counted", "expected", "gap", "opening_float", "credit_limit", "last_price", "net", "due", "cash",
  "credit", "sale_price", "cost_price", "opening_balance", "points_value", "cents_per_point",
]);
const FILTERS: { value: string; label: Key }[] = [
  { value: "", label: "adm_all" },
  { value: "login", label: "adm_filter_login" },
  { value: "user", label: "adm_filter_user" },
  { value: "role", label: "adm_filter_role" },
  { value: "sale", label: "adm_filter_sale" },
  { value: "pos", label: "adm_filter_pos" },
  { value: "cash", label: "adm_filter_cash" },
  { value: "stock", label: "adm_filter_stock" },
  { value: "product", label: "adm_filter_product" },
  { value: "purchase", label: "adm_filter_purchase" },
  { value: "customer", label: "adm_filter_customer" },
  { value: "approval", label: "adm_filter_approval" },
  { value: "zakat", label: "adm_filter_zakat" },
  { value: "company", label: "adm_filter_company" },
  { value: "store", label: "adm_filter_store" },
  { value: "register", label: "adm_filter_register" },
  { value: "device", label: "adm_filter_device" },
  { value: "shop", label: "adm_filter_shop" },
  { value: "backup", label: "adm_filter_backup" },
];

export default function Audit() {
  const { t, err, lang } = useT();
  const [filter, setFilter] = useState("");
  const [userId, setUserId] = useState<number | null>(null);
  const [from, setFrom] = useState("");
  const [to, setTo] = useState("");
  const [users, setUsers] = useState<{ id: number; name: string }[]>([]);
  const [list, setList] = useState<AuditEntry[]>([]);
  const [more, setMore] = useState(false);
  const [error, setError] = useState("");

  async function load(offset: number) {
    try {
      const rows = await api.auditLog({ limit: PAGE, offset, action: filter || null, user_id: userId, from: from || null, to: to || null });
      setList((l) => (offset === 0 ? rows : [...l, ...rows]));
      setMore(rows.length === PAGE);
      setError("");
    } catch (x) {
      setError(err(x));
    }
  }

  useEffect(() => {
    load(0);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [filter, userId, from, to]);
  useEffect(() => {
    api.auditUsers().then(setUsers, () => {});
  }, []);

  // "name : Karim · amount : 1 200,00 DA" instead of raw JSON.
  const details = (text: string | null) => {
    if (!text) return "";
    let v: unknown;
    try {
      v = JSON.parse(text);
    } catch {
      return text;
    }
    if (!v || typeof v !== "object" || Array.isArray(v)) return JSON.stringify(v);
    const show = (k: string, x: unknown): string =>
      x === null || x === undefined ? "—"
        : typeof x === "boolean" ? t(x ? "adm_yes" : "adm_no")
        : typeof x === "number" && MONEY.has(k) ? money(x)
        : typeof x === "string" && hasKey(`till_method_${x}`) ? t(`till_method_${x}` as Key)
        : typeof x === "object" ? JSON.stringify(x)
        : String(x);
    return Object.entries(v as Record<string, unknown>)
      .map(([k, x]) => `${hasKey(`adm_d_${k}`) ? t(`adm_d_${k}` as Key) : k} : ${show(k, x)}`)
      .join(" · ");
  };

  const actionLabel = (a: string) => {
    const k = `audit_${a.replace(/\./g, "_")}`;
    // Approved till actions are logged under their permission name.
    const p = `perm_${a.replace(/\./g, "_")}`;
    return hasKey(k) ? t(k) : hasKey(p) ? t(p) : a;
  };
  const date = (d: string) => {
    const v = new Date(d.includes("T") || d.endsWith("Z") ? d : d.replace(" ", "T"));
    return isNaN(v.getTime()) ? d : v.toLocaleString(lang === "ar" ? "ar-DZ" : "fr-FR");
  };

  return (
    <>
      <div className="toolbar">
        <select aria-label={t("adm_action")} value={filter} onChange={(e) => setFilter(e.target.value)}>
          {FILTERS.map((f) => (
            <option key={f.value} value={f.value}>{t(f.label)}</option>
          ))}
        </select>
        <select aria-label={t("adm_user")} value={userId ?? ""} onChange={(e) => setUserId(e.target.value ? Number(e.target.value) : null)}>
          <option value="">{t("adm_all_users")}</option>
          {users.map((u) => (
            <option key={u.id} value={u.id}>{u.name}</option>
          ))}
        </select>
        <input type="date" aria-label={t("rep_from")} value={from} max={to || undefined} onChange={(e) => setFrom(e.target.value)} />
        <span className="muted">→</span>
        <input type="date" aria-label={t("rep_to")} value={to} min={from || undefined} onChange={(e) => setTo(e.target.value)} />
      </div>
      {error && <p className="msg error">{error}</p>}

      {list.length === 0 ? (
        <p className="empty">{t("nothing_yet")}</p>
      ) : (
        <div className="table-wrap">
          <table className="table">
            <thead>
              <tr>
                <th>{t("adm_date")}</th>
                <th>{t("adm_user")}</th>
                <th>{t("adm_store")}</th>
                <th>{t("adm_action")}</th>
                <th>{t("adm_target")}</th>
                <th>{t("adm_details")}</th>
                <th>{t("adm_approved_by")}</th>
              </tr>
            </thead>
            <tbody>
              {list.map((a) => (
                <tr key={a.id}>
                  <td className="nowrap">{date(a.date)}</td>
                  <td>{a.user}</td>
                  <td>{a.store}</td>
                  <td>{actionLabel(a.action)}</td>
                  <td>{a.target}</td>
                  <td className="details muted">{details(a.details)}</td>
                  <td>{a.approved_by}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      {more && (
        <button className="more" onClick={() => load(list.length)}>{t("adm_load_more")}</button>
      )}
    </>
  );
}
