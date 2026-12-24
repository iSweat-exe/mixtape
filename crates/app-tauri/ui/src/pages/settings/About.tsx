import { Fragment, useState } from "react";

import { useAsync } from "../../hooks/useAsync";
import { useServices } from "../../state/services";
import { Button } from "../../ui/Button";
import { Card, Loaded, Section } from "../../ui/layout";

const FOLDERS = {
  settings: "folder_settings",
  data: "folder_data",
  cache: "folder_cache",
  logs: "folder_logs",
} as const;

export function About() {
  const { api, t, run } = useServices();
  const about = useAsync("about", () => api.app.about());
  const [copied, setCopied] = useState(false);
  return (
    <Section title={t("aboutTitle")} hint={t("aboutNote")}>
      <Loaded from={about}>
        {(info) => {
          const rows: [string, string][] = [
            [t("version"), info.version],
            [t("channel"), info.channel],
            [t("platform"), info.platform],
            ...info.folders.map(([kind, path]): [string, string] => [
              t(FOLDERS[kind as keyof typeof FOLDERS] ?? "folder_data"),
              path,
            ]),
            [t("license"), "GPL-3.0"],
          ];
          return (
            <Card title={t("application")}>
              <dl className="facts">
                {rows.map(([label, value]) => (
                  <div key={label}>
                    <dt>{label}</dt>
                    {/* A path breaks after its separators rather than inside a name. */}
                    <dd>
                      {value.split(/(?<=[/\\])/).map((part, i) => (
                        <Fragment key={i}>
                          {part}
                          <wbr />
                        </Fragment>
                      ))}
                    </dd>
                  </div>
                ))}
              </dl>
              <div className="actions">
                <Button
                  icon={copied ? "check" : undefined}
                  onClick={() =>
                    run(async () => {
                      const text = rows.map(([label, value]) => `${label}: ${value}`).join("\n");
                      await navigator.clipboard.writeText(text);
                      setCopied(true);
                    })
                  }
                >
                  {t(copied ? "copied" : "copyDetails")}
                </Button>
                <div className="desktop-only">
                  <Button onClick={() => run(() => api.profile.openSource())}>
                    {t("sourceCode")}
                  </Button>
                </div>
              </div>
            </Card>
          );
        }}
      </Loaded>
    </Section>
  );
}
