import type { Metadata } from "next";
import { redirect } from "next/navigation";
import { getTranslations } from "next-intl/server";
import { CheckedRepository } from "@/components/checked-repository";
import { problemLimitInWords } from "@/components/posting-limits";
import { NEW_PROBLEM_ERRORS } from "@/components/new-problem-fields";
import { PROBLEM_PICKER_ERRORS } from "@/components/problem-picker";
import {
  SOLUTION_FIELDS_ERRORS,
  SolutionForm,
} from "@/components/solution-form";
import { UnknownRefusal } from "@/components/unknown-refusal";
import {
  type Problem,
  readPostingState,
  readProblem,
} from "@/lib/api/problems";
import {
  addressingBlockPath,
  LOG_IN_TO_POST_SOLUTION,
  POST_STANDALONE_SOLUTION_PATH,
  readSolutionPostingState,
  readStandaloneProposal,
  repositoryIn,
  repositoryUrl,
  SOLUTION_POSTING_PATH,
  type SolutionPostingFormPageError,
  solutionPostingErrorPath,
} from "@/lib/api/solutions";
import { currentMemberWithCurrentConsent } from "@/lib/consent";
import { DRAFT_FORMS, postingDraft } from "@/lib/form-draft";
import { type OutcomeCopy, readOutcome } from "@/lib/outcome-code";
import { postedBeforeIn, refusedTagIn } from "@/lib/outcome-parameters";
import { postNumberIn } from "@/lib/post-number";
import { searchedWordsOf } from "@/lib/search-address";
import { SEARCH_FIELD } from "@/lib/searched-words";
import {
  FILLED_FROM_FIELD,
  isBlankProblem,
  problemAskedIn,
  typedProblemIn,
  typedSolutionIn,
  withFilingOf,
} from "@/lib/solution-form-values";
import { fieldIn, isTextMissing } from "@/lib/typed-in-query";
import { solutionListPath } from "@/lib/solution-list-address";

// The whole set, which tells an unknown code: the fields of the Solution and the part that asks for
// the Problem read the same `error`, each against its own part.
const ERRORS = {
  ...SOLUTION_FIELDS_ERRORS,
  ...PROBLEM_PICKER_ERRORS,
  ...NEW_PROBLEM_ERRORS,
} as const satisfies OutcomeCopy<SolutionPostingFormPageError, unknown>;

export async function generateMetadata(): Promise<Metadata> {
  const t = await getTranslations("SolutionPostingFormPage");
  return {
    title: t("title"),
    // Behind a login, not content, as the first step is.
    robots: { index: false, follow: false },
  };
}

// The second step of posting a Solution that starts from its Repository, at
// ?repositorio=<address>: a sheet of what the first step found, with no host asked here, and the
// form, which asks for the Problem too. Its search of the Problems and the API's refusals come back
// here with what was typed in the query string, under the names of the fields, and the Categories
// and the Tags are filled in from the Problem picked. A new one is written here too, opened and
// closed by the same GET; a Member at their cap on Problems is told so in place of its fields, or
// above them once they typed in them or the API refused what they typed. Whatever leaves nothing to
// do here leads elsewhere, as on a Problem's page: no check from the last hour or a Hidden
// Solution, to the first step, which says so; a Repository that became a Solution since, to its
// page; and a block or a posting cap, to the first step, which reads it from the API. Checks used
// up do not: the one made serves.
export default async function SolutionPostingFormPage({
  searchParams,
}: PageProps<"/publicar/solucion/formulario">) {
  const member = await currentMemberWithCurrentConsent();
  if (!member) redirect(LOG_IN_TO_POST_SOLUTION);
  const query = await searchParams;
  const [proposal, { posting }, t] = await Promise.all([
    readStandaloneProposal(repositoryIn(query)),
    readSolutionPostingState(),
    getTranslations("SolutionPostingFormPage"),
  ]);
  const { refusal, repository, solution } = proposal;
  if (solution !== null) redirect(addressingBlockPath(solution));
  if (refusal !== null || repository === null) {
    // Only a step that starts from a Problem answers `ya-atiende`, which this page's set lacks.
    const why = refusal === "ya-atiende" ? null : refusal;
    redirect(solutionPostingErrorPath(why ?? "repositorio-vencido"));
  }
  if (posting.refusal !== null) redirect(SOLUTION_POSTING_PATH);
  const newProblemRefused =
    readOutcome(NEW_PROBLEM_ERRORS, query.error).copy !== null;
  const asked = problemAskedIn(query, newProblemRefused);
  const typedProblem = typedProblemIn(query);
  const [picked, duplicate, limit] = await Promise.all([
    visibleProblem(asked.picked),
    visibleProblem(postedBeforeIn(query)),
    asked.writing ? problemLimit() : null,
  ]);
  const writing =
    asked.writing &&
    (limit === null || newProblemRefused || !isBlankProblem(typedProblem));
  const typed = typedSolutionIn(query);
  const filledBefore = postNumberIn(fieldIn(query, FILLED_FROM_FIELD));
  // A refused form comes back as it was sent, so that it never shows filled in what its sentence
  // says is missing.
  const { values, filledFrom, justFilledIn } =
    query.error === undefined && !writing
      ? await withFilingOf(picked, typed, filledBefore)
      : { values: typed, filledFrom: filledBefore, justFilledIn: false };

  return (
    <main className="page">
      {readOutcome(ERRORS, query.error).unknown && <UnknownRefusal />}
      <header className="page-header">
        <h1>{t("title")}</h1>
      </header>
      <dl className="fact-sheet">
        <CheckedRepository
          repository={repository}
          changeHref={SOLUTION_POSTING_PATH}
        />
      </dl>
      <SolutionForm
        purpose="post"
        action={POST_STANDALONE_SOLUTION_PATH}
        cancelHref={solutionListPath()}
        repositoryUrl={repositoryUrl(repository)}
        values={values}
        justFilledIn={justFilledIn}
        textMissing={isTextMissing(query)}
        draft={postingDraft(
          DRAFT_FORMS.newSolution(null, repositoryUrl(repository)),
          member,
        )}
        problem={{
          words: searchedWordsOf(query[SEARCH_FIELD]),
          picked,
          pickedIsGone: asked.picked !== null && picked === null,
          filledFrom,
          writing,
          typed: typedProblem,
          limit,
          duplicate,
          error: query.error,
        }}
        refusal={readOutcome(SOLUTION_FIELDS_ERRORS, query.error).copy}
        tag={refusedTagIn(query)}
      />
    </main>
  );
}

// The cap on Problems the Member is at, in words, or null when they may post one. A block, which
// closes this page, is not one.
async function problemLimit(): Promise<string | null> {
  const { refusal, wait } = await readPostingState();
  return refusal === null || refusal === "blocked"
    ? null
    : problemLimitInWords(refusal, wait);
}

// The Problem with the number, to pick or to offer, or null when there is no number or nobody can
// see the Problem by now. Its poster reads a Hidden one, which no Solution can be posted for.
async function visibleProblem(number: number | null): Promise<Problem | null> {
  const problem = number === null ? null : await readProblem(number);
  return problem === null || problem.hidden ? null : problem;
}
