import Link from "next/link";
import { getTranslations } from "next-intl/server";
import {
  BACK_TO_THE_SECTION,
  PROBLEM_SECTION_ID,
} from "@/components/problem-picker";
import {
  DUPLICATE,
  POSTING_CAP_ERRORS,
  PROBLEM_TEXT_ERRORS,
} from "@/components/problem-form/form-refused";
import {
  DescriptionQuestion,
  PlaceQuestion,
  TitleQuestion,
} from "@/components/problem-form/problem-questions";
import { type Problem, problemPath } from "@/lib/api/problems";
import { isKeyOf } from "@/lib/is-key-of";
import {
  NEW_PROBLEM_FIELDS,
  PROBLEM_SEARCH,
  PROBLEM_SECTION_FIELD,
  type ProblemText,
  TAKEN_PROBLEM_FIELD,
} from "@/lib/solution-form-values";

const FIELD_IDS = {
  title: "new-problem-title",
  description: "new-problem-description",
  place: "new-problem-place",
} as const;

// The API writes the codes of a new Problem's refusal as those of /publicar after this.
const CODE_PREFIX = "problema-";

/**
 * The part of a Solution's form that writes the new Problem it addresses, in place of the search
 * (problem-picker.tsx): the questions of the posting form that are a Problem's alone, since the
 * Categories and the Tags of the form are filed on both. Each rule refused is said by its field, in
 * the posting form's sentence.
 *
 * `limit` is the cap on Problems the Member is at, in words. `duplicate` is the Problem a refusal
 * named, one the Member posted before, null when nobody can see it: it is offered as the one to
 * address. Its button and the one back to the search are the GET of the search, which keeps
 * everything typed.
 */
export async function NewProblemFields({
  typed,
  limit,
  duplicate,
  error,
}: {
  typed: ProblemText;
  limit: string | null;
  duplicate: Problem | null;
  error: string | string[] | undefined;
}) {
  const [t, tPicker, tPosting] = await Promise.all([
    getTranslations("NewProblem"),
    getTranslations("ProblemPicker"),
    getTranslations("PostingPage"),
  ]);
  const code =
    typeof error === "string" && error.startsWith(CODE_PREFIX)
      ? error.slice(CODE_PREFIX.length)
      : undefined;
  const refused = isKeyOf(PROBLEM_TEXT_ERRORS, code)
    ? PROBLEM_TEXT_ERRORS[code]
    : undefined;
  const question = (field: keyof ProblemText) => ({
    id: FIELD_IDS[field],
    name: NEW_PROBLEM_FIELDS[field],
    value: typed[field],
    invalid: refused?.field === field,
    error: refused?.field === field ? tPosting(refused.copy) : undefined,
  });
  // A cap that refused the form may have passed since, by the API's answer of now.
  const cap =
    limit ??
    (isKeyOf(POSTING_CAP_ERRORS, code)
      ? tPosting(POSTING_CAP_ERRORS[code])
      : null);
  return (
    <>
      <p id={PROBLEM_SECTION_ID} className="proposal-label">
        {t("label")}
      </p>
      <div
        role="group"
        aria-labelledby={PROBLEM_SECTION_ID}
        className="new-problem"
      >
        {/* Enter in a field presses a form's first button, which would otherwise be one that
            leaves these fields. */}
        <button
          type="submit"
          className="visually-hidden"
          tabIndex={-1}
          aria-hidden="true"
        />
        <p className="form-hint">{t("hint")}</p>
        {cap !== null && (
          <p className="form-error" role="alert">
            {cap}
          </p>
        )}
        {code === DUPLICATE && (
          <div className="new-problem-duplicate" role="alert">
            {duplicate === null ? (
              <p>{t("duplicateUnavailable")}</p>
            ) : (
              <>
                <p>{t("duplicate")}</p>
                {/* In a new tab, so reading it does not lose what was typed. */}
                <Link
                  className="problem-choice-title"
                  href={problemPath(duplicate)}
                  target="_blank"
                >
                  {duplicate.title}
                </Link>
                <p className="problem-choice-excerpt">{duplicate.excerpt}</p>
                <button
                  type="submit"
                  className="problem-choose"
                  {...BACK_TO_THE_SECTION}
                  name={TAKEN_PROBLEM_FIELD}
                  value={duplicate.number}
                >
                  {tPicker("choose")}
                </button>
              </>
            )}
          </div>
        )}
        <div>
          <TitleQuestion {...question("title")} />
        </div>
        <div>
          <DescriptionQuestion {...question("description")} rows={8} />
        </div>
        <div>
          <PlaceQuestion {...question("place")} />
        </div>
        <button
          type="submit"
          className="problem-choose"
          {...BACK_TO_THE_SECTION}
          name={PROBLEM_SECTION_FIELD}
          value={PROBLEM_SEARCH}
        >
          {t("backToSearch")}
        </button>
      </div>
    </>
  );
}
