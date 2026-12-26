"use client";

import { Table } from "@moritzbrantner/tables/table";
import { Button } from "@moritzbrantner/ui/components/stable/button";
import { PageContent, SectionGrid } from "@moritzbrantner/ui/shell";
import { useEffect, useState } from "react";

import { messageOf } from "../lib/belief";
import { download, fetchExample, mebibyte, pretty } from "../lib/files";
import { type Language, useLanguage } from "../lib/language";
import { useSessionToken } from "../lib/session";
import { type LocalText, localText } from "../lib/translations";
import { Details, FileField, Json, JsonField, SelectField, Status } from "./fields";
import { LanguageSelect } from "./language-select";
import { Heading, Panel } from "./panel";

type Request = {
  schema?: string;
  schemaVersion?: number;
  state?: string;
  question?: string;
  options?: { id: string; description: string }[];
  provider?: { kind?: string; tier?: string; scores?: Record<string, number> };
};
type Result =
  | { status: "error"; error: { code: string; message: string } }
  | {
      status: "ok";
      error?: undefined;
      judgment: { outcome: string };
      belief: { value: number; semantics: string } | null;
      decision: {
        provider: string;
        model: string;
        modelRevision: string;
        scores: Record<string, number>;
      };
      request: { evidence: { evidence: EvidenceReference[] } };
    };
type EvidenceReference = {
  id: string;
  source: { repository: string; recordId: string; revision: string };
  producer: { name: string; revision: string };
};
type Message = { key: LocalText; detail?: string };

const scripted = { supports: 0.9, contradicts: 0.05, unknown: 0.05 };
const example = "examples/decisions/preference.json";
const guide =
  "https://github.com/moritzbrantner/belief-lab/blob/main/docs/WORKBENCH.md#run-models-interactively";

export function LocalModel() {
  const language = useLanguage();
  const t = (key: LocalText) => localText[language][key];
  const token = useSessionToken();
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<Message>({ key: "loading" });
  const [result, setResult] = useState<Result>();

  const read = (value: string) => {
    if (new TextEncoder().encode(value).length > mebibyte) throw new Error(t("tooLarge"));
    const request = JSON.parse(value) as Request;
    if (request.schema !== "belief_semantic_request" || request.schemaVersion !== 1) {
      throw new Error(t("invalid"));
    }
    return request;
  };
  const show = (value: string) => {
    setText(value);
    setResult(undefined);
    try {
      read(value);
      setMessage({ key: "ready" });
    } catch (error) {
      setMessage({ key: "failed", detail: messageOf(error) });
    }
  };
  const loadExample = () =>
    fetchExample(example).then(
      (value) => show(pretty(JSON.parse(value))),
      (error: unknown) => setMessage({ key: "failed", detail: messageOf(error) }),
    );
  useEffect(() => void loadExample(), []);

  const chooseModel = (model: string) => {
    try {
      const provider =
        model === "fixture"
          ? { kind: "fixture", scores: scripted }
          : { kind: "semif", tier: model };
      show(pretty({ ...read(text), provider }));
    } catch (error) {
      setMessage({ key: "failed", detail: messageOf(error) });
    }
  };
  const run = async () => {
    setResult(undefined);
    setBusy(true);
    setMessage({ key: "running" });
    try {
      read(text); // Helps with typing errors. Rust checks the original text itself.
      const response = await fetch("/api/decide", {
        method: "POST",
        headers: { "Content-Type": "application/json", "X-Belief-Token": token ?? "" },
        body: text,
      });
      const answer = (await response.json()) as Result;
      setResult(answer);
      setMessage(
        answer.status === "ok"
          ? { key: "complete" }
          : { key: "failed", detail: answer.error.message },
      );
    } catch (error) {
      setMessage({ key: "failed", detail: messageOf(error) });
    } finally {
      setBusy(false);
    }
  };

  // Without a session a valid request cannot run, so the page says how to get one.
  const shown: Message = !token && message.key === "ready" ? { key: "disconnected" } : message;
  const failed = shown.key === "failed";
  return (
    <PageContent>
      <Heading title={t("title")} description={t("intro")}>
        <LanguageSelect language={language} label={t("language")} />
      </Heading>
      {token ? null : <Needs t={t} />}
      <SectionGrid columns="two">
        <Panel name={t("requestTitle")} title={t("requestTitle")}>
          <Question t={t} text={text} />
          <fieldset disabled={busy} className="grid min-w-0 gap-4">
            <SelectField
              label={t("model")}
              value={modelOf(text)}
              onValue={chooseModel}
              options={[
                ...(modelOf(text) ? [] : [["", ""] as const]),
                ["phone", t("phone")],
                ["desktop", t("desktop")],
                ["high-memory", t("highMemory")],
                ["fixture", t("fixture")],
              ]}
            />
            <div className="flex flex-wrap items-center gap-3">
              <Button className="min-h-10" disabled={!token || busy} onClick={() => void run()}>
                {t("run")}
              </Button>
              <Button variant="outline" className="min-h-10" onClick={() => void loadExample()}>
                {t("load")}
              </Button>
            </div>
            <Status failed={failed}>
              {t(shown.key)}
              {shown.detail ? `: ${shown.detail}` : ""}
            </Status>
            <Details summary={t("developers")}>
              <p className="text-sm text-muted-foreground">{t("requestHelp")}</p>
              <JsonField label={t("requestJson")} rows={18} value={text} onValue={show} />
              <FileField
                label={t("file")}
                onFile={(file) =>
                  file.size > mebibyte
                    ? setMessage({ key: "failed", detail: t("tooLarge") })
                    : void file.text().then(show)
                }
              />
            </Details>
          </fieldset>
          <p className="text-sm text-muted-foreground">{t("downloadHelp")}</p>
        </Panel>
        <Panel name={t("resultTitle")} title={t("resultTitle")}>
          {result ? <Decision result={result} language={language} /> : <p>{t("noResult")}</p>}
          <Button
            variant="outline"
            className="min-h-10 justify-self-start"
            disabled={!result}
            onClick={() => result && download("belief-result.json", pretty(result))}
          >
            {t("download")}
          </Button>
          <Details summary={t("full")}>
            <Json id="json" value={result ? pretty(result) : ""} />
          </Details>
        </Panel>
      </SectionGrid>
      <p className="text-sm text-muted-foreground">{t("footer")}</p>
    </PageContent>
  );
}

/** What it takes to run a model, before anyone starts anything. */
function Needs({ t }: { t(key: LocalText): string }) {
  return (
    <Panel name={t("needsTitle")} title={t("needsTitle")} description={t("startHere")}>
      <Json value={"scripts/build-pages.sh\ncargo run -- workbench"} />
      <ul className="grid max-w-prose list-disc gap-1 pl-5">
        <li>{t("needSoftware")}</li>
        <li>{t("needDisk")}</li>
        <li>{t("needPrivacy")}</li>
        <li>{t("needNothing")}</li>
      </ul>
      <a className="inline-flex min-h-10 items-center justify-self-start underline" href={guide}>
        {t("guide")}
      </a>
    </Panel>
  );
}

/** The request as a person would read it. While the text is not a request, nothing is shown. */
function Question({ t, text }: { t(key: LocalText): string; text: string }) {
  const { state, question, options } = parse(text);
  if (!state || !question || !Array.isArray(options)) return null;
  return (
    <dl className="grid gap-3 wrap-anywhere">
      <div>
        <dt className="text-sm font-medium">{t("reads")}</dt>
        <dd className="border-l-2 pl-3 whitespace-pre-wrap">{state}</dd>
      </div>
      <div>
        <dt className="text-sm font-medium">{t("asked")}</dt>
        <dd>{question}</dd>
      </div>
      <div>
        <dt className="text-sm font-medium">{t("answers")}</dt>
        {options.map(({ id, description }) => (
          <dd key={id}>{description}</dd>
        ))}
      </div>
    </dl>
  );
}

function parse(text: string): Request {
  try {
    return (JSON.parse(text) as Request | null) ?? {};
  } catch {
    return {};
  }
}

/** The model a request names, or an empty choice while the text is not a request. */
function modelOf(text: string) {
  const { provider } = parse(text);
  return provider?.kind === "fixture" ? "fixture" : (provider?.tier ?? "");
}

function Decision({ result, language }: { result: Result; language: Language }) {
  const t = (key: LocalText) => localText[language][key];
  const number = (value: number) => value.toLocaleString(language, { maximumFractionDigits: 6 });
  if (result.status === "error") {
    return (
      <p className="wrap-anywhere text-destructive">
        {result.error.code}: {result.error.message}
      </p>
    );
  }
  const { decision, judgment, belief, request } = result;
  return (
    <div className="grid min-w-0 gap-4">
      {decision.provider === "fixture" ? <p>{t("simulated")}</p> : null}
      <h3 className="font-medium">
        {t("judgment")}: {judgment.outcome}
      </h3>
      <p className="wrap-anywhere">
        {decision.model} @ {decision.modelRevision}
      </p>
      <Table
        ariaLabel={t("probability")}
        density="compact"
        columns={[
          { id: "option", header: t("option"), accessor: ([id]) => id },
          {
            id: "probability",
            header: t("probability"),
            accessor: ([, score]) => number(score),
            align: "end",
          },
        ]}
        rows={Object.entries(decision.scores)}
        rowKey={([id]: [string, number]) => id}
      />
      <h3 className="font-medium">
        {belief ? `${t("belief")}: ${number(belief.value)} ${belief.semantics}` : t("unknown")}
      </h3>
      <Table
        ariaLabel={t("source")}
        density="compact"
        columns={[
          {
            id: "source",
            header: t("source"),
            accessor: ({ source }) => `${source.repository}/${source.recordId}`,
            cellClassName: "wrap-anywhere",
          },
          {
            id: "revision",
            header: t("revision"),
            accessor: ({ source }) => source.revision,
            cellClassName: "wrap-anywhere",
          },
          {
            id: "producer",
            header: t("producer"),
            accessor: ({ producer }) => `${producer.name} @ ${producer.revision}`,
            cellClassName: "wrap-anywhere",
          },
        ]}
        rows={request.evidence.evidence}
        rowKey="id"
      />
    </div>
  );
}
