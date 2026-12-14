import type { Metadata } from "next";
import Link from "next/link";
import { notFound, redirect } from "next/navigation";
import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import {
  FormRefused,
  wasRefused,
} from "@/components/problem-form/form-refused";
import { PostingGuidance } from "@/components/problem-form/posting-guidance";
import { ProblemForm } from "@/components/problem-form/problem-form";
import {
  editFormPath,
  logInToProblemPath,
  problemPath,
  readPostingState,
  saveEditPath,
} from "@/lib/api/problems";
import { currentMemberWithCurrentConsent } from "@/lib/consent";
import { OPERATOR_EMAIL } from "@/lib/operator";
import { problemAt } from "@/lib/problem-address";

// The Problem an edit page is for, and the Member editing it: only the Member who posted it,
// and never once it is Hidden, so a Hidden one, and anyone else's, is the 404 page, as an
// address that leads nowhere. Nobody logged in is sent to log in and come back to the Problem,
// whose page then shows "Editar" if it is theirs; a Problem nobody may see is the 404 page
// before that, so the login page says nothing about it.
async function editableAt(segment: string) {
  const [problem, member] = await Promise.all([
    problemAt(segment, editFormPath),
    currentMemberWithCurrentConsent(),
  ]);
  if (!member) redirect(logInToProblemPath(problem.number));
  if (!problem.postedByMe || problem.hidden) notFound();
  return { problem, member };
}

export async function generateMetadata({
  params,
}: PageProps<"/problemas/[address]/editar">): Promise<Metadata> {
  const { address } = await params;
  const [, t] = await Promise.all([
    editableAt(address),
    getTranslations("EditPage"),
  ]);
  return {
    title: t("title"),
    // A form behind a login, not content: the Problem's own page is the one to find.
    robots: { index: false, follow: false },
  };
}

// The edit page of a Problem, at its address followed by /editar, which answers 308 and 404 by
// the same rules as the Problem's page: the posting form's five questions filled with the
// Problem as stored, beside the posting form's guidance column. As /publicar does, the page asks
// the API whether the Member may write before they do, and a block replaces the form with why;
// the check of the edit stays the backstop, and a refusal comes back here as an outcome code in
// the query string, over the text as stored, since no draft is kept (ADR 0019). An edit fills no
// posting cap, so a cap in the posting state leaves the form here.
export default async function EditPage({
  params,
  searchParams,
}: PageProps<"/problemas/[address]/editar">) {
  const { address } = await params;
  // Who may see the page first: the posting state answers only a logged-in Member, so read in
  // parallel it would fail for nobody before the page could send them to log in.
  const { problem, member } = await editableAt(address);
  const [state, query, t] = await Promise.all([
    readPostingState(),
    searchParams,
    getTranslations("EditPage"),
  ]);
  const blocked = state.refusal === "blocked";

  return (
    <main className="page posting-page">
      <header className="page-header">
        <h1>{t("title")}</h1>
      </header>
      <div className="posting-columns">
        <div>
          {blocked ? (
            <>
              {/* An edit refused on its way here may have lost a text; a page merely
                  requested had none. */}
              {wasRefused("edit", query.error) && (
                <FormRefused purpose="edit" />
              )}
              <div className="posting-summary" role="status">
                <p>
                  {t.rich("blocked", {
                    email: OPERATOR_EMAIL,
                    contact: (chunks: ReactNode) => (
                      <a href={`mailto:${OPERATOR_EMAIL}`}>{chunks}</a>
                    ),
                  })}
                </p>
                <p>
                  <Link href={problemPath(problem)}>{t("back")}</Link>
                </p>
              </div>
            </>
          ) : (
            <ProblemForm
              purpose="edit"
              action={saveEditPath(problem.number)}
              cancelHref={problemPath(problem)}
              values={{
                title: problem.title,
                description: problem.description,
                place: problem.place ?? "",
                // None ticked for a Problem posted before Categories existed: its edit asks for
                // one rather than guess.
                categories: problem.categories.map((category) => category.slug),
                tags: problem.tags.join(", "),
              }}
              error={query.error}
              number={query.numero}
              tag={query.etiqueta}
            />
          )}
        </div>
        <PostingGuidance username={member.username} />
      </div>
    </main>
  );
}
