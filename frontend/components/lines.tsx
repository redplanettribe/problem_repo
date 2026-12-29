import { Fragment } from "react";

/**
 * What ends a paragraph of a text a Member wrote, a description or a Comment: one or more blank
 * lines, or lines holding only spaces.
 */
export const PARAGRAPH_BREAK = /\n(?:[ \t]*\n)+/;

/** Plain text a Member wrote, its single line breaks kept. */
export function Lines({ text }: { text: string }) {
  return text.split("\n").map((line, index) => (
    <Fragment key={index}>
      {index > 0 && <br />}
      {line}
    </Fragment>
  ));
}
