import { DEVELOPER } from "../../developer";
import { useT } from "../../i18n";

// Who made the software and how to reach him: support, renewal of the licence, new features.
export default function Developer() {
  const { t } = useT();
  const rows: [string, string, string | null][] = [
    [t("devinfo_name"), DEVELOPER.name, null],
    ...DEVELOPER.phones.map((p): [string, string, string | null] => [t("devinfo_phone"), p, `tel:${p.replace(/\s/g, "")}`]),
    [t("devinfo_email"), DEVELOPER.email, DEVELOPER.email ? `mailto:${DEVELOPER.email}` : null],
  ];
  return (
    <div className="card">
      <h2>{t("devinfo_title")}</h2>
      <p className="muted">{t("devinfo_intro")}</p>
      <dl className="dev-contact">
        {rows.filter(([, v]) => v).map(([label, value, href]) => (
          <div key={label + value}>
            <dt>{label}</dt>
            <dd><bdi dir="ltr">{href ? <a href={href}>{value}</a> : value}</bdi></dd>
          </div>
        ))}
      </dl>
    </div>
  );
}
