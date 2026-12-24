import en from "./en.json";
import fr from "./fr-FR.json";

export type Key = keyof typeof en;
export type Translate = (key: Key, values?: Record<string, string | number>) => string;
export type Language = "system" | "en" | "fr";

export function translator(language: string): Translate {
  const texts: Record<Key, string> = language.toLowerCase().startsWith("fr") ? fr : en;
  // A missing text shows its name, rather than taking the whole page down.
  return (key, values = {}) =>
    (texts[key] ?? key).replace(/\{(\w+)\}/g, (whole, name: string) =>
      String(values[name] ?? whole),
    );
}
