"use client";

import { Badge } from "@moritzbrantner/ui/components/stable/badge";
import { Button } from "@moritzbrantner/ui/components/stable/button";
import { Switch } from "@moritzbrantner/ui/components/stable/switch";
import { SectionGrid } from "@moritzbrantner/ui/shell";
import { type ReactNode, useState } from "react";

import type { ExplainReport } from "../lib/belief";
import { type EvidenceText, evidenceText } from "../lib/evidence-text";
import { pretty } from "../lib/files";
import type { LeftOut } from "../lib/inputs";
import type { Language } from "../lib/language";
import { entityName, reasonText, statement, words } from "../lib/words";
import type { Fault } from "./evidence";
import { Details, Json } from "./fields";
import { Panel } from "./panel";

type EvidenceRecord = NonNullable<ExplainReport["batch"]>["evidence"][number];
type Inference = ExplainReport["inferences"][number];
type Judgment = Inference["judgments"][number];
type Names = Map<string, string>;

const place = (kind: "evidence" | "belief", id: string) => `${kind}-${id}`;
const card = "grid min-w-0 gap-2 rounded-lg border p-3 scroll-mt-24";
const marked = "border-primary ring-2 ring-primary";

/** "Transcript 2" is easier to follow through the page than an id of 40 digits. */
function nameAll(language: Language, records: { id: string; class: string }[]): Names {
  const total = new Map<string, number>();
  for (const { class: kind } of records) total.set(kind, (total.get(kind) ?? 0) + 1);
  const seen = new Map<string, number>();
  return new Map(
    records.map(({ id, class: kind }) => {
      const name = words[language].terms[kind] ?? kind;
      const index = (seen.get(kind) ?? 0) + 1;
      seen.set(kind, index);
      return [id, total.get(kind)! > 1 ? `${name} ${index}` : name];
    }),
  );
}

export function Results(props: {
  language: Language;
  report?: ExplainReport;
  left?: LeftOut;
  off: ReadonlySet<string>;
  fault?: Fault;
  waiting: string;
  onUse(ids: string[], used: boolean): void;
  onShowFault(fault: Fault): void;
}) {
  const { language, report, left, off, fault, waiting, onUse } = props;
  const t = (key: EvidenceText) => evidenceText[language][key];
  const [followed, setFollowed] = useState("");

  const follow = (target: string) => {
    setFollowed(target);
    const element = document.getElementById(target);
    element?.focus({ preventScroll: true });
    element?.scrollIntoView({ block: "nearest" });
  };

  const evidence = report?.batch?.evidence ?? [];
  const inferences = report?.inferences ?? [];
  const missing = left?.records ?? [];
  const questions = left?.questions ?? [];
  // One order for both, so a piece keeps its name and nearly its place when it is switched off.
  const everything = [...evidence, ...missing].toSorted((a, b) => a.id.localeCompare(b.id));
  const names = nameAll(language, everything);
  const rejected = evidence.filter(({ admission }) => !admission.admitted).map(({ id }) => id);
  const refusal = report?.batch?.import.reason;

  const chip = (target: string, label: string) => (
    <Button
      key={target}
      size="sm"
      variant="outline"
      className="h-auto min-h-8 max-w-full text-left whitespace-normal pointer-coarse:min-h-10"
      onClick={() => follow(target)}
    >
      {label}
    </Button>
  );
  const mark = (target: string) => ({
    id: target,
    tabIndex: -1,
    className: `${card} ${followed === target ? marked : ""}`,
  });

  if (fault) {
    return (
      <SectionGrid columns="two">
        <Panel name={t("evidenceTitle")} title={t("rejectedTitle")}>
          <p>{t("rejectedInfo")}</p>
          <Reason language={language} reason={fault.reason} />
          <Button
            variant="outline"
            className="min-h-10 justify-self-start"
            onClick={() => props.onShowFault(fault)}
          >
            {fault.line ? t("showLine").replace("{line}", String(fault.line)) : t("showInput")}
          </Button>
        </Panel>
        <Panel name={t("results")} title={t("results")}>
          <p>{words[language].reasons.notImported}</p>
        </Panel>
      </SectionGrid>
    );
  }

  return (
    <SectionGrid columns="two">
      <Panel name={t("evidenceTitle")} title={t("evidenceTitle")} description={t("evidenceInfo")}>
        {report ? null : <p>{waiting}</p>}
        {refusal ? (
          <div className="grid gap-3 rounded-lg border border-destructive p-3">
            <Reason language={language} reason={refusal} />
            <Button
              variant="outline"
              className="h-auto min-h-10 justify-self-start whitespace-normal"
              onClick={() => onUse(rejected, false)}
            >
              {t("switchOffRejected")}
            </Button>
          </div>
        ) : null}
        {report && !everything.length ? <p>{t("noEvidence")}</p> : null}
        {everything.map((record) => (
          <article key={record.id} {...mark(place("evidence", record.id))}>
            <Piece
              language={language}
              name={names.get(record.id)!}
              record={record}
              chosenOff={off.has(record.id)}
              onUse={(used) => onUse([record.id], used)}
            />
            <Uses t={t} id={record.id} inferences={inferences}>
              {({ id, proposition }) => chip(place("belief", id), statement(language, proposition))}
            </Uses>
          </article>
        ))}
      </Panel>
      <Panel name={t("results")} title={t("results")} description={t("scripted")}>
        {report ? null : <p>{waiting}</p>}
        {report && !inferences.length && !questions.length ? <p>{t("noInferences")}</p> : null}
        {inferences.map((inference) => (
          <article key={inference.id} {...mark(place("belief", inference.id))}>
            <Conclusion language={language} inference={inference}>
              {(id) => chip(place("evidence", id), names.get(id) ?? id)}
            </Conclusion>
          </article>
        ))}
        {questions.map((question) => (
          <article key={question.id} className={card}>
            <Title badge={t("not_asked")}>
              {t("proposed").replace("{claim}", () => statement(language, question))}
            </Title>
            <p className="text-sm">{t("notAsked")}</p>
          </article>
        ))}
      </Panel>
    </SectionGrid>
  );
}

/** What was refused in plain words, with Rust's own sentence for whoever looks it up. */
function Reason({ language, reason }: { language: Language; reason: string }) {
  const text = reasonText(language, reason);
  return (
    <div className="grid gap-1 wrap-anywhere">
      <p>{text ?? reason}</p>
      {text ? (
        <p className="text-xs text-muted-foreground">
          {evidenceText[language].message}: {reason}
        </p>
      ) : null}
    </div>
  );
}

function Title(props: { badge: string; tone?: "good" | "bad"; children: ReactNode }) {
  const variant = props.tone === "good" ? "default" : props.tone ? "destructive" : "secondary";
  return (
    <div className="flex flex-wrap items-start justify-between gap-2">
      <h3 className="min-w-0 font-medium wrap-anywhere">{props.children}</h3>
      <Badge variant={variant}>{props.badge}</Badge>
    </div>
  );
}

function Piece(props: {
  language: Language;
  name: string;
  record: EvidenceRecord | LeftOut["records"][number];
  chosenOff: boolean;
  onUse(used: boolean): void;
}) {
  const { language, name, record, chosenOff, onUse } = props;
  const t = (key: EvidenceText) => evidenceText[language][key];
  const decision = "admission" in record ? record.admission : undefined;
  const label = t("use").replace("{name}", name);
  return (
    <>
      <div className="flex items-start justify-between gap-3">
        <div className="min-w-0">
          <h3 className="font-medium">{name}</h3>
          {record.subject ? (
            <p className="text-sm">
              {t("about").replace("{person}", entityName(language, record.subject))}
            </p>
          ) : null}
        </div>
        <label className="-my-2 flex min-h-10 shrink-0 cursor-pointer items-center gap-2">
          <Badge variant={!decision ? "secondary" : decision.admitted ? "default" : "destructive"}>
            {t(!decision ? "off" : decision.admitted ? "admitted" : "refusedEvidence")}
          </Badge>
          <Switch
            aria-label={label}
            checked={!!decision}
            disabled={!decision && !chosenOff}
            onCheckedChange={onUse}
          />
        </label>
      </div>
      {decision?.rejection_reasons.map((reason) => (
        <Reason key={reason} language={language} reason={reason} />
      ))}
      {!decision && !chosenOff ? <p className="text-sm">{t("offParent")}</p> : null}
      <code className="text-xs wrap-anywhere text-muted-foreground">{record.id}</code>
    </>
  );
}

function Uses(props: {
  t(key: EvidenceText): string;
  id: string;
  inferences: Inference[];
  children(inference: Inference): ReactNode;
}) {
  const { t, id, inferences, children } = props;
  const uses = ({ evidence }: Judgment) => evidence.some((use) => use.evidence === id);
  const counted = (judgment: Judgment) => judgment.selection === "selected" && uses(judgment);
  const led = inferences.filter(({ belief, judgments }) => belief && judgments.some(counted));
  const named = inferences.filter((item) => !led.includes(item) && item.judgments.some(uses));
  if (!inferences.length) return null;
  if (!led.length && !named.length) return <p className="text-sm">{t("nothing")}</p>;
  const list = (title: string, found: Inference[]) =>
    found.length ? (
      <div className="flex flex-wrap items-center gap-2 text-sm">
        {title}: {found.map(children)}
      </div>
    ) : null;
  return (
    <>
      {list(t("ledTo"), led)}
      {list(t("usedIn"), named)}
    </>
  );
}

function Conclusion(props: {
  language: Language;
  inference: Inference;
  children(evidence: string): ReactNode;
}) {
  const { language, inference, children } = props;
  const t = (key: EvidenceText) => evidenceText[language][key];
  const { proposition, belief, status, reason, judgments, provenance } = inference;
  const claim = statement(language, proposition);
  const tone = status === "derived" ? "good" : status === "refused" ? "bad" : undefined;
  return (
    <>
      <Title badge={t(status)} tone={tone}>
        {belief ? claim : t("proposed").replace("{claim}", () => claim)}
      </Title>
      {belief ? <Value language={language} value={belief.value} /> : null}
      {reason ? <Reason language={language} reason={reason} /> : null}
      <h4 className="text-sm font-medium">{t(belief ? "why" : "whyNot")}</h4>
      <ul className="grid gap-3">
        {judgments.map((judgment) => (
          <li key={judgment.id} className="grid gap-1 border-l-2 pl-3 text-sm">
            <p>
              {t(judgment.outcome)},{" "}
              {t("confidence").replace(
                "{value}",
                judgment.confidence.value.toLocaleString(language),
              )}
              . {judgment.selection ? t(judgment.selection) : null}
            </p>
            <div className="flex flex-wrap items-center gap-2">
              {t("from")}: {judgment.evidence.map(({ evidence }) => children(evidence))}
            </div>
          </li>
        ))}
      </ul>
      <code className="text-xs wrap-anywhere text-muted-foreground">
        {proposition.subject} {proposition.predicate} {proposition.object} · {inference.class} ·{" "}
        {status}
        {belief ? ` · ${belief.semantics}` : ""}
      </code>
      {provenance ? (
        <Details summary={t("provenance")}>
          <Json value={pretty(provenance)} />
        </Details>
      ) : null}
    </>
  );
}

function Value({ language, value }: { language: Language; value: number }) {
  const t = (key: EvidenceText) => evidenceText[language][key];
  const from = Math.min(value, 0.5) * 100;
  return (
    <div className="grid gap-1">
      <p>
        <strong className="text-2xl tabular-nums">
          {value.toLocaleString(language, { maximumFractionDigits: 4 })}
        </strong>{" "}
        {t(value > 0.5 ? "for" : value < 0.5 ? "against" : "even")}
      </p>
      <div aria-hidden className="relative h-2 rounded-full bg-muted">
        <div
          className="absolute inset-y-0 rounded-full bg-primary"
          style={{ left: `${from}%`, width: `${Math.abs(value - 0.5) * 100}%` }}
        />
        <div className="absolute -inset-y-1 left-1/2 w-px bg-foreground" />
      </div>
      <p className="text-xs text-muted-foreground">{t("scale")}</p>
    </div>
  );
}
