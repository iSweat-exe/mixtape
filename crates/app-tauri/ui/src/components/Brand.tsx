// The application's mark and name.
export function Mark({ width = 30 }: { width?: number }) {
  return (
    <svg
      className="mark"
      width={width}
      height={Math.round((width * 222) / 334)}
      viewBox="89 145 334 222"
      aria-hidden="true"
    >
      <path
        fill="currentColor"
        fillRule="evenodd"
        d="M145 145h222a56 56 0 0 1 56 56v110a56 56 0 0 1-56 56H145a56 56 0 0 1-56-56V201a56 56 0 0 1 56-56zM186 201h140a48.5 48.5 0 0 1 0 97H186a48.5 48.5 0 0 1 0-97zM228 249.5a28 28 0 1 1-56 0 28 28 0 0 1 56 0zM340 249.5a28 28 0 1 1-56 0 28 28 0 0 1 56 0z"
      />
    </svg>
  );
}

export function Brand() {
  return (
    <div className="logo">
      <Mark />
      mixtape
    </div>
  );
}
