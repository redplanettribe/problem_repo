import { getTranslations } from "next-intl/server";
import type { ComponentProps } from "react";
import {
  type ProblemSearchResults,
  type ProblemSummary,
  searchProblems,
} from "@/lib/api/problems";
import { SEARCHED_WORDS_MAX, SEARCH_FIELD } from "@/lib/searched-words";

/** A Problem as a radio button shows it. */
export type ProblemChoice = Pick<
  ProblemSummary,
  "number" | "title" | "excerpt"
>;

/**
 * The Problems a search for `words` finds, its first page alone: more words narrow it. Null when
 * nothing was searched, as with words that clean to nothing, such as a few spaces.
 */
export async function searchedProblems(
  words: string,
): Promise<ProblemSearchResults | null> {
  if (words === "") return null;
  const found = await searchProblems(words, 1);
  return found.query === "" ? null : found;
}

/**
 * The field that searches the Problems to pick one, holding the `words` last searched, and its
 * button, which `button` may send elsewhere than the form around it.
 */
export async function ProblemSearchField({
  id,
  words,
  required,
  describedBy,
  button,
}: {
  id?: string;
  words: string;
  required?: boolean;
  describedBy: string;
  button?: Pick<
    ComponentProps<"button">,
    "formAction" | "formMethod" | "formNoValidate"
  >;
}) {
  const t = await getTranslations("ProblemSearch");
  return (
    <div className="proposing-field">
      <input
        id={id}
        name={SEARCH_FIELD}
        type="search"
        required={required}
        maxLength={SEARCHED_WORDS_MAX}
        defaultValue={words}
        placeholder={t("placeholder")}
        aria-label={t("label")}
        aria-describedby={describedBy}
      />
      <button type="submit" {...button}>
        {t("search")}
      </button>
    </div>
  );
}

/**
 * What the search found, to pick one from, or the sentence that no Problem matches. The one
 * numbered `picked` is picked already. When there are more than shown, a line asks for more words.
 */
export async function FoundProblems({
  found: { items, query, similar, total },
  ...choices
}: { found: ProblemSearchResults } & Omit<
  ComponentProps<typeof ProblemChoices>,
  "legend" | "problems"
>) {
  const t = await getTranslations("ProblemSearch");
  if (items.length === 0) {
    const tSearch = await getTranslations("SearchPage");
    return (
      <p className="problem-choices-none">{tSearch("noProblem", { query })}</p>
    );
  }
  return (
    <>
      <ProblemChoices
        legend={similar ? t("similar", { query }) : t("found", { query })}
        problems={items}
        {...choices}
      />
      {total > items.length && (
        <p className="form-hint">
          {t("more", { shown: items.length, count: total })}
        </p>
      )}
    </>
  );
}

/**
 * Problems to pick one from, each a radio button with its excerpt, so nobody picks the wrong one.
 * One in `addressed`, which the Solution addresses already, says so and cannot be picked.
 */
export async function ProblemChoices({
  legend,
  problems,
  picked,
  addressed,
  required,
}: {
  legend: string;
  problems: ProblemChoice[];
  picked?: number;
  addressed?: ReadonlySet<number>;
  required?: boolean;
}) {
  const t = await getTranslations("ProblemSearch");
  return (
    <fieldset className="problem-choices">
      <legend>{legend}</legend>
      {problems.map(({ number, title, excerpt }) => {
        const already = addressed?.has(number) ?? false;
        return (
          <label key={number}>
            <input
              type="radio"
              name="problem"
              value={number}
              required={required}
              disabled={already}
              defaultChecked={number === picked}
            />
            <span>
              <span className="problem-choice-title">{title}</span>
              {already && (
                <span className="problem-choice-already">{t("already")}</span>
              )}
              <span className="problem-choice-excerpt">{excerpt}</span>
            </span>
          </label>
        );
      })}
    </fieldset>
  );
}
