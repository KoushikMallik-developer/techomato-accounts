// Keeps a crashing screen from blanking the whole app: shows the error; Esc still goes back.
import { Component, ReactNode } from "react";

export class ErrorBoundary extends Component<{ children: ReactNode }, { error: Error | null }> {
  state = { error: null as Error | null };
  static getDerivedStateFromError(error: Error) {
    return { error };
  }
  componentDidCatch(error: Error) {
    console.error(error);
  }
  render() {
    if (!this.state.error) return this.props.children;
    return (
      <div className="pad">
        <div className="warn"><b>This screen failed to display.</b> Press Esc to go back. Your saved data is not affected.</div>
        <pre className="small muted">{String(this.state.error.stack ?? this.state.error.message)}</pre>
      </div>
    );
  }
}
