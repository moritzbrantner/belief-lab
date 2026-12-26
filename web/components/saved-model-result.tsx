"use client";

import Link from "next/link";
import { useState } from "react";

import { messageOf } from "../lib/belief";
import type { EvidenceText } from "../lib/evidence-text";
import { mebibyte, pretty, siteUrl } from "../lib/files";
import { Details, FileField, Json } from "./fields";
import { Panel } from "./panel";

const link = "inline-flex min-h-10 items-center justify-self-start underline";

export function SavedModelResult({ t }: { t(key: EvidenceText): string }) {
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
    <Panel name={t("modelTitle")} title={t("modelTitle")} description={t("modelInfo")}>
      <Link className={link} href="/local/">
        {t("openLocal")}
      </Link>
      <Details summary={t("commandLine")}>
        <Json value="cargo run -- decide examples/decisions/preference.json > result.json" />
        <a className={link} download href={siteUrl("examples/decisions/preference.json")}>
          {t("downloadRequest")}
        </a>
        <p>{t("viewResult")}</p>
        <FileField
          label={t("modelResult")}
          className="max-w-md"
          onFile={(file) => void read(file)}
        />
        {shown ? <Json id="model-result" value={shown} /> : null}
      </Details>
    </Panel>
  );
}
