import { PHONE, useMediaQuery } from "../../hooks/useMediaQuery";
import { SETTINGS_TABS, type SettingsTab, useNavigation } from "../../state/navigation";
import { useServices } from "../../state/services";
import { Tabs } from "../../ui/choices";
import { PageHeader } from "../../ui/layout";
import { About } from "./About";
import { Accounts } from "./Accounts";
import { Appearance } from "./Appearance";
import { Discord } from "./Discord";
import { Language } from "./Language";
import { Network } from "./Network";
import { Notifications } from "./Notifications";
import { Playback } from "./Playback";
import { Profile } from "./Profile";
import { System } from "./System";

export function SettingsPage({ tab, name }: { tab: SettingsTab; name: string }) {
  const { t } = useServices();
  const { go } = useNavigation();
  // Discord only listens to its application on the same computer.
  const phone = useMediaQuery(PHONE);
  const tabs = SETTINGS_TABS.filter((value) => !phone || value !== "discord");
  return (
    <>
      <PageHeader title={t("settings")} />
      <Tabs
        label={t("settings")}
        value={tab}
        options={tabs.map((value) => ({ value, label: t(`tab_${value}`) }))}
        onChange={(next) => go({ page: "settings", tab: next })}
      />
      <div className="settings">
        <Content tab={tab} name={name} />
      </div>
    </>
  );
}

function Content({ tab, name }: { tab: SettingsTab; name: string }) {
  switch (tab) {
    case "appearance":
      return <Appearance />;
    case "language":
      return <Language />;
    case "playback":
      return <Playback />;
    case "system":
      return <System />;
    case "accounts":
      return <Accounts />;
    case "profile":
      return <Profile name={name} />;
    case "network":
      return <Network profile={name} />;
    case "notifications":
      return <Notifications />;
    case "discord":
      return <Discord />;
    case "about":
      return <About />;
  }
}
