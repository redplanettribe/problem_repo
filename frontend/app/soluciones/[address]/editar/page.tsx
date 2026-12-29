import type { Metadata } from "next";
import { notFound, redirect } from "next/navigation";
import { getTranslations } from "next-intl/server";
import { EditingBlocked } from "@/components/editing-blocked";
import { FormRefused, formCopy } from "@/components/problem-form/form-refused";
import { SOLUTION_EDIT_ERRORS, SolutionForm } from "@/components/solution-form";
import { UnknownRefusal } from "@/components/unknown-refusal";
import { readPostingState } from "@/lib/api/problems";
import {
  logInToSolutionPath,
  repositoryAddress,
  saveSolutionEditPath,
  solutionEditFormPath,
  solutionPath,
} from "@/lib/api/solutions";
import { currentMemberWithCurrentConsent } from "@/lib/consent";
import { DRAFT_FORMS, editingDraft } from "@/lib/form-draft";
import { readOutcome } from "@/lib/outcome-code";
import { refusedTagIn } from "@/lib/outcome-parameters";
import { solutionAt } from "@/lib/solution-address";
import {
  backInTheForm,
  filingValues,
  textCameBack,
  typedSolutionIn,
} from "@/lib/solution-form-values";
import { isTextMissing } from "@/lib/typed-in-query";

// The Solution an edit page is for, by the rules of a Problem's: only the Member who posted it,
// and never once it is Hidden, so a Hidden one, and anyone else's, is the 404 page. Nobody logged
// in is sent to log in and come back to the Solution, whose page then shows "Editar" if it is
// theirs.
async function editableAt(segment: string) {
  const [solution, member] = await Promise.all([
    solutionAt(segment, solutionEditFormPath),
    currentMemberWithCurrentConsent(),
  ]);
  if (!member) redirect(logInToSolutionPath(solution.number));
  if (!solution.postedByMe || solution.hidden) notFound();
  return { solution, member };
}

export async function generateMetadata({
  params,
}: PageProps<"/soluciones/[address]/editar">): Promise<Metadata> {
  const { address } = await params;
  const [, t] = await Promise.all([
    editableAt(address),
    getTranslations("SolutionEditPage"),
  ]);
  return {
    title: t("title"),
    // A form behind a login, not content: the Solution's own page is the one to find.
    robots: { index: false, follow: false },
  };
}

// The edit page of a Solution, at its address followed by /editar, which answers 308 and 404 by
// the same rules as the Solution's page: the Repository as text, since it never changes, and the
// form of the second step of proposing filled with the Solution as stored. A block replaces the
// form with why, and a refusal comes back here as an outcome code in the query string with what
// was typed, but a text too long to travel, or over the text as stored when none came back; the
// browser then fills it in from the draft it kept, as on a Problem's edit page.
export default async function SolutionEditPage({
  params,
  searchParams,
}: PageProps<"/soluciones/[address]/editar">) {
  const { address } = await params;
  // Who may see the page first: the posting state answers only a logged-in Member.
  const { solution, member } = await editableAt(address);
  const [state, query, t, copy] = await Promise.all([
    // Of posting a Problem, but a block is of the Member and not of a kind of post. An edit fills
    // no posting cap, so a cap in it leaves the form here.
    readPostingState(),
    searchParams,
    getTranslations("SolutionEditPage"),
    formCopy("edit"),
  ]);
  const typed = typedSolutionIn(query);
  const { copy: refusal, unknown } = readOutcome(
    SOLUTION_EDIT_ERRORS,
    query.error,
  );
  // A block has a line of the summary alone; every other code is about a field.
  const [summaryLine, fieldRefusal] =
    typeof refusal === "string" ? [copy[refusal], null] : [undefined, refusal];
  const page = solutionPath(solution);
  const textMissing = isTextMissing(query);
  const draft = editingDraft(
    DRAFT_FORMS.solutionEdit(solution.number),
    member,
    query.error,
  );
  const typedBelow = textMissing ? "typed-in-part" : "typed";

  return (
    <main className="page">
      {unknown && <UnknownRefusal />}
      <header className="page-header">
        <h1>{t("title")}</h1>
      </header>
      {state.refusal === "blocked" ? (
        <EditingBlocked
          refused={refusal !== null}
          draftKey={draft.draftKey}
          back={{ href: page, label: t("back") }}
        />
      ) : (
        <>
          {/* Which rule a field breaks is said under the field. */}
          {refusal !== null && (
            <FormRefused
              purpose="edit"
              draftKey={draft.draftKey}
              reason={summaryLine}
              formBelow={textCameBack(typed) ? typedBelow : "stored"}
            />
          )}
          <dl className="fact-sheet">
            <dt>{t("repository")}</dt>
            <dd>
              <span className="repository-link">
                {repositoryAddress(solution.repository)}
              </span>
              <p className="form-hint">{t("repositoryFixed")}</p>
            </dd>
          </dl>
          <SolutionForm
            purpose="edit"
            action={saveSolutionEditPath(solution.number)}
            cancelHref={page}
            values={backInTheForm(typed, {
              name: solution.name,
              description: solution.description,
              whereToUse: solution.whereToUse ?? "",
              // None ticked for one posted with no Category, as a rollback's are: its edit asks for one.
              ...filingValues(solution),
            })}
            // The summary above says it for a refusal the page knows.
            textMissing={unknown && textMissing}
            draft={draft}
            refusal={fieldRefusal}
            tag={refusedTagIn(query)}
          />
        </>
      )}
    </main>
  );
}
