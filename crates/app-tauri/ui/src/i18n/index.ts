import en from "../../../../../locales/web/en.json";
import fr from "../../../../../locales/web/fr-FR.json";

export type Key = keyof typeof en;
export type Translate = (key: Key, values?: Record<string, string | number>) => string;
export type Language = "system" | "en" | "fr";

export function translator(language: string): Translate {
  const texts: Record<Key, string> = language.toLowerCase().startsWith("fr") ? fr : en;
  return (key, values = {}) =>
    texts[key].replace(/\{(\w+)\}/g, (whole, name: string) => String(values[name] ?? whole));
}
