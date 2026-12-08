"""The docs check (spec #33, ticket #61): the docs cannot rot silently.

- Every relative link in a Markdown file git tracks resolves to a file or directory git tracks,
  and its anchor, when it points into a Markdown file, to a heading (or an HTML id) there, slugged
  as GitHub slugs it. A symlink to a tracked Markdown file (CLAUDE.md) is not read again: its
  target's findings name the target.
- Every `just <recipe>` quoted in code (a code span, or a shell block without its comments) in
  README.md, CONTRIBUTING.md or the root AGENTS.md names a recipe. Missing files are skipped.

usage: git ls-files -z | RECIPES="$(just --summary)" python3 docs-check.py, from the root of
       the repo to check

The file list on stdin is what git tracks, so a new file counts once it is staged; RECIPES is
the space-separated recipe list from `just` itself. It reads only those and the files on disk,
never the network: external URLs are not checked. `just check-docs` runs it inside the pinned
Python image with no network; `.github/scripts/tests/test_docs_check.py` tests it.
"""

import html
import os
import posixpath
import re
import sys
from urllib.parse import unquote

# The files whose quoted `just` commands must be recipes.
COMMAND_FILES = ("README.md", "CONTRIBUTING.md", "AGENTS.md")

FENCE = re.compile(r"^ {0,3}(`{3,}|~{3,})[ \t]*([^`\s]*)")
# The fenced blocks read for commands: shell, or no language at all.
SHELL_FENCES = {"", "sh", "bash", "shell", "console", "zsh"}
SHELL_COMMENT = re.compile(r"(?:^|\s)#.*")
HTML_COMMENT = re.compile(r"<!--.*?-->", re.DOTALL)
# A heading may sit in a blockquote.
ATX_HEADING = re.compile(r"^(?: {0,3}>)* {0,3}#{1,6}(?:[ \t]+(.*?))?(?:[ \t]+#+)?[ \t]*$")
SETEXT_UNDERLINE = re.compile(r"^ {0,3}(?:=+|-+)[ \t]*$")
# A line that cannot be a setext heading's text: blank, a heading, a list item, a quote, a table
# row or a thematic break.
NOT_SETEXT_TEXT = re.compile(r"^\s*$|^ {0,3}(?:#|[-*+>|]|\d+[.)]\s|(?:[-*_][ \t]*){3,}$)")
CODE_SPAN = re.compile(r"(`+)(.+?)(?<!`)\1(?!`)", re.DOTALL)
HTML_ID = re.compile(r"<[A-Za-z][^>]*?\s(?:id|name)\s*=\s*[\"']([^\"']+)[\"']")

# A link's text, which may hold one level of brackets.
LINK_TEXT = r"!?\[((?:[^\[\]]|\[[^\[\]]*\])*)\]"
# `[text](target "title")` and `![alt](target)`.
INLINE_LINK = re.compile(
    LINK_TEXT + r"\(\s*"
    r"(?P<target><[^<>\n]*>|(?:[^\s()]|\([^\s()]*\))+)"
    r"(?:\s+(?:\"[^\"]*\"|'[^']*'|\([^()]*\)))?\s*\)"
)
REFERENCE_DEFINITION = re.compile(
    r"^ {0,3}\[[^\]]+\]:[ \t]*(?P<target><[^<>\n]*>|\S+)", re.MULTILINE
)
HTML_LINK = re.compile(r"<[A-Za-z][^>]*?\s(?:href|src)\s*=\s*[\"'](?P<target>[^\"']*)[\"']")
SCHEME = re.compile(r"^[A-Za-z][A-Za-z0-9+.-]*:")

# `just <recipe>` at the start of a command. Three quoted forms are not read as a recipe name:
# a flag (`just --list`), a placeholder (`just <recipe>`) and a variable override
# (`just url=x smoke`).
JUST_COMMAND = re.compile(r"(?:^|(?<=[\s;&|(]))just[ \t]+([A-Za-z0-9_][A-Za-z0-9_-]*)(?![\w=-])")


class Markdown:
    """A Markdown file split into the prose to read links from and the code to read commands
    from, each keeping its line numbers."""

    def __init__(self, text):
        self.prose_lines = []
        self.fenced = []  # (line number, line) inside shell code blocks, without comments
        fence = None
        shell = False
        for number, line in enumerate(text.split("\n"), start=1):
            match = FENCE.match(line)
            if fence is None and match:
                fence = match.group(1)
                shell = match.group(2).lower() in SHELL_FENCES
                self.prose_lines.append("")
            elif fence is not None:
                marker = match and match.group(1)
                closing = marker and marker[0] == fence[0] and len(marker) >= len(fence)
                if closing and not line.strip().strip(fence[0]):
                    fence = None
                elif shell:
                    self.fenced.append((number, SHELL_COMMENT.sub("", line)))
                self.prose_lines.append("")
            else:
                self.prose_lines.append(line)
        # HTML comments are not rendered: blank them out, keeping their newlines.
        self.prose = HTML_COMMENT.sub(blank, "\n".join(self.prose_lines))
        self.prose_lines = self.prose.split("\n")

    def line_of(self, offset):
        return self.prose.count("\n", 0, offset) + 1

    def code_spans(self):
        """(line number, code) of every inline code span in the prose."""
        return [(self.line_of(m.start()), m.group(2)) for m in CODE_SPAN.finditer(self.prose)]

    def without_code_spans(self):
        # Blank each span out, keeping its newlines, so offsets and line numbers hold.
        return CODE_SPAN.sub(blank, self.prose)

    def links(self):
        """(line number, target) of every link in the prose."""
        prose = self.without_code_spans()
        found = []
        for pattern in (INLINE_LINK, REFERENCE_DEFINITION, HTML_LINK):
            for match in pattern.finditer(prose):
                found.append((self.line_of(match.start("target")), match.group("target")))
        return sorted(found)

    def anchors(self):
        """Every anchor GitHub gives the file: its headings' slugs and its HTML ids."""
        slugs = {}
        anchors = set()
        previous = ""
        for line in self.prose_lines:
            heading = None
            atx = ATX_HEADING.match(line)
            if atx:
                heading = atx.group(1) or ""
            elif SETEXT_UNDERLINE.match(line) and not NOT_SETEXT_TEXT.match(previous):
                heading = previous.strip()
            if heading is not None:
                base = slug(heading)
                count = slugs.get(base, 0)
                slugs[base] = count + 1
                anchors.add(base if count == 0 else f"{base}-{count}")
            anchors.update(HTML_ID.findall(line))
            previous = "" if heading is not None else line
        return anchors


def blank(match):
    """The match with everything but its newlines turned into spaces, so offsets hold."""
    return re.sub(r"[^\n]", " ", match.group(0))


def slug(heading):
    """The anchor GitHub gives a heading: its rendered text, lowercased, with punctuation dropped
    and each space turned into a hyphen; a repeated heading gets -1, -2 and so on (see anchors)."""
    text = re.sub(LINK_TEXT + r"\([^)]*\)", r"\1", heading)  # links
    text = html.unescape(re.sub(r"<[^>]+>", "", text))  # HTML tags and entities
    text = re.sub(r"[`*~]", "", text)
    text = re.sub(r"(?<!\w)_+|_+(?!\w)", "", text)  # emphasis, not snake_case
    text = re.sub(r"[^\w\- ]", "", text.strip().lower())
    return text.replace(" ", "-")


class Repo:
    def __init__(self, listed):
        self.files = {path for path in listed if os.path.isfile(path)}
        self.dirs = {posixpath.dirname(path) for path in self.files}
        for directory in list(self.dirs):
            while directory:
                directory = posixpath.dirname(directory)
                self.dirs.add(directory)
        self.markdown = {}

    def markdown_files(self):
        """The Markdown files to read, each once: a symlink to a file git tracks (CLAUDE.md, a link
        to AGENTS.md) is left to its target, so a finding names the file to edit. A link to the
        symlink still resolves, as it stays in self.files."""
        root = os.path.realpath(".")
        once = []
        for path in sorted(p for p in self.files if p.endswith(".md")):
            if os.path.islink(path):
                target = os.path.relpath(os.path.realpath(path), root).replace(os.sep, "/")
                if target in self.files:
                    continue
            once.append(path)
        return once

    def parse(self, path):
        if path not in self.markdown:
            with open(path, encoding="utf-8") as f:
                self.markdown[path] = Markdown(f.read())
        return self.markdown[path]

    def broken(self, source, target):
        """Why `target`, a link in `source`, does not resolve, or None when it does."""
        if target.startswith("<") and target.endswith(">"):
            target = target[1:-1]
        if not target or SCHEME.match(target) or target.startswith("//"):
            return None  # external, out of scope
        path, _, anchor = target.partition("#")
        path = unquote(path.split("?", 1)[0])
        if not path:
            resolved = source
        else:
            base = "" if path.startswith("/") else posixpath.dirname(source)
            resolved = posixpath.normpath(posixpath.join(base, path.lstrip("/")))
            if resolved == ".":
                resolved = ""
            if resolved == ".." or resolved.startswith("../"):
                return "it points out of the repository"
            if resolved not in self.files and resolved not in self.dirs:
                return f"no file or directory {resolved} that git tracks"
        # GitHub prefixes every heading id with `user-content-`; a link may name either.
        anchor = unquote(anchor).removeprefix("user-content-")
        # Only a Markdown file's anchors are checked; GitHub makes the others, like a source
        # file's #L10.
        if anchor and resolved.endswith(".md") and resolved in self.files:
            if anchor not in self.parse(resolved).anchors():
                return f"no heading '{anchor}' in {resolved}"
        return None


def main():
    recipes = os.environ.get("RECIPES")
    if recipes is None:
        print('docs-check: RECIPES is not set; run it with RECIPES="$(just --summary)"', file=sys.stderr)
        return 2
    recipes = set(recipes.split())

    listed = [path for path in sys.stdin.read().split("\0") if path]
    repo = Repo(listed)
    errors = []
    for path in repo.markdown_files():
        doc = repo.parse(path)
        for line, target in doc.links():
            reason = repo.broken(path, target)
            if reason:
                errors.append(f"{path}:{line}: broken link '{target}': {reason}")
        if path in COMMAND_FILES:
            for line, code in sorted(doc.code_spans() + doc.fenced):
                for match in JUST_COMMAND.finditer(code):
                    if match.group(1) not in recipes:
                        line_of_match = line + code.count("\n", 0, match.start())
                        errors.append(
                            f"{path}:{line_of_match}: 'just {match.group(1)}' is not a just recipe"
                        )

    for error in errors:
        print(f"docs-check: {error}", file=sys.stderr)
    if errors:
        print(f"docs-check: {len(errors)} broken link(s) or command(s)", file=sys.stderr)
        return 1
    print(
        f"docs-check: every relative link in {len(repo.markdown)} Markdown files"
        " and every quoted just command resolves"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
