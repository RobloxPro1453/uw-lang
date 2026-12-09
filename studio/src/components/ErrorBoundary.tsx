// Per-panel React error boundary: one crashing panel shows an error card
// instead of taking the whole studio window down with it (gray screen).

import React from "react";
import { AlertTriangle, RotateCw } from "lucide-react";

interface Props {
  panelLabel: string;
  /** Change this (e.g. panel params) to retry a crashed panel automatically. */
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
    // Visible in devtools; the user sees the card below.
    console.error(`Panel çöktü (${this.props.panelLabel}):`, error, info.componentStack);
  }

  componentDidUpdate(prevProps: Props): void {
    // A crashed panel reused with new params (new file/block/photo) gets a
    // fresh attempt instead of staying on the error card until clicked.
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
          flexDirection: "column",
          alignItems: "center",
          justifyContent: "center",
          gap: 10,
          padding: 24,
          background: "var(--bg)",
          color: "var(--text)",
          textAlign: "center",
        }}
      >
        <AlertTriangle size={28} color="var(--error)" />
        <div style={{ fontSize: 14, fontWeight: 600, color: "var(--text-strong)" }}>
          {this.props.panelLabel} paneli hata verdi
        </div>
        <div
          style={{
            fontSize: 12,
            color: "var(--muted)",
            maxWidth: 520,
            wordBreak: "break-word",
            fontFamily: "'Cascadia Code', Consolas, monospace",
          }}
        >
          {/* Thrown value need not be an Error (string/object) — never crash the fallback itself. */}
          {this.state.error?.message ?? String(this.state.error)}
        </div>
        <button
          type="button"
          onClick={this.reset}
          style={{
            display: "inline-flex",
            alignItems: "center",
            gap: 6,
            height: 26,
            padding: "0 12px",
            borderRadius: 2,
            border: "none",
            background: "var(--accent)",
            color: "#fff",
            fontSize: 12,
            cursor: "pointer",
          }}
        >
          <RotateCw size={13} /> Tekrar dene
        </button>
        <div style={{ fontSize: 12, color: "var(--faint)" }}>
          Uygulamanın geri kalanı çalışmaya devam ediyor.
        </div>
      </div>
    );
  }
}
