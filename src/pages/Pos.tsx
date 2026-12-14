import { useEffect, useState } from "react";
import { Report, tillApi, TillState } from "../api/till";
import { useT } from "../i18n";
import { OpenSession, ReportScreen } from "./till/Session";
import Till from "./till/Till";
import "./till/till.css";

// No sale outside an open cash session: open one first, the Z report shows after closing.
export default function Pos() {
  const { t, err } = useT();
  const [state, setState] = useState<TillState | null>(null);
  const [z, setZ] = useState<Report | null>(null);
  const [error, setError] = useState("");

  const reload = () => tillApi.state().then(setState, (e) => setError(err(e)));
  useEffect(() => {
    reload();
  }, []);

  if (error) return <p className="msg error">{error}</p>;
  if (z) return <ReportScreen report={z} onDone={() => setZ(null)} />;
  if (!state) return <p className="empty">{t("till_loading")}</p>;
  if (!state.session) return <OpenSession state={state} onOpened={reload} />;
  return <Till session={state.session} denominations={state.denominations} onClosed={(report) => (setZ(report), reload())} />;
}
