import { Vat as Data, reportsApi, VatMonth } from "../../api/reports";
import { useT } from "../../i18n";
import {
  csvMoney, CsvButton, da, DocHeader, downloadCsv, fmtPeriod, PeriodPicker, periodText, PrintButton, ScopePicker, sumOf, useFilter, useLoad,
  usePrinter,
} from "./common";

const RATES = [19, 9, 0];
const daMinus = (c: number) => da(c ? -c : 0);
const rateOf = (rows: { rate: number; base: number; tva: number }[], rate: number) => rows.find((r) => r.rate === rate);

// Monthly VAT summary for the G50 declaration: VAT collected on sales, VAT paid on supplier invoices, balance.
export default function Vat() {
  const { t } = useT();
  const f = useFilter("year");
  const { data, error, loading } = useLoad(() => reportsApi.vat(f.filter), [JSON.stringify(f.filter)]);
  const printer = usePrinter();

  const csv = () => {
    if (!data) return;
    downloadCsv(`tva_g50_${f.filter.from}_${f.filter.to}.csv`, [
      [t("period"), ...RATES.flatMap((r) => [`${t("rep_vat_base")} ${r} %`, `${t("rep_tva_col")} ${r} %`]), t("rep_vat_collected"),
        t("till_stamp_duty"), t("rep_vat_deductible"), t("rep_vat_previous_credit"), t("rep_vat_due"), t("rep_vat_credit")],
      ...data.months.map((m) => [
        m.month, ...RATES.flatMap((r) => [csvMoney(rateOf(m.sales, r)?.base ?? 0), csvMoney(rateOf(m.sales, r)?.tva ?? 0)]),
        csvMoney(m.collected), csvMoney(m.stamp_duty), csvMoney(m.deductible_total), csvMoney(m.previous_credit), csvMoney(m.due), csvMoney(m.credit),
      ]),
    ]);
  };

  return (
    <div className="page">
      <div className="toolbar">
        <PeriodPicker period={f.period} onChange={f.setPeriod} presets={["month", "last_month", "year", "last_year", "custom"]} />
        <ScopePicker scope={f.scope} onChange={f.setScope} register={false} cashier={false} />
        <span className="spacer" />
        <CsvButton onClick={csv} />
        {data && <PrintButton onClick={() => printer.print(<VatDoc d={data} />)} />}
      </div>
      <p className="muted rp-hint">{t("rep_vat_intro")}</p>
      {error && <p className="msg error">{error}</p>}
      {!data && loading && <p className="empty">{t("rep_loading")}</p>}
      {data && data.months.length === 0 && <p className="empty">{t("rep_no_sales")}</p>}
      {data && data.months.length > 0 && (
        <div className="rp-sheet">
          <VatDoc d={data} />
        </div>
      )}
      {printer.portal}
    </div>
  );
}

function VatDoc({ d }: { d: Data }) {
  const { t, lang } = useT();
  const total = (k: keyof VatMonth) => sumOf(d.months, (m) => m[k] as number);
  // A month with only supplier invoices has no line in the sales table.
  const sold = d.months.filter((m) => m.ttc || m.stamp_duty);
  return (
    <article className="rp-doc">
      <DocHeader company={d.company} title={t("rep_vat_title")} subtitle={periodText(t, d.scope.from, d.scope.to)} scope={d.scope} />
      <section className="rp-dsection rp-break-ok">
        <h2>{t("rep_vat_sales")} <small>({t("rep_in_da")})</small></h2>
        <div className="table-wrap">
          <table className="rp-dtable rp-dense">
            <thead>
              <tr>
                <th>{t("period")}</th>
                {RATES.map((r) => (
                  <th key={r} className="num">{t("rep_vat_base_short")} {`⁦${r} %⁩`}</th>
                ))}
                <th className="num">{t("rep_vat_tva_short")} {"⁦9 %⁩"}</th>
                <th className="num">{t("rep_vat_tva_short")} {"⁦19 %⁩"}</th>
                <th className="num">{t("rep_vat_collected")}</th>
                <th className="num">{t("till_stamp_duty")}</th>
              </tr>
            </thead>
            <tbody>
              {sold.map((m) => (
                <tr key={m.month}>
                  <td className="nowrap">{fmtPeriod(m.month, lang)}</td>
                  {RATES.map((r) => (
                    <td key={r} className="num">{da(rateOf(m.sales, r)?.base ?? 0)}</td>
                  ))}
                  <td className="num">{da(rateOf(m.sales, 9)?.tva ?? 0)}</td>
                  <td className="num">{da(rateOf(m.sales, 19)?.tva ?? 0)}</td>
                  <td className="num"><strong>{da(m.collected)}</strong></td>
                  <td className="num">{da(m.stamp_duty)}</td>
                </tr>
              ))}
            </tbody>
            {sold.length > 1 && (
              <tfoot>
                <tr>
                  <td>{t("total")}</td>
                  {RATES.map((r) => (
                    <td key={r} className="num">{da(sumOf(sold, (m) => rateOf(m.sales, r)?.base ?? 0))}</td>
                  ))}
                  <td className="num">{da(sumOf(sold, (m) => rateOf(m.sales, 9)?.tva ?? 0))}</td>
                  <td className="num">{da(sumOf(sold, (m) => rateOf(m.sales, 19)?.tva ?? 0))}</td>
                  <td className="num">{da(sumOf(sold, (m) => m.collected))}</td>
                  <td className="num">{da(sumOf(sold, (m) => m.stamp_duty))}</td>
                </tr>
              </tfoot>
            )}
          </table>
        </div>
      </section>
      <section className="rp-dsection rp-break-ok">
        <h2>{t("rep_vat_balance")} <small>({t("rep_in_da")})</small></h2>
        <div className="table-wrap">
          <table className="rp-dtable rp-dense">
            <thead>
              <tr>
                <th>{t("period")}</th>
                <th className="num">{t("rep_vat_collected")}</th>
                <th className="num">{t("rep_vat_purchases")}</th>
                <th className="num">{t("rep_vat_credit_notes")}</th>
                <th className="num">{t("rep_vat_previous_credit")}</th>
                <th className="num">{t("rep_vat_due")}</th>
                <th className="num">{t("rep_vat_credit")}</th>
              </tr>
            </thead>
            <tbody>
              {d.months.map((m) => (
                <tr key={m.month}>
                  <td className="nowrap">{fmtPeriod(m.month, lang)}</td>
                  <td className="num">{da(m.collected)}</td>
                  <td className="num">{daMinus(m.deductible_total + m.credit_notes)}</td>
                  <td className="num">{da(m.credit_notes)}</td>
                  <td className="num">{daMinus(m.previous_credit)}</td>
                  <td className="num"><strong>{da(m.due)}</strong></td>
                  <td className="num">{da(m.credit)}</td>
                </tr>
              ))}
            </tbody>
            {d.months.length > 1 && (
              <tfoot>
                <tr>
                  <td>{t("total")}</td>
                  <td className="num">{da(total("collected"))}</td>
                  <td className="num">{daMinus(total("deductible_total") + total("credit_notes"))}</td>
                  <td className="num">{da(total("credit_notes"))}</td>
                  <td className="num"></td>
                  <td className="num">{da(total("due"))}</td>
                  <td className="num">{da(d.months[d.months.length - 1].credit)}</td>
                </tr>
              </tfoot>
            )}
          </table>
        </div>
        <p className="rp-dnote">{t("rep_vat_note")}</p>
      </section>
    </article>
  );
}
