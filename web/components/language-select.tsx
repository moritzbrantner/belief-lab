"use client";

import { PageActions } from "@moritzbrantner/ui/shell";

import { type Language, languages, setLanguage } from "../lib/language";
import { SelectField } from "./fields";

export function LanguageSelect({ language, label }: { language: Language; label: string }) {
  return (
    <PageActions>
      <SelectField
        className="w-40"
        label={label}
        value={language}
        onValue={setLanguage}
        options={languages}
      />
    </PageActions>
  );
}
