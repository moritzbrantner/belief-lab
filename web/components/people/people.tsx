"use client";

import { Button } from "@moritzbrantner/ui/components/stable/button";
import {
  PageContent,
  PageDescription,
  PageHeader,
  PageTitle,
  SectionGrid,
  Surface,
  SurfaceDescription,
  SurfaceHeader,
  SurfaceTitle,
} from "@moritzbrantner/ui/shell";
import { useState } from "react";

import { download, pretty } from "../../lib/files";
import { Details, FileField, Json, JsonField, SelectField, Status, TextField } from "../fields";
import { Changes, useChanges } from "./changes";
import { Comparison } from "./comparison";
import { type InvestigationLab, useInvestigation } from "./use-investigation";

export function People() {
  const lab = useInvestigation();
  const changes = useChanges(lab);
  const { view, proposition, message } = lab;
  return (
    <PageContent>
      <PageHeader>
        <div>
          <PageTitle>Who believes what?</PageTitle>
          <PageDescription>
            Compare source-backed positions that people express or are reported to hold. This does
            not decide whether the proposition is true.
          </PageDescription>
        </div>
      </PageHeader>
      <Investigations lab={lab} />
      {view && proposition ? (
        <Comparison
          view={view}
          proposition={proposition}
          correct={changes.correctObservation}
          withdraw={changes.withdraw}
          showContext={() => changes.show("context")}
        />
      ) : null}
      <Changes lab={lab} changes={changes} />
      <Files lab={lab} />
      <p className="text-sm text-muted-foreground">
        What a passage implies, what a person holds and how certain they are themselves are three
        different questions.
      </p>
      <div className="sticky bottom-0 z-10 border-t bg-background py-2">
        <Status failed={message.failed}>{message.text}</Status>
      </div>
    </PageContent>
  );
}

function Investigations({ lab }: { lab: InvestigationLab }) {
  const [name, setName] = useState("");
  const { shown, view, usable } = lab;
  const current = shown.investigation?.id ?? "";
  return (
    <Surface aria-label="Investigation" className="grid gap-4">
      <div className="grid gap-4 md:grid-cols-2">
        <SelectField
          label="Saved investigation"
          value={current}
          onValue={(id) => void lab.open(id)}
          options={[
            ...(lab.saved.some(({ id }) => id === current)
              ? []
              : [[current, shown.investigation?.name ?? ""] as const]),
            ...lab.saved.map((item) => [item.id, `${item.name} (${item.id})`] as const),
          ]}
        />
        <SelectField
          label="Active proposition"
          value={lab.proposition ?? ""}
          onValue={(id) => lab.setProposition(id)}
          options={(view?.propositions ?? []).map(({ proposition }) => [
            proposition.id,
            proposition.text,
          ])}
        />
      </div>
      <Details summary="Manage investigations">
        <div className="grid items-end gap-4 md:grid-cols-2">
          <TextField label="New investigation name" value={name} onValue={setName} />
          <div className="flex flex-wrap gap-2">
            <Button
              variant="outline"
              disabled={!usable}
              onClick={() => void lab.startNew(name).then((done) => done && setName(""))}
            >
              Start new investigation
            </Button>
            <Button variant="outline" disabled={!usable} onClick={() => void lab.startExample()}>
              Start two-person example
            </Button>
          </div>
          <FileField label="Import project" onFile={(file) => void lab.importProject(file)} />
          <div className="flex flex-wrap gap-2">
            <Button
              variant="outline"
              disabled={!usable}
              onClick={() =>
                void lab.guard(() => {
                  const project = lab.exportProject();
                  download(project.name, project.text);
                })
              }
            >
              Export project
            </Button>
            <Button variant="outline" disabled={!usable} onClick={() => void lab.remove()}>
              Delete investigation
            </Button>
          </div>
        </div>
        <p className="text-sm text-muted-foreground">
          {lab.storageLabel} A project file holds the evidence references and the full annotation
          history, not the original source files.
        </p>
      </Details>
    </Surface>
  );
}

function Files({ lab }: { lab: InvestigationLab }) {
  const { shown, usable } = lab;
  return (
    <Surface aria-label="Files" className="grid gap-4">
      <SurfaceHeader>
        <SurfaceTitle>Files</SurfaceTitle>
        <SurfaceDescription>
          The scores of the example are scripted, not model predictions. Source passages are
          supplied by the investigator and are not checked against the original source.
        </SurfaceDescription>
      </SurfaceHeader>
      <Details summary="Evidence and annotations as JSON">
        <SectionGrid columns="two">
          <div className="grid min-w-0 content-start gap-3">
            <JsonField
              label="Imported evidence batches"
              value={shown.evidence}
              onValue={(text) => lab.editText("evidence", text)}
            />
            <FileField
              label="Add a producer evidence batch"
              onFile={(file) => void lab.addEvidence(file)}
            />
          </div>
          <div className="grid min-w-0 content-start gap-3">
            <JsonField
              label="Person-attribution annotations"
              value={shown.annotations}
              onValue={(text) => lab.editText("annotations", text)}
            />
            <FileField
              label="Open an annotation file"
              onFile={(file) => void lab.importAnnotations(file)}
            />
          </div>
        </SectionGrid>
      </Details>
      <div className="flex flex-wrap gap-2">
        <Button disabled={!usable} onClick={lab.compare}>
          Compare positions
        </Button>
        <Button
          variant="outline"
          disabled={!usable}
          onClick={() =>
            void lab.guard(() => download("person-attributions.json", lab.exportAnnotations()))
          }
        >
          Download editable annotations
        </Button>
        <Button
          variant="outline"
          disabled={!shown.report}
          onClick={() =>
            shown.report && download("person-belief-comparison.json", pretty(shown.report))
          }
        >
          Download comparison
        </Button>
      </div>
      <Details summary="Full structured report">
        <Json id="comparison-json" value={shown.report ? pretty(shown.report) : ""} />
      </Details>
    </Surface>
  );
}
