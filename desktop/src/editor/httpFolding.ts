import { foldService } from "@codemirror/language";
import type { EditorState } from "@codemirror/state";

/**
 * Custom CodeMirror 6 fold service for JetBrains `.http` / `.rest` files.
 *
 * Supports folding:
 *  1. Entire `###` request sections (from `### ...` down to before the next `###`)
 *  2. Inline JS script blocks (`< {% ... %}`, `> {% ... %}`, `={% ... %}`)
 *  3. Nested `{ ... }` and `[ ... ]` JSON / GraphQL / JS blocks
 *  4. Multipart `--boundary` parts
 */
export const httpFoldService = foldService.of(
  (state: EditorState, lineStart: number, lineEnd: number) => {
    const doc = state.doc;
    const line = doc.lineAt(lineStart);
    const text = line.text;
    const trimmed = text.trim();

    // 1. Fold entire `###` request section
    if (trimmed.startsWith("###")) {
      let endLine = doc.lines;
      let inScript = false;
      for (let n = line.number + 1; n <= doc.lines; n++) {
        const lText = doc.line(n).text.trim();
        if (!inScript && (lText.startsWith("< {%") || lText.startsWith("> {%") || lText.startsWith("={%"))) {
          if (!lText.includes("%}")) inScript = true;
        } else if (inScript && lText.includes("%}")) {
          inScript = false;
        } else if (!inScript && lText.startsWith("###")) {
          endLine = n - 1;
          break;
        }
      }
      // Trim trailing blank lines inside the section
      while (endLine > line.number && doc.line(endLine).text.trim() === "") {
        endLine--;
      }
      if (endLine > line.number) {
        return { from: lineEnd, to: doc.line(endLine).to };
      }
      return null;
    }

    // 2. Fold inline JS script blocks (`< {%`, `> {%`, `={%`)
    if (
      (trimmed.startsWith("< {%") ||
        trimmed.startsWith("> {%") ||
        trimmed.startsWith("={%")) &&
      !trimmed.includes("%}")
    ) {
      for (let n = line.number + 1; n <= doc.lines; n++) {
        const nextLine = doc.line(n);
        if (nextLine.text.includes("%}")) {
          return { from: lineEnd, to: nextLine.to };
        }
      }
      return null;
    }

    // 3. Fold multipart `--boundary` part
    if (trimmed.startsWith("--") && !trimmed.endsWith("--") && trimmed.length > 2) {
      const marker = trimmed;
      const endMarker = `${marker}--`;
      for (let n = line.number + 1; n <= doc.lines; n++) {
        const lTrim = doc.line(n).text.trim();
        if (lTrim === marker || lTrim === endMarker) {
          const prev = n - 1;
          if (prev > line.number) {
            return { from: lineEnd, to: doc.line(prev).to };
          }
          return null;
        }
      }
      return null;
    }

    // 4. Fold `{ ... }` or `[ ... ]` blocks (JSON body, GraphQL query/variables, JS functions)
    const lastChar = trimmed[trimmed.length - 1];
    if (lastChar === "{" || lastChar === "[") {
      const openChar = lastChar;
      const closeChar = openChar === "{" ? "}" : "]";
      let depth = 0;
      let inStr = false;
      let quote = "";

      for (let n = line.number; n <= doc.lines; n++) {
        const l = doc.line(n);
        const s = l.text;
        for (let i = 0; i < s.length; i++) {
          const ch = s[i];
          if (inStr) {
            if (ch === "\\") {
              i++;
              continue;
            }
            if (ch === quote) inStr = false;
            continue;
          }
          if (ch === '"' || ch === "'") {
            inStr = true;
            quote = ch;
            continue;
          }
          if (ch === openChar) depth++;
          else if (ch === closeChar) {
            depth--;
            if (depth === 0 && n > line.number) {
              return { from: lineEnd, to: l.from + i + 1 };
            }
          }
        }
      }
    }

    return null;
  }
);
