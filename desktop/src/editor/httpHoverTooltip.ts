import { hoverTooltip, type Tooltip } from "@codemirror/view";
import type { VariableRowDto } from "../lib/types";

/**
 * JetBrains-style hover tooltip for `{{variable}}` placeholders in `.http` files.
 * Shows the variable's source layer (`env`, `private-env`, `client.global`, `file`)
 * and resolved value (masked automatically when `private-env` & secrets hidden).
 */
export function createVariableHoverTooltip(getVariables: () => VariableRowDto[]) {
  return hoverTooltip((view, pos): Tooltip | null => {
    const line = view.state.doc.lineAt(pos);
    const rel = pos - line.from;
    const regex = /\{\{\s*([^{}]+?)\s*\}\}/g;
    let match: RegExpExecArray | null;

    while ((match = regex.exec(line.text)) !== null) {
      const start = match.index;
      const end = start + match[0].length;
      if (rel >= start && rel <= end) {
        const varName = match[1].trim();
        const vars = getVariables();
        const found = vars.find((v) => v.name === varName);

        return {
          pos: line.from + start,
          end: line.from + end,
          above: true,
          create() {
            const dom = document.createElement("div");
            dom.className = "jb-hover-tooltip";

            const header = document.createElement("div");
            header.className = "jb-hover-tooltip-header";

            const nameSpan = document.createElement("span");
            nameSpan.className = "jb-hover-tooltip-name";
            nameSpan.textContent = varName;
            header.appendChild(nameSpan);

            const badge = document.createElement("span");
            badge.className = "jb-hover-tooltip-badge";
            if (found) {
              badge.textContent = found.source;
            } else if (varName.startsWith("$auth.")) {
              badge.textContent = "oauth2";
            } else if (varName.startsWith("$")) {
              badge.textContent = "dynamic";
            } else {
              badge.textContent = "unresolved";
              badge.dataset.unresolved = "true";
            }
            header.appendChild(badge);
            dom.appendChild(header);

            const body = document.createElement("div");
            body.className = "jb-hover-tooltip-value";
            if (found) {
              body.textContent = found.value;
            } else if (varName.startsWith("$auth.")) {
              body.textContent = "Resolved at runtime from Security.Auth (OAuth 2.0)";
            } else if (varName.startsWith("$")) {
              body.textContent = "Evaluated dynamically at request execution time";
            } else {
              body.textContent =
                "Not defined in active environment or file (@var). May be set by a script.";
            }
            dom.appendChild(body);
            return { dom };
          },
        };
      }
    }
    return null;
  });
}
