"use client";

import { RadioGroup, RadioGroupItem } from "@moritzbrantner/ui/components/stable/radio-group";
import { Switch } from "@moritzbrantner/ui/components/stable/switch";
import { useId } from "react";

import { type EvidenceText, evidenceText } from "../lib/evidence-text";
import { pretty } from "../lib/files";
import type { Language } from "../lib/language";
import { words } from "../lib/words";

/** The settings that only the widest policy has. Each is a switch of its own. */
const gates = [
  ["BELIEF_BIOMETRIC_EVIDENCE", "reference_only", "gateBiometric"],
  ["BELIEF_ALLOW_CROSS_SOURCE_JOIN", "true", "gateJoin"],
  ["BELIEF_IDENTITY_RESOLUTION", "corpus_local", "gateLink"],
] as const;
const widest = "multimodal_research";

type Settings = Record<string, unknown>;

function parse(text: string): Settings {
  try {
    const settings = JSON.parse(text) as Settings | null;
    return settings && typeof settings === "object" && !Array.isArray(settings) ? settings : {};
  } catch {
    return {};
  }
}

export function PolicyChoice(props: {
  language: Language;
  profile: string;
  settings: string;
  disabled: boolean;
  onChange(change: { profile?: string; settings?: string }): void;
}) {
  const { language, profile, disabled, onChange } = props;
  const t = (key: EvidenceText) => evidenceText[language][key];
  const id = useId();
  const settings = parse(props.settings);

  const choose = (next: string) => {
    // What a visitor switched on for one policy does not follow them into another.
    const kept = Object.entries(settings).filter(([key]) => !gates.some(([gate]) => gate === key));
    onChange({ profile: next, settings: pretty(Object.fromEntries(kept)) });
  };
  const toggle = (key: string, value: string, on: boolean) => {
    const { [key]: _, ...rest } = settings;
    onChange({ settings: pretty(on ? { ...rest, [key]: value } : rest) });
  };

  return (
    <div className="grid gap-3">
      <div>
        <h2 id={id} className="font-medium">
          {t("policy")}
        </h2>
        <p className="text-sm text-muted-foreground">{t("policyHelp")}</p>
      </div>
      <RadioGroup
        aria-labelledby={id}
        value={profile}
        onValueChange={choose}
        disabled={disabled}
        className="grid gap-3 md:grid-cols-3"
      >
        {Object.entries(words[language].profiles).map(([value, { name, reads, concludes }]) => (
          <label
            key={value}
            className="flex cursor-pointer items-start gap-3 rounded-lg border p-3 has-data-[state=checked]:border-primary has-data-[state=checked]:bg-muted"
          >
            <RadioGroupItem
              value={value}
              aria-label={name}
              aria-describedby={`${id}-${value}`}
              className="mt-1 shrink-0"
            />
            <span className="grid min-w-0 gap-1">
              <span className="font-medium">{name}</span>
              <span id={`${id}-${value}`} className="text-sm">
                {reads} {concludes}
              </span>
              <code className="text-xs text-muted-foreground">{value}</code>
            </span>
          </label>
        ))}
      </RadioGroup>
      {profile === widest ? (
        <div className="flex flex-wrap gap-x-6">
          {gates.map(([key, value, label]) => (
            <label key={key} className="flex min-h-10 cursor-pointer items-center gap-2 text-sm">
              <Switch
                aria-label={t(label)}
                checked={settings[key] === value}
                disabled={disabled}
                onCheckedChange={(on) => toggle(key, value, on)}
              />
              {t(label)}
            </label>
          ))}
        </div>
      ) : null}
      <p className="max-w-prose text-sm">{t("never")}</p>
    </div>
  );
}
