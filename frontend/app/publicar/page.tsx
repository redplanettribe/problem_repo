import type { Metadata } from "next";
import { redirect } from "next/navigation";
import { getTranslations } from "next-intl/server";
import {
  FormRefused,
  POSTING_ERRORS,
} from "@/components/problem-form/form-refused";
import { PostingGuidance } from "@/components/problem-form/posting-guidance";
import { ProblemForm } from "@/components/problem-form/problem-form";
import { UnknownRefusal } from "@/components/unknown-refusal";
import { POST_PROBLEM_PATH, readPostingState } from "@/lib/api/problems";
import { currentMemberWithCurrentConsent } from "@/lib/consent";
import { DRAFT_FORMS, draftKey } from "@/lib/form-draft";
import { listPath } from "@/lib/list-address";
import { readOutcome } from "@/lib/outcome-code";
import { postedBeforeIn, refusedTagIn } from "@/lib/outcome-parameters";
import { PostingClosed } from "./_components/posting-closed";

// Where a person who is not logged in is sent: the login page, told to come back here once
// logged in. The API sends a logged-out post to the same address.
const LOG_IN_TO_POST = "/entrar?destino=publicar";

export async function generateMetadata(): Promise<Metadata> {
  const t = await getTranslations("PostingPage");
  return {
    title: t("title"),
    // A form behind a login, not content: the Problems it posts are the pages to find.
    robots: { index: false, follow: false },
  };
}

// The form a Member posts a Problem with: five numbered questions beside a column that says
// what a good Problem is and what happens next, which sits above the form on a phone (variant
// B of the prototype of #166). The page asks the API whether the Member may post before they
// write, and a block or a cap replaces the form with why; the check of the post stays the
// backstop, and a refusal comes back here as an outcome code in the query string.
export default async function PostingPage({
  searchParams,
}: PageProps<"/publicar">) {
  const member = await currentMemberWithCurrentConsent();
  if (!member) redirect(LOG_IN_TO_POST);
  const [state, query, t] = await Promise.all([
    readPostingState(),
    searchParams,
    getTranslations("PostingPage"),
  ]);
  const refusal = readOutcome(POSTING_ERRORS, query.error);
  const draft = {
    draftKey: draftKey(DRAFT_FORMS.newProblem, member),
    restore: true,
  };

  return (
    <main className="page posting-page">
      {refusal.unknown && <UnknownRefusal />}
      <header className="page-header">
        <h1>{t("title")}</h1>
        <p>{t("lead")}</p>
      </header>
      <div className="posting-columns">
        <div>
          {/* The API's answer of now, not a cap code the query string may carry from a post a
              while ago: the wait it gives is today's, and a cap that has passed shows the form,
              with the summary of the refused post either way. */}
          {state.refusal === null ? (
            <ProblemForm
              purpose="post"
              action={POST_PROBLEM_PATH}
              cancelHref={listPath()}
              draft={draft}
              refusal={refusal.copy}
              postedBefore={postedBeforeIn(query)}
              tag={refusedTagIn(query)}
            />
          ) : (
            <>
              {/* A post refused on its way here had a text; a page merely requested had
                  none. */}
              {refusal.copy !== null && (
                <FormRefused purpose="post" draftKey={draft.draftKey} />
              )}
              <PostingClosed refusal={state.refusal} wait={state.wait} />
            </>
          )}
        </div>
        <PostingGuidance username={member.username} />
      </div>
    </main>
  );
}
