"use client";

import { useEffect, useSyncExternalStore } from "react";

export const languages = [
  ["en", "English"],
  ["de", "Deutsch"],
  ["es", "Español"],
] as const;
export type Language = (typeof languages)[number][0];
export type Translated<Key extends string> = Record<Language, Record<Key, string>>;

const storageKey = "belief-language";
const listeners = new Set<() => void>();

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

function stored(): Language {
  const value = localStorage.getItem(storageKey);
  return languages.find(([id]) => id === value)?.[0] ?? "en";
}

export function setLanguage(language: string) {
  localStorage.setItem(storageKey, language);
  for (const listener of listeners) listener();
}

/** The chosen language of the translated pages. The other pages stay English. */
export function useLanguage() {
  const language = useSyncExternalStore(subscribe, stored, () => "en" as const);
  useEffect(() => {
    document.documentElement.lang = language;
    return () => {
      document.documentElement.lang = "en";
    };
  }, [language]);
  return language;
}
