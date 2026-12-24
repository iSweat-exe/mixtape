import { Component, type ReactNode } from "react";

/** A bug in a screen shows its message instead of a blank window. */
export class ErrorBoundary extends Component<{ children: ReactNode }, { error: string | null }> {
  override state: { error: string | null } = { error: null };

  static getDerivedStateFromError(error: unknown) {
    return { error: String(error) };
  }

  override render() {
    if (!this.state.error) return this.props.children;
    return (
      <div className="empty-state" role="alert">
        <p className="error">{this.state.error}</p>
        <button type="button" className="button" onClick={() => location.reload()}>
          ↻
        </button>
      </div>
    );
  }
}
