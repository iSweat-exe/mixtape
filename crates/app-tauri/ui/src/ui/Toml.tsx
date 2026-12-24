/** `settings.toml` lines, coloured. Only the syntax the preview writes is known. */
export function Toml({ source }: { source: string }) {
  return (
    <pre className="toml">
      {source.split("\n").map((line) => (
        <Line key={line} line={line} />
      ))}
    </pre>
  );
}

function Line({ line }: { line: string }) {
  if (line.startsWith("[")) return <code className="toml-table">{`${line}\n`}</code>;
  const at = line.indexOf("=");
  if (at < 0) return <code>{`${line}\n`}</code>;
  const value = line.slice(at + 1).trim();
  return (
    <code>
      <span className="toml-key">{line.slice(0, at).trim()}</span>
      <span className="toml-equals"> = </span>
      <span className={kindOf(value)}>{value}</span>
      {"\n"}
    </code>
  );
}

function kindOf(value: string): string {
  if (value.startsWith('"')) return "toml-string";
  return value === "true" || value === "false" ? "toml-boolean" : "toml-number";
}
