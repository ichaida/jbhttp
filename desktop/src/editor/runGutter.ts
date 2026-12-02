import { RangeSetBuilder, StateEffect, StateField } from "@codemirror/state";
import { GutterMarker, gutter } from "@codemirror/view";
import type { ParsedRequestSummary } from "../lib/types";

export interface RunGutterConfig {
  requests: ParsedRequestSummary[];
  runningRequestIndex: number | null;
  onRunRequest: (requestIndex: number) => void;
}

export const setRunGutterEffect = StateEffect.define<RunGutterConfig>();

class RunRequestMarker extends GutterMarker {
  readonly request: ParsedRequestSummary;
  readonly isRunning: boolean;
  readonly onRun: (index: number) => void;

  constructor(
    request: ParsedRequestSummary,
    isRunning: boolean,
    onRun: (index: number) => void
  ) {
    super();
    this.request = request;
    this.isRunning = isRunning;
    this.onRun = onRun;
  }

  eq(other: RunRequestMarker): boolean {
    return (
      this.request.index === other.request.index &&
      this.request.name === other.request.name &&
      this.request.line === other.request.line &&
      this.isRunning === other.isRunning
    );
  }

  toDOM(): HTMLElement {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = this.isRunning ? "jb-run-btn running" : "jb-run-btn";
    btn.title = this.isRunning
      ? `Running '${this.request.name}'...`
      : `Run '${this.request.name}' (${this.request.method})`;

    if (this.isRunning) {
      btn.innerHTML = `<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"><path d="M21 12a9 9 0 1 1-6.219-8.56"/></svg>`;
    } else {
      btn.innerHTML = `<svg width="13" height="13" viewBox="0 0 16 16" fill="currentColor"><path d="M4.2 2.6a.6.6 0 0 1 .92-.5l8.4 5.4a.6.6 0 0 1 0 1l-8.4 5.4a.6.6 0 0 1-.92-.5V2.6z"/></svg>`;
    }

    btn.addEventListener("mousedown", (ev) => {
      ev.preventDefault();
      ev.stopPropagation();
      if (!this.isRunning) {
        this.onRun(this.request.index);
      }
    });
    return btn;
  }
}

const runGutterConfigField = StateField.define<RunGutterConfig>({
  create() {
    return {
      requests: [],
      runningRequestIndex: null,
      onRunRequest: () => {},
    };
  },
  update(value, tr) {
    for (const eff of tr.effects) {
      if (eff.is(setRunGutterEffect)) {
        return eff.value;
      }
    }
    return value;
  },
});

export function createRunGutterExtension() {
  return [
    runGutterConfigField,
    gutter({
      class: "cm-jb-run-gutter",
      markers(view) {
        const cfg = view.state.field(runGutterConfigField);
        const builder = new RangeSetBuilder<GutterMarker>();
        const doc = view.state.doc;

        // Deduplicate by line and sort ascending as required by RangeSetBuilder
        const sorted = [...cfg.requests].sort((a, b) => a.line - b.line);
        let lastLine = 0;
        for (const req of sorted) {
          if (req.line >= 1 && req.line <= doc.lines && req.line !== lastLine) {
            const lineInfo = doc.line(req.line);
            builder.add(
              lineInfo.from,
              lineInfo.from,
              new RunRequestMarker(
                req,
                cfg.runningRequestIndex === req.index,
                cfg.onRunRequest
              )
            );
            lastLine = req.line;
          }
        }
        return builder.finish();
      },
    }),
  ];
}
