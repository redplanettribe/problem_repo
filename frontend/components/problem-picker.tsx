import { getTranslations } from "next-intl/server";
import {
  FoundProblems,
  ProblemChoices,
  ProblemSearchField,
  searchedProblems,
} from "@/components/problem-search";
import type { Problem } from "@/lib/api/problems";
import {
  REPOSITORY_PARAMETER,
  SOLUTION_POSTING_FORM_PATH,
} from "@/lib/api/solutions";
import { isKeyOf } from "@/lib/is-key-of";

// The codes about the Problem that a refused post comes back with.
const ERRORS = {
  problema: "errors.noneChosen",
  "problema-no-disponible": "errors.unavailable",
} as const;

/** The id of the Categories' field of a Solution's form. */
export const SOLUTION_CATEGORIES_ID = "solution-categories";

const SECTION_ID = "problema";
const SEARCH_ID = "solution-problem-search";
const HINT_ID = "solution-problem-hint";
const ERROR_ID = "solution-problem-error";

/**
 * The part of a Solution's form that asks for the one Problem it addresses, when it starts from no
 * Problem's page: a search and what it found as radio buttons. "Buscar" sends the whole form around
 * it as a GET back to its own page, at this part, so what was typed and picked comes back in the
 * query string, with no client JavaScript and nothing stored; `formNoValidate` lets it go with the
 * other fields still empty. The radio buttons are not `required`: the browser's own words would
 * not say why a Problem is needed, as the API's refusal does here.
 *
 * `picked` is the Problem picked before, which stays picked above the results of a search that does
 * not find it. "Elegir este Problema" is the same GET, landing at the Categories: a choice alone
 * sends nothing, and the page then fills the Categories and the Tags in from the one picked.
 * `filledFrom` is the number of the one they were last filled in from, which travels with the form.
 */
export async function ProblemPicker({
  repositoryUrl,
  words,
  picked,
  filledFrom,
  error: code,
}: {
  repositoryUrl: string;
  words: string;
  picked: Problem | null;
  filledFrom: number | null;
  error: string | string[] | undefined;
}) {
  const [found, t] = await Promise.all([
    searchedProblems(words),
    getTranslations("ProblemPicker"),
  ]);
  const pickedIsFound =
    found?.items.some((problem) => problem.number === picked?.number) ?? false;
  const error = isKeyOf(ERRORS, code) ? t(ERRORS[code]) : null;
  return (
    <>
      {/* The id the API's 303 names (`standalone_outcome.rs`), here so the label shows too. */}
      <label id={SECTION_ID} htmlFor={SEARCH_ID}>
        {t("label")}
      </label>
      <div>
        {/* The name the page reads the Repository by, where the post sends `repository`. */}
        <input
          type="hidden"
          name={REPOSITORY_PARAMETER}
          value={repositoryUrl}
        />
        <p id={HINT_ID} className="form-hint">
          {t("hint")}
        </p>
        {error !== null && (
          <p id={ERROR_ID} className="form-error" role="alert">
            {error}
          </p>
        )}
        <ProblemSearchField
          id={SEARCH_ID}
          words={words}
          describedBy={error !== null ? `${HINT_ID} ${ERROR_ID}` : HINT_ID}
          button={{
            formAction: `${SOLUTION_POSTING_FORM_PATH}#${SECTION_ID}`,
            formMethod: "get",
            formNoValidate: true,
          }}
        />
        {picked !== null && !pickedIsFound && (
          <ProblemChoices
            legend={t("picked")}
            problems={[picked]}
            picked={picked.number}
          />
        )}
        {found !== null && (
          <FoundProblems found={found} picked={picked?.number} />
        )}
        {filledFrom !== null && (
          <input type="hidden" name="filled_from" value={filledFrom} />
        )}
        {(picked !== null || (found !== null && found.items.length > 0)) && (
          <button
            type="submit"
            className="problem-choose"
            formAction={`${SOLUTION_POSTING_FORM_PATH}#${SOLUTION_CATEGORIES_ID}`}
            formMethod="get"
            formNoValidate
          >
            {t("choose")}
          </button>
        )}
      </div>
    </>
  );
}
