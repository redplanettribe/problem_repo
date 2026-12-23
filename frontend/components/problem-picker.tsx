import { getTranslations } from "next-intl/server";
import {
  FoundProblems,
  ProblemChoices,
  ProblemSearchField,
  searchedProblems,
} from "@/components/problem-search";
import type { Problem } from "@/lib/api/problems";
import {
  type NewProblemCode,
  type ProblemChoiceCode,
  SOLUTION_POSTING_FORM_PATH,
} from "@/lib/api/solutions";
import { type OutcomeCopy, readOutcome } from "@/lib/outcome-code";
import { NEW_PROBLEM, PROBLEM_SECTION_FIELD } from "@/lib/solution-form-values";

const UNAVAILABLE = "problema-no-disponible" satisfies ProblemChoiceCode;
const BOTH = "problema-doble" satisfies NewProblemCode;

/** The one code of a new Problem said at the search: the API sends it only when the request does not
 * say which part was shown, and the search is what then opens. */
export type BothProblemsCode = typeof BOTH;

/** What the search shows for each code that refuses the Problem of a post. */
export const PROBLEM_PICKER_ERRORS = {
  problema: "errors.noneChosen",
  [UNAVAILABLE]: "errors.unavailable",
  [BOTH]: "errors.both",
} as const satisfies OutcomeCopy<ProblemChoiceCode | BothProblemsCode>;

/** The id of the Categories' field of a Solution's form. */
export const SOLUTION_CATEGORIES_ID = "solution-categories";

/** The id of the part that asks for the Problem, which the API's 303 names
 * (`standalone_outcome.rs`). */
export const PROBLEM_SECTION_ID = "problema";

const SEARCH_ID = "solution-problem-search";
const HINT_ID = "solution-problem-hint";
const ERROR_ID = "solution-problem-error";

/** What makes a button send the whole form back to its own page, at the part that asks for the
 * Problem. */
export const BACK_TO_THE_SECTION = {
  formAction: `${SOLUTION_POSTING_FORM_PATH}#${PROBLEM_SECTION_ID}`,
  formMethod: "get",
  formNoValidate: true,
} as const;

/**
 * The search of the Problems and what it found as radio buttons. "Buscar" sends the whole form around
 * it as a GET back to its own page, at this part, so what was typed and picked comes back in the
 * query string, with no need of JavaScript nor of the draft the form keeps; `formNoValidate` lets it go with the
 * other fields still empty. The radio buttons are not `required`: the browser's own words would
 * not say why a Problem is needed, as the API's refusal does here.
 *
 * `picked` is the Problem picked before, which stays picked above the results of a search that does
 * not find it. "Elegir este Problema" is the same GET, landing at the Categories: a choice alone
 * sends nothing, and the page then fills the Categories and the Tags in from the one picked.
 * "No encuentro el Problema" is that GET too, and opens the fields of a new one, unless the Member is
 * at the `limit` on Problems, which is said here before they write any. `pickedIsGone` says that the
 * one picked can be seen by nobody any more, as the API's refusal does, unless the request named a new
 * one too, which is said first.
 */
export async function ProblemPicker({
  words,
  picked,
  pickedIsGone,
  limit,
  error: code,
}: {
  words: string;
  picked: Problem | null;
  pickedIsGone: boolean;
  limit: string | null;
  error: string | string[] | undefined;
}) {
  const [found, t] = await Promise.all([
    searchedProblems(words),
    getTranslations("ProblemPicker"),
  ]);
  const pickedIsFound =
    found?.items.some((problem) => problem.number === picked?.number) ?? false;
  const { copy: refusal } = readOutcome(PROBLEM_PICKER_ERRORS, code);
  const copy =
    pickedIsGone && refusal !== PROBLEM_PICKER_ERRORS[BOTH]
      ? PROBLEM_PICKER_ERRORS[UNAVAILABLE]
      : refusal;
  const error = copy && t(copy);
  return (
    <>
      {/* The id is here, not on the part below, so that the label shows too. */}
      <label id={PROBLEM_SECTION_ID} htmlFor={SEARCH_ID}>
        {t("label")}
      </label>
      <div>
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
          button={BACK_TO_THE_SECTION}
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
        <div className="problem-not-found">
          {limit !== null && (
            <p className="form-error" role="alert">
              {t("limited", { limit })}
            </p>
          )}
          <button
            type="submit"
            className="problem-choose"
            {...BACK_TO_THE_SECTION}
            name={PROBLEM_SECTION_FIELD}
            value={NEW_PROBLEM}
          >
            {t("notFound")}
          </button>
        </div>
      </div>
    </>
  );
}
