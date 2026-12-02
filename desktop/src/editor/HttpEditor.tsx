import { useEffect, useRef } from "react";
import { EditorState } from "@codemirror/state";
import {
  EditorView,
  highlightActiveLine,
  highlightActiveLineGutter,
  keymap,
  lineNumbers,
} from "@codemirror/view";
import {
  defaultKeymap,
  history,
  historyKeymap,
  indentWithTab,
} from "@codemirror/commands";
import {
  bracketMatching,
  codeFolding,
  foldAll,
  foldGutter,
  foldKeymap,
  indentOnInput,
  unfoldAll,
} from "@codemirror/language";
import {
  closeBrackets,
  closeBracketsKeymap,
  completionKeymap,
} from "@codemirror/autocomplete";
import { json } from "@codemirror/lang-json";
import {
  highlightSelectionMatches,
  search,
  searchKeymap,
} from "@codemirror/search";
import type { ParsedRequestSummary, VariableRowDto } from "../lib/types";
import { httpLanguage, jetbrainsHighlightStyle } from "./httpLanguage";
import { createRunGutterExtension, setRunGutterEffect } from "./runGutter";
import { httpFoldService } from "./httpFolding";
import { createHttpAutocomplete } from "./httpAutocomplete";
import { createVariableHoverTooltip } from "./httpHoverTooltip";

interface HttpEditorProps {
  fileKey: string;
  value: string;
  isJson: boolean;
  requests: ParsedRequestSummary[];
  variables: VariableRowDto[];
  runningRequestIndex: number | null;
  jumpToLine: { line: number; nonce: number } | null;
  foldCommand: { action: "foldAll" | "unfoldAll"; nonce: number } | null;
  onChange: (nextValue: string) => void;
  onSave: () => void;
  onRunRequest: (requestIndex: number) => void;
  onRunAll: () => void;
  onCursorChange: (line: number, col: number) => void;
}

function makeFoldChevron(open: boolean): HTMLElement {
  const el = document.createElement("span");
  el.className = "jb-fold-chevron";
  el.title = open ? "Collapse block" : "Expand block";
  el.innerHTML = open
    ? `<svg width="11" height="11" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M4 6l4 4 4-4"/></svg>`
    : `<svg width="11" height="11" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M6 4l4 4-4 4"/></svg>`;
  return el;
}

export function HttpEditor({
  fileKey,
  value,
  isJson,
  requests,
  variables,
  runningRequestIndex,
  jumpToLine,
  foldCommand,
  onChange,
  onSave,
  onRunRequest,
  onRunAll,
  onCursorChange,
}: HttpEditorProps) {
  const hostRef = useRef<HTMLDivElement | null>(null);
  const viewRef = useRef<EditorView | null>(null);
  const callbacksRef = useRef({
    onChange,
    onSave,
    onRunRequest,
    onRunAll,
    onCursorChange,
    requests,
    variables,
  });

  callbacksRef.current = {
    onChange,
    onSave,
    onRunRequest,
    onRunAll,
    onCursorChange,
    requests,
    variables,
  };

  // Create or recreate editor when switching file tab or file type
  useEffect(() => {
    const container = hostRef.current;
    if (!container) return;

    const runAtCursor = (view: EditorView): boolean => {
      const { requests: reqs, onRunRequest: runFn } = callbacksRef.current;
      if (reqs.length === 0) return false;
      const curLine = view.state.doc.lineAt(view.state.selection.main.head).number;
      let target = reqs[0];
      for (const r of reqs) {
        if (r.line <= curLine) {
          target = r;
        }
      }
      runFn(target.index);
      return true;
    };

    const extensions = [
      ...(isJson ? [] : createRunGutterExtension()),
      lineNumbers(),
      codeFolding({
        placeholderText: "···",
      }),
      foldGutter({
        markerDOM: (open) => makeFoldChevron(open),
      }),
      ...(isJson ? [] : [httpFoldService]),
      highlightActiveLineGutter(),
      highlightActiveLine(),
      highlightSelectionMatches(),
      bracketMatching(),
      closeBrackets(),
      indentOnInput(),
      search({ top: true }),
      history(),
      isJson ? json() : httpLanguage,
      jetbrainsHighlightStyle,
      ...(isJson
        ? []
        : [
            createHttpAutocomplete(() => callbacksRef.current.variables),
            createVariableHoverTooltip(() => callbacksRef.current.variables),
          ]),
      keymap.of([
        {
          key: "Mod-s",
          run: () => {
            callbacksRef.current.onSave();
            return true;
          },
        },
        {
          key: "Mod-Shift-Enter",
          run: () => {
            callbacksRef.current.onRunAll();
            return true;
          },
        },
        {
          key: "Mod-Enter",
          run: runAtCursor,
        },
        indentWithTab,
        ...closeBracketsKeymap,
        ...completionKeymap,
        ...foldKeymap,
        ...defaultKeymap,
        ...historyKeymap,
        ...searchKeymap,
      ]),
      EditorView.updateListener.of((update) => {
        if (update.docChanged) {
          callbacksRef.current.onChange(update.state.doc.toString());
        }
        if (update.selectionSet || update.docChanged) {
          const head = update.state.selection.main.head;
          const lineInfo = update.state.doc.lineAt(head);
          callbacksRef.current.onCursorChange(
            lineInfo.number,
            head - lineInfo.from + 1
          );
        }
      }),
    ];

    const state = EditorState.create({
      doc: value,
      extensions,
    });

    const view = new EditorView({ state, parent: container });
    viewRef.current = view;

    return () => {
      view.destroy();
      viewRef.current = null;
    };
    // Intentionally recreate only when fileKey or isJson changes
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [fileKey, isJson]);

  // Sync external content changes (e.g. Insert snippet / Import cURL / Reload)
  useEffect(() => {
    const view = viewRef.current;
    if (!view) return;
    const current = view.state.doc.toString();
    if (current !== value) {
      view.dispatch({
        changes: { from: 0, to: current.length, insert: value },
      });
    }
  }, [value]);

  // Update JetBrains green ▶ gutter markers when requests or running state changes
  useEffect(() => {
    const view = viewRef.current;
    if (!view || isJson) return;
    view.dispatch({
      effects: setRunGutterEffect.of({
        requests,
        runningRequestIndex,
        onRunRequest: (idx) => callbacksRef.current.onRunRequest(idx),
      }),
    });
  }, [requests, runningRequestIndex, isJson]);

  // Jump to request line when clicked in Project/Structure sidebar or Command Palette
  useEffect(() => {
    const view = viewRef.current;
    if (!view || !jumpToLine) return;
    const lineNum = Math.max(1, Math.min(jumpToLine.line, view.state.doc.lines));
    const lineInfo = view.state.doc.line(lineNum);
    view.dispatch({
      selection: { anchor: lineInfo.from },
      effects: EditorView.scrollIntoView(lineInfo.from, { y: "center" }),
    });
    view.focus();
  }, [jumpToLine]);

  // Trigger Fold All / Unfold All from EditorToolbar
  useEffect(() => {
    const view = viewRef.current;
    if (!view || !foldCommand) return;
    if (foldCommand.action === "foldAll") {
      foldAll(view);
    } else {
      unfoldAll(view);
    }
  }, [foldCommand]);

  return <div ref={hostRef} className="h-full w-full overflow-hidden" />;
}
