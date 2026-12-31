"use client";

import { Button } from "@moritzbrantner/ui/components/stable/button";
import { PageContent } from "@moritzbrantner/ui/shell";
import { Suspense, useEffect, useRef, useState } from "react";

import { type ExplainReport, explain, loadBelief, messageOf } from "../lib/belief";
import { type EvidenceText, evidenceText, exampleGroups, exampleText } from "../lib/evidence-text";
import type { Example, Preset } from "../lib/examples";
import { fetchExample, mebibyte, pretty } from "../lib/files";
import { type LeftOut, lineOf, showLine, withoutEvidence } from "../lib/inputs";
import { type Language, useLanguage } from "../lib/language";
import { useQuery } from "../lib/query";
import { words } from "../lib/words";
import { type InputField, InputFiles } from "./evidence-inputs";
import { type Option, SelectField, Status } from "./fields";
import { LanguageSelect } from "./language-select";
import { Heading, Panel } from "./panel";
import { PolicyChoice } from "./policy-choice";
import { Results } from "./results";
import { SavedModelResult } from "./saved-model-result";

type Choice = { example?: string; run?: string };
export type Inputs = { evidence: string; judgments: string; profile: string; settings: string };
type Message = { key?: EvidenceText; text?: string; failed?: boolean };
/** A reason to look at one of the inputs again. */
export type Fault = { field: InputField; reason: string; line?: number };
type Analysis = { report: ExplainReport; left: LeftOut };

const nothingOff: ReadonlySet<string> = new Set();
const faultyInput: Record<string, InputField> = {
  policy_config: "settings",
  interchange: "evidence",
  judgment_script: "judgments",
};

export function Evidence({ examples }: { examples: Example[] }) {
  // The exported page is the fallback. Nothing keeps input there, so it gets no way to take any.
  return (
    <Suspense fallback={<EvidenceView examples={examples} choice={{}} choose={undefined} />}>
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

function analysis(inputs: Inputs, off: ReadonlySet<string>, t: (key: EvidenceText) => string) {
  const settings = JSON.parse(inputs.settings) as unknown;
  if (!settings || Array.isArray(settings) || typeof settings !== "object") {
    throw new Error(t("invalidSettings"));
  }
  if ("BELIEF_POLICY_PROFILE" in settings) throw new Error(t("profileSetting"));
  const policy = { ...settings, BELIEF_POLICY_PROFILE: inputs.profile };
  const { evidence, judgments, left } = withoutEvidence(inputs.evidence, inputs.judgments, off);
  return { report: explain(evidence, judgments, policy), left };
}

/** Every committed example is offered, also one that no group names yet. */
function exampleOptions(examples: Example[], language: Language) {
  const option = (id: string): Option => [id, exampleText[language][id]?.[0] ?? id];
  const ids = examples.map(({ id }) => id);
  const grouped: string[] = Object.values(exampleGroups).flat();
  return {
    options: ids.filter((id) => !grouped.includes(id)).map(option),
    groups: Object.entries(exampleGroups).map(
      ([group, members]) =>
        [
          words[language].groups[group]!,
          members.filter((id) => ids.includes(id)).map(option),
        ] as const,
    ),
  };
}

function EvidenceView(props: {
  examples: Example[];
  choice: Choice;
  /** Undefined in the exported page, which React replaces: every control there is disabled. */
  choose: ((choice: Choice) => void) | undefined;
}) {
  const { examples, choice, choose } = props;
  const language = useLanguage();
  const t = (key: EvidenceText) => evidenceText[language][key];

  const example = examples.find(({ id }) => id === choice.example) ?? examples[0]!;
  const preset = example.presets.find(({ id }) => id === choice.run) ?? example.presets[0]!;

  const [inputs, setInputs] = useState<Inputs>();
  const [off, setOff] = useState(nothingOff);
  const [shown, setShown] = useState<Analysis>();
  const [fault, setFault] = useState<Fault>();
  const [message, setMessage] = useState<Message>({ key: "loading" });
  const [unloaded, setUnloaded] = useState(false);
  const files = useRef<HTMLDetailsElement>(null);

  const analyze = (next: Inputs, without = off) => {
    setInputs(next);
    setOff(without);
    setShown(undefined);
    setFault(undefined);
    try {
      const result = analysis(next, without, t);
      const { rejection } = result.report;
      setShown(result);
      setMessage({ key: rejection ? "rejected" : "complete", failed: !!rejection });
      if (rejection) {
        const field = faultyInput[rejection.stage] ?? "evidence";
        const { reason } = rejection;
        setFault({ field, reason, line: lineOf(next[field], reason) || undefined });
      }
    } catch (error) {
      const reason = messageOf(error);
      setFault({ field: "settings", reason, line: lineOf(next.settings, reason) || undefined });
      setMessage({ text: reason, failed: true });
    }
  };
  const edit = (change: Partial<Inputs>) => {
    // Built from the latest value: another file or edit may have arrived while a file was read.
    setInputs((latest) => latest && { ...latest, ...change });
    setOff(nothingOff);
    setShown(undefined);
    setFault(undefined);
    setMessage({ key: "ready" });
  };
  const open = async (chosen: Preset, live = () => true) => {
    setShown(undefined);
    setFault(undefined);
    setUnloaded(false);
    setMessage({ key: "loading" });
    try {
      await loadBelief();
      const next = await readPreset(chosen);
      if (live()) analyze(next, nothingOff);
    } catch (error) {
      if (!live()) return;
      setUnloaded(true);
      setMessage({ text: `${t("loadFailed")}: ${messageOf(error)}`, failed: true });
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

  const switchOff = (ids: string[], used: boolean) => {
    const next = new Set(off);
    for (const id of ids) {
      if (used) next.delete(id);
      else next.add(id);
    }
    if (inputs) analyze(inputs, next);
  };

  /** Opens the input files at the place a message is about. */
  const showFault = ({ field, line }: Fault) => {
    if (!files.current) return;
    files.current.open = true;
    const text = files.current.querySelector<HTMLTextAreaElement>(`[data-input=${field}] textarea`);
    if (text) showLine(text, line ?? 1);
  };

  return (
    <PageContent>
      <Heading title={t("title")} description={t("intro")}>
        <LanguageSelect language={language} label={t("language")} disabled={!choose} />
      </Heading>

      <Panel name={t("example")}>
        <div className="grid gap-4 md:grid-cols-2">
          <SelectField
            label={t("example")}
            value={example.id}
            onValue={choose && ((id) => choose({ example: id }))}
            {...exampleOptions(examples, language)}
          />
          {example.presets.length > 1 ? (
            <SelectField
              label={t("preset")}
              value={preset.id}
              onValue={choose && ((run) => choose({ example: example.id, run }))}
              options={example.presets.map(({ id }) => [id, words[language].runs[id] ?? id])}
            />
          ) : null}
        </div>
        <p className="max-w-prose">{exampleText[language][example.id]?.[1]}</p>
        <PolicyChoice
          language={language}
          profile={inputs?.profile ?? preset.profile}
          settings={inputs?.settings ?? "{}"}
          disabled={!inputs}
          onChange={(change) => inputs && analyze({ ...inputs, ...change })}
        />
        <div className="flex flex-wrap items-center gap-3">
          <Button
            variant={unloaded ? "default" : "outline"}
            className="min-h-10"
            disabled={!choose}
            onClick={() => void open(preset)}
          >
            {t(unloaded ? "retry" : "load")}
          </Button>
          <Status failed={message.failed}>{message.key ? t(message.key) : message.text}</Status>
          {shown?.report.batch ? <p>{summary(shown.report, t("summary"))}</p> : null}
        </div>
      </Panel>

      <Results
        language={language}
        report={shown?.report}
        left={shown?.left}
        off={off}
        fault={fault}
        waiting={message.failed ? "" : message.key ? t(message.key) : ""}
        onUse={switchOff}
        onShowFault={showFault}
      />

      <InputFiles
        ref={files}
        t={t}
        inputs={inputs}
        preset={preset}
        report={shown?.report}
        fault={fault}
        someOff={off.size > 0}
        onEdit={choose && edit}
        onFile={choose && ((file, field) => void readFile(file, field))}
        onAnalyze={() => inputs && analyze(inputs)}
        onShowFault={showFault}
      />

      <SavedModelResult t={t} ready={!!choose} />
      <p className="max-w-prose text-sm text-muted-foreground">{t("footer")}</p>
    </PageContent>
  );
}

function summary({ batch, inferences }: ExplainReport, text: string) {
  const evidence = batch?.evidence ?? [];
  const counts: Record<string, number> = {
    records: evidence.length,
    admitted: evidence.filter(({ admission }) => admission.admitted).length,
    beliefs: inferences.filter(({ belief }) => belief).length,
    asked: inferences.length,
  };
  return text.replaceAll(/\{(\w+)\}/g, (_, name: string) => String(counts[name]));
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
