"""docs-check.py against fixture repos: the exit status and the message naming the file and the
broken link or command. `just check-docs` runs it inside the pinned Python image, with no network:

    python3 -m unittest discover -s .github/scripts/tests -p 'test_*.py'
"""

import os
import subprocess
import sys
import tempfile
import textwrap
import unittest

SCRIPT = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "docs-check.py")

RECIPES = "check check-docs dev logs smoke"


class DocsCheck(unittest.TestCase):
    def run_check(self, files, recipes=RECIPES, tracked=None, symlinks=None):
        """Write `files` into a fresh repo, add `symlinks` (path to target, as git stores a
        tracked symlink) and run the check there. `tracked` is the file list git would hand the
        check; by default every file and symlink written."""
        symlinks = symlinks or {}
        with tempfile.TemporaryDirectory() as repo:
            def place(path):
                full = os.path.join(repo, path)
                os.makedirs(os.path.dirname(full), exist_ok=True)
                return full

            for path, content in files.items():
                with open(place(path), "w", encoding="utf-8") as f:
                    f.write(textwrap.dedent(content))
            for path, target in symlinks.items():
                os.symlink(target, place(path))
            listed = list(files) + list(symlinks) if tracked is None else tracked
            env = {k: v for k, v in os.environ.items() if k != "RECIPES"}
            if recipes is not None:
                env["RECIPES"] = recipes
            return subprocess.run(
                [sys.executable, SCRIPT],
                cwd=repo,
                env=env,
                input="".join(p + "\0" for p in listed),
                capture_output=True,
                text=True,
            )

    def assert_passes(self, files, **kwargs):
        result = self.run_check(files, **kwargs)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        return result

    def assert_fails(self, files, *messages, **kwargs):
        result = self.run_check(files, **kwargs)
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        for message in messages:
            self.assertIn(message, result.stderr)
        return result


class Links(DocsCheck):
    def test_links_that_resolve_pass(self):
        self.assert_passes(
            {
                "README.md": """\
                    # Problem Repository

                    See [the ADR](docs/adr/0001-first.md), [its heading](docs/adr/0001-first.md#the-decision),
                    [the ADRs](docs/adr/), [the license](LICENSE "AGPL") and [below](#quick-start).
                    ![logo](<docs/a logo.png>) and [encoded](docs/a%20logo.png).
                    [A reference][adr] and [a rooted link](/LICENSE).
                    [A source line](backend/main.rs#L10).
                    [External](https://example.org/missing) and [mail](mailto:info@example.org).

                    [adr]: docs/adr/0001-first.md#context

                    ## Quick start
                    """,
                "docs/adr/0001-first.md": """\
                    # 1. The first decision

                    ## Context

                    ## The decision

                    Back to [the README](../../README.md#problem-repository).
                    """,
                "docs/a logo.png": "",
                "LICENSE": "",
                "backend/main.rs": "",
            }
        )

    def test_github_heading_anchors(self):
        self.assert_passes(
            {
                "README.md": """\
                    # Notes

                    [1](#when-a-deploy-fails) [2](#the-just-check-recipe) [3](#problems-and-solutions)
                    [4](#qué-es-un-problema) [5](#faq) [6](#faq-1) [7](#snake_case-names)
                    [8](#setext-heading) [9](#custom-anchor) [10](#adr-0008-deploys)
                    [11](#closed-atx)

                    ## When a deploy fails

                    ## The `just check` recipe

                    ### **Problems** and _Solutions_

                    ## ¿Qué es un Problema?

                    ## FAQ

                    ## FAQ

                    ## snake_case names

                    Setext heading
                    --------------

                    <a id="custom-anchor"></a>

                    ## [ADR 0008](docs/adr.md): deploys

                    ## Closed ATX ##
                    """,
                "docs/adr.md": "",
            }
        )

    def test_a_missing_file_fails_naming_the_file_and_link(self):
        self.assert_fails(
            {"docs/guide.md": "Read [the ADR](adr/0009-missing.md).\n"},
            "docs/guide.md:1: broken link 'adr/0009-missing.md'",
        )

    def test_a_missing_anchor_fails_naming_the_file_and_link(self):
        result = self.assert_fails(
            {
                "README.md": "# Title\n\nSee [deploys](#deploys) and [ADR](docs/adr.md#status).\n",
                "docs/adr.md": "# ADR\n\n## Context\n",
            },
            "README.md:3: broken link '#deploys'",
            "README.md:3: broken link 'docs/adr.md#status'",
        )
        self.assertIn("no heading", result.stderr)

    def test_a_file_git_does_not_track_is_missing(self):
        self.assert_fails(
            {"README.md": "Copy [the env](.env).\n", ".env": ""},
            "README.md:1: broken link '.env'",
            tracked=["README.md"],
        )

    def test_a_link_out_of_the_repo_fails(self):
        self.assert_fails(
            {"README.md": "See [up](../other/README.md).\n"},
            "README.md:1: broken link '../other/README.md'",
        )

    def test_a_broken_reference_definition_fails(self):
        self.assert_fails(
            {"README.md": "See [the ADR][adr].\n\n[adr]: docs/missing.md\n"},
            "README.md:3: broken link 'docs/missing.md'",
        )

    def test_a_broken_html_link_fails(self):
        self.assert_fails(
            {"README.md": '<img src="docs/missing.png" alt="">\n'},
            "README.md:1: broken link 'docs/missing.png'",
        )

    def test_links_in_code_are_not_links(self):
        self.assert_passes(
            {
                "README.md": """\
                    Write links as `[text](missing.md)`.

                    ```markdown
                    [text](missing.md)
                    ```

                    ~~~
                    [text](#missing)
                    ~~~
                    """
            }
        )

    def test_links_in_html_comments_are_not_links(self):
        self.assert_passes({"README.md": "<!-- [old](gone.md)\n[older](#gone) -->\n"})

    def test_github_anchor_variants(self):
        self.assert_passes(
            {
                "README.md": """\
                    [1](#quoted-heading) [2](#fish--chips) [3](#user-content-fish--chips)

                    > ## Quoted heading

                    ## Fish &amp; Chips
                    """
            }
        )

    def test_every_broken_link_is_reported(self):
        result = self.assert_fails(
            {
                "README.md": "[a](a.md)\n",
                "docs/b.md": "[c](c.md)\n",
            },
            "README.md:1: broken link 'a.md'",
            "docs/b.md:1: broken link 'c.md'",
        )
        self.assertIn("2 broken", result.stderr)

    def test_a_symlinked_markdown_file_is_read_once_through_its_target(self):
        # CLAUDE.md is a tracked symlink to AGENTS.md: a broken anchor in AGENTS.md is reported
        # once, against AGENTS.md, never again against CLAUDE.md.
        result = self.assert_fails(
            {"AGENTS.md": "# Agents\n\n[gone](#missing)\n"},
            "AGENTS.md:3: broken link '#missing'",
            symlinks={"CLAUDE.md": "AGENTS.md"},
        )
        self.assertNotIn("CLAUDE.md", result.stderr)
        self.assertIn("1 broken", result.stderr)

    def test_a_link_to_a_symlinked_markdown_file_resolves(self):
        self.assert_passes(
            {
                "AGENTS.md": "# Agents\n\n## Commands\n",
                "README.md": "See [CLAUDE.md](CLAUDE.md) and [its commands](CLAUDE.md#commands).\n",
            },
            symlinks={"CLAUDE.md": "AGENTS.md"},
        )

    def test_a_symlink_to_an_untracked_markdown_file_is_still_read(self):
        # Its target is checked nowhere else, so the symlink is.
        self.assert_fails(
            {"vendor/notes.md": "[a](missing.md)\n"},
            "docs/notes.md:1: broken link 'missing.md'",
            symlinks={"docs/notes.md": "../vendor/notes.md"},
            tracked=["docs/notes.md"],
        )

    def test_markdown_files_git_does_not_track_are_not_checked(self):
        self.assert_passes(
            {"README.md": "# Title\n", "notes.md": "[a](missing.md)\n"},
            tracked=["README.md"],
        )


class JustCommands(DocsCheck):
    def test_quoted_recipes_pass(self):
        self.assert_passes(
            {
                "README.md": """\
                    Run `just dev`, then `just logs backend` or `just smoke <url>`.
                    `just` on its own lists every recipe; `just --list` too.
                    We just ship it: prose is not a command.

                    ```sh
                    cd problem_repo && just check
                    just check-docs
                    ```
                    """,
                "AGENTS.md": "Before a commit, run `just check`.\n",
            }
        )

    def test_comments_and_non_shell_blocks_are_not_commands(self):
        self.assert_passes(
            {
                "README.md": """\
                    ```sh
                    # just run this once
                    just dev  # just once
                    ```

                    ```text
                    We just ship it.
                    ```

                    Override a variable with `just url=http://x smoke`.
                    """
            }
        )

    def test_an_unknown_recipe_fails_naming_the_file_and_command(self):
        self.assert_fails(
            {"README.md": "# Title\n\nRun `just test` first.\n"},
            "README.md:3: 'just test' is not a just recipe",
        )

    def test_an_unknown_recipe_in_a_code_block_fails(self):
        self.assert_fails(
            {"CONTRIBUTING.md": "```sh\njust dev\njust lint\n```\n"},
            "CONTRIBUTING.md:3: 'just lint' is not a just recipe",
        )

    def test_the_root_agents_file_is_checked(self):
        self.assert_fails(
            {"AGENTS.md": "Run `just fmt`.\n"},
            "AGENTS.md:1: 'just fmt' is not a just recipe",
        )

    def test_other_files_are_not_checked_for_commands(self):
        self.assert_passes(
            {"docs/agents/AGENTS.md": "Run `just fmt`.\n", "docs/notes.md": "Run `just fmt`.\n"}
        )

    def test_the_recipes_come_from_the_environment(self):
        self.assert_fails(
            {"README.md": "Run `just dev`.\n"},
            "README.md:1: 'just dev' is not a just recipe",
            recipes="check",
        )

    def test_without_recipes_the_check_refuses_to_run(self):
        result = self.run_check({"README.md": "# Title\n"}, recipes=None)
        self.assertEqual(result.returncode, 2, result.stderr)
        self.assertIn("RECIPES", result.stderr)


if __name__ == "__main__":
    unittest.main()
