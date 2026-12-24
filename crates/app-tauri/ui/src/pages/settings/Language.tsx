import flagFr from "../../../../../../assets/flags/fr.svg";
import flagGb from "../../../../../../assets/flags/gb.svg";
import type { Language as Choice } from "../../i18n";
import { useServices } from "../../state/services";
import { type Choice as Option, Dropdown } from "../../ui/Dropdown";
import { Section } from "../../ui/layout";

export function Language() {
  const { t, language, setLanguage } = useServices();
  // Each language is named in itself, with its name in the interface's language beside it.
  const detected = navigator.language.startsWith("fr") ? t("french") : "English";
  const choices: (Option & { value: Choice })[] = [
    { value: "system", label: t("systemLanguage"), icon: "globe", note: detected },
    { value: "en", label: "English", picture: flagGb, note: t("english") },
    { value: "fr", label: "Fran\u00e7ais", picture: flagFr, note: t("french") },
  ];
  return (
    <Section title={t("tab_language")} hint={t("interfaceLanguage")}>
      <Dropdown
        label={t("tab_language")}
        value={language}
        options={choices}
        onChange={(value) => setLanguage(value as Choice)}
      />
    </Section>
  );
}
