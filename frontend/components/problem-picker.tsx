import { getTranslations } from "next-intl/server";
import {
  FoundProblems,
  ProblemChoices,
  ProblemSearchField,
  searchedProblems,
} from "@/components/problem-search";
import { readProblem } from "@/lib/api/problems";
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

const SECTION_ID = "problema";
const SEARCH_ID = "solution-problem-search";
const HINT_ID = "solution-problem-hint";
const ERROR_ID = "solution-problem-error";

/** Whether a code of the query string says what is wrong with the Problem picked. */
export function isProblemError(code: unknown): boolean {
  return isKeyOf(ERRORS, code);
}

/**
 * The part of a Solution's form that asks for the one Problem it addresses, when it starts from no
 * Problem's page: a search and what it found as radio buttons. "Buscar" sends the whole form around
 * it as a GET back to its own page, at this part, so what was typed and picked comes back in the
 * query string, with no client JavaScript and nothing stored; `formNoValidate` lets it go with the
 * other fields still empty. The radio buttons are not `required`: the browser's own words would
 * not say why a Problem is needed, as the API's refusal does here.
 *
 * `picked` is the number of the Problem picked before, which stays picked above the results of a
 * search that does not find it; one nobody can see by now is dropped.
 */
export async function ProblemPicker({
  repositoryUrl,
  words,
  picked: number,
  error: code,
}: {
  repositoryUrl: string;
  words: string;
  picked: number | null;
  error: string | string[] | undefined;
}) {
  const [found, read, t] = await Promise.all([
    searchedProblems(words),
    number === null ? null : readProblem(number),
    getTranslations("ProblemPicker"),
  ]);
  // Its poster reads a Hidden one, which no Solution can be posted for.
  const picked = read !== null && !read.hidden ? read : null;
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
      </div>
    </>
  );
}
