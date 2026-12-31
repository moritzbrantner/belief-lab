"use client";

import { ChartLines } from "@moritzbrantner/charts/plain";
import { Table, type TableColumnDef } from "@moritzbrantner/tables/table";
import { Button } from "@moritzbrantner/ui/components/stable/button";
import { PageContent, SectionGrid } from "@moritzbrantner/ui/shell";
import { Suspense } from "react";

import {
  type HistoryRow,
  type Measure,
  type StanceModel,
  type StanceRow,
  histories,
  historyLabels,
  stanceRun,
} from "../lib/benchmarks";
import { useQuery } from "../lib/query";
import { Heading, Panel } from "./panel";

const number = new Intl.NumberFormat("en");
const repository = "https://github.com/moritzbrantner/belief-lab/blob/main";

export function Benchmarks() {
  // The exported page is the fallback. Nothing keeps a choice there, so it gets no way to take one.
  return (
    <Suspense fallback={<BenchmarksView show={undefined} />}>
      <LinkedBenchmarks />
    </Suspense>
  );
}

function LinkedBenchmarks() {
  const [query, setQuery] = useQuery();
  return <BenchmarksView id={query.get("model")} show={(model) => setQuery({ model }, "push")} />;
}

function BenchmarksView(props: {
  id?: string | null;
  /** Undefined while nothing could keep a choice: the buttons are then disabled. */
  show: ((id: string | undefined) => void) | undefined;
}) {
  const { id, show } = props;
  const { models } = stanceRun;
  const model = models.find((entry) => entry.id === id) ?? models[0]!;
  return (
    <PageContent>
      <Heading title="Finding who holds what" description={conclusion()} />
      <Panel
        name="Attribution"
        title="A stricter threshold drops true and false attributions"
        description={`A local model read the 1948 debate between Russell and Copleston and said who holds which position. ${stanceRun.expected_attributions} attributions were expected and approved before the run. The threshold is how sure the model must be before an attribution counts.`}
      >
        <div role="group" aria-label="Model" className="flex flex-wrap gap-2">
          {models.map((entry) => (
            <Button
              key={entry.id}
              variant={entry === model ? "default" : "outline"}
              className="min-h-10"
              aria-pressed={entry === model}
              disabled={!show}
              onClick={show && (() => show(entry === models[0] ? undefined : entry.id))}
            >
              {entry.name}
            </Button>
          ))}
        </div>
        <Summary model={model} />
        <SectionGrid columns="two">
          <ThresholdChart model={model} />
          <ThresholdTable model={model} />
        </SectionGrid>
        <Conditions model={model} />
      </Panel>
      <Panel
        name="History"
        title="Adding statements one by one makes the history grow fastest"
        description="Every revision keeps the whole state, and Rust checks all of it again whenever the investigation opens."
      >
        <SectionGrid columns="two">
          <HistoryChart measure="project_bytes" label="Bytes in the project file" />
          <HistoryChart measure="checked_observations" label="Observations checked on opening" />
        </SectionGrid>
        <SectionGrid columns="two">
          {histories.map(({ id, results }) => (
            <div
              key={id}
              className="grid min-w-0 content-start gap-2 max-sm:[&_td]:px-1.5 max-sm:[&_th]:px-1.5"
            >
              <h3 className="font-medium">{historyLabels[id] ?? id}</h3>
              <Table
                ariaLabel={`All counts: ${historyLabels[id] ?? id}`}
                density="compact"
                columns={historyColumns}
                rows={results}
                rowKey="revisions"
              />
            </div>
          ))}
        </SectionGrid>
        <p className="text-sm text-muted-foreground">
          Current: observations in the latest revision. Checked: observations Rust checks on
          opening. File and report: size in bytes. These are exact counts, not timings, and every
          change to the code must reproduce them. A project file may have at most 4 MiB.{" "}
          <a className="underline" href={`${repository}/apps/belief-cli/examples/performance.rs`}>
            Read the workload
          </a>
        </p>
      </Panel>
    </PageContent>
  );
}

const atDefault = (model: StanceModel) =>
  model.floors.find((row) => row.floor === stanceRun.default_floor)!;

function conclusion() {
  const [model] = stanceRun.models;
  const { hit, false_attributions: wrong } = atDefault(model!);
  const verdict = wrong ? "is not reliable enough yet" : "made no false attribution";
  return `Finding out from a recording who holds which position ${verdict}: ${model!.name} found ${hit} of ${stanceRun.expected_attributions} positions and ascribed ${wrong} wrongly. This page also shows what it costs to keep every earlier version of an investigation.`;
}

function Summary({ model }: { model: StanceModel }) {
  const { baseline, default_floor: floor } = stanceRun;
  const chosen = atDefault(model);
  return (
    <p className="max-w-prose">
      At the default threshold of {floor}, {model.name} found {chosen.hit} of{" "}
      {stanceRun.expected_attributions} attributions, {chosen.partial} more in part, and made{" "}
      {chosen.false_attributions} false. The run only passes without any false attribution, so it
      does not pass. The older method, which compares claims by similarity, found {baseline.hit} and
      made {baseline.false_attributions} false.
    </p>
  );
}

function Conditions({ model }: { model: StanceModel }) {
  const { hardware, recording_minutes: minutes } = stanceRun;
  return (
    <p className="max-w-prose text-sm text-muted-foreground">
      One recording of {minutes} minutes, {number.format(stanceRun.decisions_per_model)} decisions
      in {model.decision_minutes} minutes on an {hardware}, run on {stanceRun.run}. The rules were
      developed on the same recording, so other sources may do worse.{" "}
      <a className="underline" href={`${repository}/README.md#stage-4-results`}>
        Read what went wrong
      </a>
    </p>
  );
}

function ThresholdChart({ model }: { model: StanceModel }) {
  const line = (id: "hit" | "partial" | "false_attributions", label: string) => ({
    id,
    label,
    points: model.floors.map((row) => ({ x: row.floor, y: row[id] })),
  });
  return (
    <ChartLines
      ariaLabel="Attributions by threshold. The table has every value."
      series={[
        line("hit", "Found"),
        line("partial", "Found in part"),
        line("false_attributions", "False"),
      ]}
      xLabel="Threshold"
      xScale="even"
    />
  );
}

const count = <Row,>(header: string, accessor: keyof Row & string): TableColumnDef<Row> => ({
  id: accessor,
  header,
  accessor,
  align: "end",
  cell: ({ value }) => (value === undefined ? "" : number.format(Number(value))),
});

function ThresholdTable({ model }: { model: StanceModel }) {
  return (
    <Table
      ariaLabel="All thresholds"
      density="compact"
      columns={[
        count<StanceRow>("Threshold", "floor"),
        count<StanceRow>("Found", "hit"),
        count<StanceRow>("In part", "partial"),
        count<StanceRow>("Missed", "miss"),
        count<StanceRow>("False", "false_attributions"),
      ]}
      rows={model.floors}
      rowKey="floor"
    />
  );
}

function HistoryChart({ measure, label }: { measure: Measure; label: string }) {
  return (
    <figure aria-label={label} className="grid min-w-0 content-start gap-2">
      <h3 className="font-medium">{label}</h3>
      <ChartLines
        ariaLabel={`${label} by number of revisions. The table below has every value.`}
        series={histories.map(({ id, results }) => ({
          id,
          label: historyLabels[id] ?? id,
          points: results.map((row) => ({ x: row.revisions, y: row[measure] })),
        }))}
        xLabel="Revisions"
        xScale="even"
        yScale="log"
      />
    </figure>
  );
}

const historyColumns: TableColumnDef<HistoryRow>[] = [
  count("Revisions", "revisions"),
  count("Current", "current_observations"),
  count("Checked", "checked_observations"),
  count("File", "project_bytes"),
  count("Report", "report_bytes"),
];
