"use client";

import { Button } from "@moritzbrantner/ui/components/stable/button";
import { SectionGrid } from "@moritzbrantner/ui/shell";
import type { Ref } from "react";

import type { ExplainReport } from "../lib/belief";
import type { EvidenceText } from "../lib/evidence-text";
import type { Preset } from "../lib/examples";
import { download, pretty, siteUrl } from "../lib/files";
import type { Fault, Inputs } from "./evidence";
import { Details, FileField, Json, JsonField } from "./fields";
import { Panel } from "./panel";

export type InputField = "evidence" | "judgments" | "settings";

const texts = {
  evidence: { open: "openEvidence", save: "downloadEvidence" },
  judgments: { open: "openJudgments", save: "downloadJudgments" },
} as const;
const format =
  "https://github.com/moritzbrantner/belief-lab/blob/main/docs/GETTING_STARTED.md#explain-an-evidence-batch";

/** The files behind the page. They stay closed until someone wants to write JSON. */
export function InputFiles(props: {
  ref: Ref<HTMLDetailsElement>;
  t(key: EvidenceText): string;
  inputs?: Inputs;
  preset: Preset;
  report?: ExplainReport;
  fault?: Fault;
  someOff: boolean;
  /** Both are undefined in the exported page, which keeps no input: its fields are disabled. */
  onEdit: ((change: Partial<Inputs>) => void) | undefined;
  onFile: ((file: File, field: "evidence" | "judgments") => void) | undefined;
  onAnalyze(): void;
  onShowFault(fault: Fault): void;
}) {
  const { t, inputs, preset, report, fault, onEdit, onFile } = props;
  const problem = (field: InputField) =>
    fault?.field === field ? (
      <div className="grid justify-items-start gap-2 text-sm">
        <p className="wrap-anywhere text-destructive">{fault.reason}</p>
        {fault.line ? (
          <Button variant="outline" className="min-h-10" onClick={() => props.onShowFault(fault)}>
            {t("showLine").replace("{line}", String(fault.line))}
          </Button>
        ) : null}
      </div>
    ) : null;
  return (
    <Panel name={t("developers")}>
      <Details ref={props.ref} summary={t("developers")}>
        <p className="max-w-prose text-sm text-muted-foreground">
          {t("formatHelp")}{" "}
          <a className="underline" href={format}>
            {t("format")}
          </a>
        </p>
        {props.someOff ? <p className="max-w-prose text-sm">{t("offNote")}</p> : null}
        <SectionGrid columns="two">
          {(["evidence", "judgments"] as const).map((field) => (
            <div key={field} data-input={field} className="grid min-w-0 content-start gap-3">
              <JsonField
                label={t(field)}
                wrap="off"
                value={inputs?.[field] ?? ""}
                onValue={onEdit && ((value) => onEdit({ [field]: value }))}
              />
              {problem(field)}
              <FileField
                label={t(texts[field].open)}
                onFile={onFile && ((file) => onFile(file, field))}
              />
              {preset[field] ? (
                <a
                  className="inline-flex min-h-10 items-center justify-self-start underline"
                  download
                  href={siteUrl(preset[field])}
                >
                  {t(texts[field].save)}
                </a>
              ) : null}
            </div>
          ))}
        </SectionGrid>
        <div data-input="settings" className="grid gap-3">
          <JsonField
            label={t("settings")}
            rows={3}
            wrap="off"
            value={inputs?.settings ?? "{}"}
            onValue={onEdit && ((settings) => onEdit({ settings }))}
          />
          <p className="text-sm text-muted-foreground">{t("settingsHelp")}</p>
          {problem("settings")}
        </div>
        <div className="flex flex-wrap gap-3">
          <Button className="min-h-10" disabled={!inputs} onClick={props.onAnalyze}>
            {t("analyze")}
          </Button>
          <Button
            variant="outline"
            className="min-h-10"
            disabled={!report}
            onClick={() => report && download("belief-report.json", pretty(report))}
          >
            {t("downloadReport")}
          </Button>
        </div>
        <Details summary={t("fullReport")}>
          <Json id="report" value={report ? pretty(report) : ""} />
        </Details>
      </Details>
    </Panel>
  );
}
