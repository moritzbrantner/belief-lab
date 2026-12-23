"use client";

import { Table, type TableColumnDef } from "@moritzbrantner/tables/table";
import { Button } from "@moritzbrantner/ui/components/stable/button";
import {
  PageContent,
  PageDescription,
  PageHeader,
  PageTitle,
  SectionGrid,
  Surface,
  SurfaceContent,
  SurfaceDescription,
  SurfaceHeader,
  SurfaceTitle,
} from "@moritzbrantner/ui/shell";
import Link from "next/link";
import { Suspense, useEffect, useState } from "react";

import { type ExplainReport, explain, loadBelief, messageOf } from "../lib/belief";
import type { Example, Preset } from "../lib/examples";
import { download, fetchExample, mebibyte, pretty, siteUrl } from "../lib/files";
import { type Language, useLanguage } from "../lib/language";
import { useQuery } from "../lib/query";
import { type EvidenceText, evidenceText, exampleText } from "../lib/translations";
import { Details, FileField, Json, JsonField, SelectField, Status } from "./fields";
import { LanguageSelect } from "./language-select";

type Choice = { example?: string; run?: string };
type Inputs = { evidence: string; judgments: string; profile: string; settings: string };
type Message = { key?: EvidenceText; text?: string; failed?: boolean };

const profiles = ["semantic_research", "observe_only", "multimodal_research"];
const label = (language: Language, id: string) => exampleText[language]?.[id] ?? [id, ""];

export function Evidence({ examples }: { examples: Example[] }) {
  return (
    <Suspense fallback={<EvidenceView examples={examples} choice={{}} choose={() => {}} />}>
      <LinkedEvidence examples={examples} />
    </Suspense>
  );
}

function LinkedEvidence({ examples }: { examples: Example[] }) {
  const [query, setQuery] = useQuery();
  const choice = {
    example: query.get("example") ?? undefined,
    run: query.get("run") ?? undefined,
  };
  return (
    <EvidenceView examples={examples} choice={choice} choose={(next) => setQuery(next, "push")} />
  );
}

function analysis(inputs: Inputs, t: (key: EvidenceText) => string) {
  const settings = JSON.parse(inputs.settings) as unknown;
  if (!settings || Array.isArray(settings) || typeof settings !== "object") {
    throw new Error(t("invalidSettings"));
  }
  if ("BELIEF_POLICY_PROFILE" in settings) throw new Error(t("profileSetting"));
  const policy = { ...settings, BELIEF_POLICY_PROFILE: inputs.profile };
  return explain(inputs.evidence, inputs.judgments, policy);
}

function EvidenceView(props: {
  examples: Example[];
  choice: Choice;
  choose(choice: Choice): void;
}) {
  const { examples, choice, choose } = props;
  const language = useLanguage();
  const t = (key: EvidenceText) => evidenceText[language][key];

  const example = examples.find(({ id }) => id === choice.example) ?? examples[0]!;
  const preset = example.presets.find(({ id }) => id === choice.run) ?? example.presets[0]!;

  const [inputs, setInputs] = useState<Inputs>();
  const [report, setReport] = useState<ExplainReport>();
  const [message, setMessage] = useState<Message>({ key: "loading" });

  const analyze = (next: Inputs) => {
    setReport(undefined);
    try {
      const result = analysis(next, t);
      const rejected = result.outcome === "input_rejected";
      setReport(result);
      setMessage({ key: rejected ? "rejected" : "complete", failed: rejected });
    } catch (error) {
      setMessage({ text: messageOf(error), failed: true });
    }
  };
  const edit = (change: Partial<Inputs>) => {
    if (!inputs) return;
    setInputs({ ...inputs, ...change });
    setReport(undefined);
    setMessage({ key: "ready" });
  };
  const open = async (chosen: Preset, live = () => true) => {
    setReport(undefined);
    setMessage({ key: "loading" });
    try {
      await loadBelief();
      const next = await readPreset(chosen);
      if (!live()) return;
      setInputs(next);
      analyze(next);
    } catch (error) {
      if (live()) setMessage({ text: `${t("loadFailed")}: ${messageOf(error)}`, failed: true });
    }
  };

  useEffect(() => {
    let live = true;
    void open(preset, () => live);
    return () => {
      live = false;
    };
    // The address chooses the example. Everything else is edited in place.
  }, [preset]);

  const readFile = async (file: File, field: "evidence" | "judgments") => {
    if (file.size > mebibyte) setMessage({ key: "tooLarge", failed: true });
    else edit({ [field]: await file.text() });
  };

  return (
    <PageContent>
      <PageHeader>
        <div>
          <PageTitle>{t("title")}</PageTitle>
          <PageDescription>{t("intro")}</PageDescription>
        </div>
        <LanguageSelect language={language} label={t("language")} />
      </PageHeader>

      <Surface aria-label={t("example")} className="grid gap-4">
        <div className="grid gap-4 md:grid-cols-3">
          <SelectField
            label={t("example")}
            value={example.id}
            onValue={(id) => choose({ example: id })}
            options={examples.map(({ id }) => [id, label(language, id)[0]!])}
          />
          <SelectField
            label={t("preset")}
            value={preset.id}
            onValue={(run) => choose({ example: example.id, run })}
            options={example.presets.map(({ id }) => [id, id.replaceAll("_", " ")])}
            disabled={example.presets.length === 1}
          />
          <SelectField
            label={t("profile")}
            value={inputs?.profile ?? preset.profile}
            onValue={(profile) => edit({ profile })}
            options={profiles.map((profile) => [profile, profile])}
          />
        </div>
        <p>{label(language, example.id)[1]}</p>
        <div className="flex flex-wrap items-center gap-3">
          <Button disabled={!inputs} onClick={() => inputs && analyze(inputs)}>
            {t("analyze")}
          </Button>
          <Button variant="outline" onClick={() => void open(preset)}>
            {t("load")}
          </Button>
          <Status failed={message.failed}>{message.key ? t(message.key) : message.text}</Status>
        </div>
      </Surface>

      <Results report={report} language={language} />

      <Surface aria-label={t("sources")} className="grid gap-4">
        <SurfaceHeader>
          <SurfaceTitle>{t("sources")}</SurfaceTitle>
          <SurfaceDescription>{t("scripted")}</SurfaceDescription>
        </SurfaceHeader>
        <SectionGrid columns="two">
          {(["evidence", "judgments"] as const).map((field) => (
            <div key={field} className="grid content-start gap-3">
              <JsonField
                label={t(field)}
                value={inputs?.[field] ?? ""}
                onValue={(value) => edit({ [field]: value })}
              />
              <div className="flex flex-wrap items-center gap-3">
                <FileField
                  label={`${t(field)}: ${t("file")}`}
                  className="w-auto flex-1"
                  onFile={(file) => void readFile(file, field)}
                />
                {preset[field] ? (
                  <a className="underline" download href={siteUrl(preset[field])}>
                    {t(field === "evidence" ? "downloadEvidence" : "downloadJudgments")}
                  </a>
                ) : null}
              </div>
            </div>
          ))}
        </SectionGrid>
        <JsonField
          label={t("settings")}
          rows={3}
          value={inputs?.settings ?? "{}"}
          onValue={(settings) => edit({ settings })}
        />
      </Surface>

      <Surface aria-label={t("fullReport")} className="grid gap-4">
        <Details summary={t("fullReport")}>
          <Json id="report" value={report ? pretty(report) : ""} />
        </Details>
        <Button
          variant="outline"
          className="justify-self-start"
          disabled={!report}
          onClick={() => report && download("belief-report.json", pretty(report))}
        >
          {t("downloadReport")}
        </Button>
      </Surface>

      <SavedModelResult t={t} />
      <p className="text-sm text-muted-foreground">{t("footer")}</p>
    </PageContent>
  );
}

async function readPreset({ evidence, judgments, profile, settings }: Preset): Promise<Inputs> {
  const [evidenceJson, judgmentsJson] = await Promise.all([
    fetchExample(evidence),
    judgments ? fetchExample(judgments) : "",
  ]);
  return {
    evidence: evidenceJson,
    judgments: judgmentsJson,
    profile,
    settings: pretty(settings),
  };
}

type EvidenceRow = NonNullable<ExplainReport["batch"]>["evidence"][number];
type Inference = ExplainReport["inferences"][number];
type JudgmentRow = Inference["judgments"][number];

function Results({ report, language }: { report?: ExplainReport; language: Language }) {
  const t = (key: EvidenceText) => evidenceText[language][key];
  const evidence = report?.batch?.evidence ?? [];
  const inferences = report?.inferences ?? [];
  const admitted = evidence.filter(({ admission }) => admission.admitted).length;
  const beliefs = inferences.filter(({ belief }) => belief).length;
  const problem = report?.rejection?.reason ?? report?.batch?.import.reason;

  const columns: TableColumnDef<EvidenceRow>[] = [
    { id: "id", header: t("evidenceTitle"), accessor: "id", cellClassName: "wrap-anywhere" },
    { id: "class", header: t("class"), accessor: "class", cellClassName: "wrap-anywhere" },
    {
      id: "admission",
      header: t("admission"),
      accessor: ({ admission }) =>
        admission.admitted ? t("admitted") : admission.rejection_reasons.join("; "),
      cellClassName: "wrap-anywhere",
    },
  ];
  return (
    <SectionGrid columns="two">
      <Surface aria-label={t("evidenceTitle")} className="grid min-w-0 content-start gap-4">
        <SurfaceHeader>
          <SurfaceTitle>{t("evidenceTitle")}</SurfaceTitle>
        </SurfaceHeader>
        <SurfaceContent className="grid gap-4">
          {report ? (
            <p>
              {t("summary")
                .replace("{records}", String(evidence.length))
                .replace("{admitted}", String(admitted))
                .replace("{beliefs}", String(beliefs))}
            </p>
          ) : null}
          {problem ? <p className="wrap-anywhere text-destructive">{problem}</p> : null}
          {evidence.length ? (
            <Table
              ariaLabel={t("evidenceTitle")}
              density="compact"
              columns={columns}
              rows={evidence}
              rowKey="id"
            />
          ) : null}
        </SurfaceContent>
      </Surface>
      <Surface aria-label={t("results")} className="grid min-w-0 content-start gap-4">
        <SurfaceHeader>
          <SurfaceTitle>{t("results")}</SurfaceTitle>
        </SurfaceHeader>
        <SurfaceContent className="grid gap-6">
          {report?.batch && !inferences.length ? <p>{t("noInferences")}</p> : null}
          {inferences.map((inference) => (
            <InferenceResult key={inference.id} inference={inference} language={language} />
          ))}
        </SurfaceContent>
      </Surface>
    </SectionGrid>
  );
}

function InferenceResult({ inference, language }: { inference: Inference; language: Language }) {
  const t = (key: EvidenceText) => evidenceText[language][key];
  const { proposition, belief, judgments, provenance } = inference;
  const text = (value: unknown) => (typeof value === "string" ? value : JSON.stringify(value));
  const columns: TableColumnDef<JudgmentRow>[] = [
    { id: "id", header: t("judgment"), accessor: "id", cellClassName: "wrap-anywhere" },
    { id: "outcome", header: t("outcome"), accessor: "outcome" },
    {
      id: "score",
      header: t("score"),
      accessor: ({ confidence }) => `${confidence.value} ${confidence.semantics}`,
    },
    { id: "selection", header: t("selection"), accessor: ({ selection }) => selection ?? "" },
  ];
  return (
    <article className="grid min-w-0 gap-3">
      <h3 className="font-medium wrap-anywhere">
        {proposition.subject} {proposition.predicate} {text(proposition.object)}
      </h3>
      <p className="wrap-anywhere">
        {belief ? (
          <>
            <strong className="text-2xl tabular-nums">
              {belief.value.toLocaleString(language, { maximumFractionDigits: 4 })}
            </strong>{" "}
            {belief.semantics}
          </>
        ) : (
          `${t("nobelief")}. ${inference.status}: ${inference.reason ?? ""}`
        )}
      </p>
      {judgments.length ? (
        <Table
          ariaLabel={t("judgment")}
          density="compact"
          columns={columns}
          rows={judgments}
          rowKey="id"
        />
      ) : null}
      {provenance ? (
        <Details summary={t("provenance")}>
          <Json value={pretty(provenance)} />
        </Details>
      ) : null}
    </article>
  );
}

function SavedModelResult({ t }: { t(key: EvidenceText): string }) {
  const [shown, setShown] = useState("");
  const read = async (file: File) => {
    try {
      if (file.size > mebibyte) throw new Error(t("tooLarge"));
      const result = JSON.parse(await file.text()) as { schema?: string; schemaVersion?: number };
      if (result.schema !== "belief_semantic_result" || result.schemaVersion !== 1) {
        throw new Error(t("invalidResult"));
      }
      setShown(pretty(result));
    } catch (error) {
      setShown(messageOf(error));
    }
  };
  return (
    <Surface aria-label={t("modelTitle")} className="grid gap-4">
      <SurfaceHeader>
        <SurfaceTitle>{t("modelTitle")}</SurfaceTitle>
        <SurfaceDescription>{t("modelInfo")}</SurfaceDescription>
      </SurfaceHeader>
      <Json
        value={
          "scripts/build-pages.sh\ncargo run -- workbench\ncargo run -- decide examples/decisions/preference.json > result.json"
        }
      />
      <div className="flex flex-wrap gap-4">
        <Link className="underline" href="/local/">
          {t("openLocal")}
        </Link>
        <a className="underline" download href={siteUrl("examples/decisions/preference.json")}>
          {t("downloadRequest")}
        </a>
      </div>
      <p>{t("viewResult")}</p>
      <FileField label={t("modelResult")} className="max-w-md" onFile={(file) => void read(file)} />
      {shown ? <Json id="model-result" value={shown} /> : null}
    </Surface>
  );
}
