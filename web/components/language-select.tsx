"use client";

import { PageActions } from "@moritzbrantner/ui/shell";

import { type Language, languages, setLanguage } from "../lib/language";
import { SelectField } from "./fields";

export function LanguageSelect(props: { language: Language; label: string; disabled?: boolean }) {
  const { language, label } = props;
  return (
    <PageActions>
      <SelectField
        className="w-40"
        label={label}
        value={language}
        onValue={props.disabled ? undefined : setLanguage}
        options={languages}
      />
    </PageActions>
  );
}
