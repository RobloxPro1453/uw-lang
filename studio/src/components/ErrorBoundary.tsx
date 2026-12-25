// Per-panel React error boundary: calm minimalist diagnostic fallback.

import React from "react";

interface Props {
  panelLabel: string;
  resetKey?: unknown;
  children: React.ReactNode;
}

interface State {
  error: Error | null;
}

export default class PanelErrorBoundary extends React.Component<Props, State> {
  state: State = { error: null };

  static getDerivedStateFromError(error: Error): State {
    return { error };
  }

  componentDidCatch(error: Error, info: React.ErrorInfo): void {
    console.error(`Panel çöktü (${this.props.panelLabel}):`, error, info.componentStack);
  }

  componentDidUpdate(prevProps: Props): void {
    if (this.state.error && prevProps.resetKey !== this.props.resetKey) {
      this.setState({ error: null });
    }
  }

  private reset = () => this.setState({ error: null });

  render(): React.ReactNode {
    if (!this.state.error) return this.props.children;
    return (
      <div
        style={{
          height: "100%",
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
          padding: 32,
          background: "var(--bg)",
        }}
      >
        <div
          style={{
            maxWidth: 480,
            width: "100%",
            display: "flex",
            flexDirection: "column",
            gap: 10,
          }}
        >
          <div style={{ fontSize: "var(--fs-md)", fontWeight: 600, color: "var(--text-strong)" }}>
            {this.props.panelLabel} paneli durduruldu
          </div>
          <div className="uw-code-block" style={{ fontSize: "var(--fs-sm)", wordBreak: "break-word" }}>
            {this.state.error?.message ?? String(this.state.error)}
          </div>
          <div style={{ display: "flex", alignItems: "center", gap: 12 }}>
            <button type="button" className="uw-btn" onClick={this.reset}>
              Tekrar Dene
            </button>
            <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
              Diğer açık paneller etkilenmedi.
            </span>
          </div>
        </div>
      </div>
    );
  }
}
