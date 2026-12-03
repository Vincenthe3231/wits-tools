import { Extension } from "@tiptap/core";
import { TextSelection } from "@tiptap/pm/state";

// Nonbreaking spaces stay visible and avoid Markdown's indented code syntax.
const indent = "\u00a0\u00a0";

export const ParagraphIndent = Extension.create({
  name: "paragraphIndent",
  addKeyboardShortcuts() {
    const changeIndent = (remove: boolean) => {
      if (!this.editor.isEditable) return false;
      return this.editor.commands.command(({ tr, dispatch }) => {
        const { selection } = tr;
        const { $from, $to } = selection;
        // Let lists and tables keep their own Tab shortcuts.
        if (!(selection instanceof TextSelection) || $from.parent !== $to.parent ||
            $from.depth !== 1 || $from.parent.type.name !== "paragraph") return false;
        const start = $from.start();
        if (remove && !$from.parent.textContent.startsWith(indent)) return false;
        if (dispatch) {
          if (remove) tr.delete(start, start + indent.length);
          else tr.insertText(indent, start);
        }
        return true;
      });
    };
    return {
      Tab: () => changeIndent(false),
      "Shift-Tab": () => changeIndent(true),
    };
  },
});
