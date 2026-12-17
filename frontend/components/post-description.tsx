import { Fragment } from "react";

// A blank line, or one holding only spaces, ends a paragraph.
const PARAGRAPH_BREAK = /\n[ \t]*\n/;

// The description of a Problem or a Solution as the Member wrote it, in plain text: a blank line
// separates paragraphs and a single line break stays a line break. No Markdown, and an address in
// it is not a link, so a description can never make the page link anywhere.
export function PostDescription({ text }: { text: string }) {
  const paragraphs = text
    .replace(/\r\n?/g, "\n")
    .split(PARAGRAPH_BREAK)
    .map((paragraph) => paragraph.trim())
    .filter((paragraph) => paragraph !== "");
  return (
    <div className="post-description">
      {paragraphs.map((paragraph, index) => (
        <p key={index}>
          {paragraph.split("\n").map((line, lineIndex) => (
            <Fragment key={lineIndex}>
              {lineIndex > 0 && <br />}
              {line}
            </Fragment>
          ))}
        </p>
      ))}
    </div>
  );
}
