import { FormEvent, useEffect, useState } from "react";
import BrandLogo from "../components/BrandLogo";
import { useT } from "../i18n";
import { FoundServer, station, StationInfo, StationKind, StationRole } from "../station";
import { useBranding } from "../theme";

// Desktop app: first launch, or "Type de poste" later. The server PC keeps the database; a till or the
// office PC uses the server's address (found on the LAN or typed).
export default function Station({ onDone, onCancel }: { onDone: () => void; onCancel: (() => void) | null }) {
  const { t, err } = useT();
  const { branding } = useBranding();
  const [info, setInfo] = useState<StationInfo | null>(null);
  const [role, setRole] = useState<StationRole | null>(null);
  const [kind, setKind] = useState<StationKind>("till");
  const [address, setAddress] = useState("");
  const [found, setFound] = useState<FoundServer[] | null>(null);
  const [searching, setSearching] = useState(false);
  const [message, setMessage] = useState<{ ok: boolean; text: string } | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    station.get().then((i) => {
      setInfo(i);
      // First launch: a single PC, which needs no network, is the most common case.
      setRole(i.config.role ?? "server");
      setKind(i.config.kind ?? "till");
      setAddress(i.config.server ?? "");
    });
  }, []);

  async function search() {
    setSearching(true);
    setMessage(null);
    const list = await station.discover().catch(() => []);
    setFound(list);
    if (list.length && !address) setAddress(list[0].address);
    setSearching(false);
  }

  useEffect(() => {
    if (role === "client" && found === null) search();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [role]);

  async function test() {
    setBusy(true);
    try {
      await station.test(address);
      setMessage({ ok: true, text: t("station_test_ok") });
    } catch (e) {
      setMessage({ ok: false, text: err(e) });
    }
    setBusy(false);
  }

  async function save(e: FormEvent) {
    e.preventDefault();
    if (!role) return;
    setBusy(true);
    try {
      if (role === "client") await station.test(address);
      await station.set(role === "client" ? { role, server: address, kind } : { role });
      onDone();
    } catch (x) {
      setMessage({ ok: false, text: err(x) });
    }
    setBusy(false);
  }

  if (!info) return null;
  const port = info.config.http_port;
  return (
    <div className="auth-screen">
      <form className="card auth-card" onSubmit={save}>
        <div className="auth-brand"><BrandLogo />{branding.name}</div>
        <h1>{t("station_title")}</h1>
        <p className="muted">{t("station_intro")}</p>

        <label className="auth-check">
          <input type="radio" name="role" checked={role === "server"} onChange={() => setRole("server")} />
          <span>
            {t("station_server")}
            <small className="muted">{t("station_server_hint")}</small>
          </span>
        </label>
        <label className="auth-check">
          <input type="radio" name="role" checked={role === "client"} onChange={() => setRole("client")} />
          <span>
            {t("station_client")}
            <small className="muted">{t("station_client_hint")}</small>
          </span>
        </label>

        {role === "server" && (
          <p className="muted">
            {info.lan_ips.length ? (
              <>
                {t("station_server_urls")}{" "}
                {info.lan_ips.map((ip) => <strong key={ip} dir="ltr">http://{ip}:{port} </strong>)}
              </>
            ) : (
              t("station_server_no_ip")
            )}
          </p>
        )}

        {role === "client" && (
          <>
            <label>
              {t("station_kind")}
              <select value={kind} onChange={(e) => setKind(e.target.value as StationKind)}>
                <option value="till">{t("station_kind_till")}</option>
                <option value="office">{t("station_kind_office")}</option>
              </select>
            </label>
            <label>
              {t("station_address")}
              <input
                required
                dir="ltr"
                placeholder="192.168.1.10"
                value={address}
                onChange={(e) => (setAddress(e.target.value), setMessage(null))}
              />
              <small className="muted">{t("station_address_hint")}</small>
            </label>
            {found && found.length > 0 && (
              <label>
                {t("station_search")}
                <select value={address} onChange={(e) => setAddress(e.target.value)}>
                  {!found.some((f) => f.address === address) && <option value={address}>{address}</option>}
                  {found.map((f) => (
                    <option key={f.address} value={f.address}>
                      {f.name ? `${f.name} (${f.address})` : f.address}
                    </option>
                  ))}
                </select>
              </label>
            )}
            {found && found.length === 0 && !searching && <p className="muted">{t("station_found_none")}</p>}
            <div className="toolbar">
              <button type="button" onClick={search} disabled={searching}>
                {t(searching ? "station_searching" : "station_search")}
              </button>
              <button type="button" onClick={test} disabled={busy || !address}>
                {t("station_test")}
              </button>
            </div>
          </>
        )}

        {message && <p className={`msg ${message.ok ? "ok" : "error"}`}>{message.text}</p>}
        <button type="submit" className="primary" disabled={busy || !role || (role === "client" && !address)}>
          {t("station_save")}
        </button>
        {onCancel && (
          <button type="button" onClick={onCancel}>
            {t("station_back")}
          </button>
        )}
      </form>
    </div>
  );
}
