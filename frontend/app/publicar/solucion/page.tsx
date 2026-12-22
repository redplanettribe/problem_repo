import type { Metadata } from "next";
import Link from "next/link";
import { redirect } from "next/navigation";
import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import {
  PostingBlocked,
  solutionLimitInWords,
} from "@/components/posting-limits";
import {
  RepositoryForm,
  RepositoryRefused,
  repositoryRefusalIn,
} from "@/components/repository-form";
import {
  CHECK_STANDALONE_REPOSITORY_PATH,
  LOG_IN_TO_POST_SOLUTION,
  readSolutionPostingState,
  type SolutionPostingState,
} from "@/lib/api/solutions";
import { currentMemberWithCurrentConsent } from "@/lib/consent";
import { solutionListPath } from "@/lib/solution-list-address";

export async function generateMetadata(): Promise<Metadata> {
  const t = await getTranslations("SolutionPostingPage");
  return {
    title: t("title"),
    // A form behind a login, not content: the Solutions it posts are the pages to find.
    robots: { index: false, follow: false },
  };
}

const HEADING_ID = "repositorio-titulo";

// Where posting a Solution starts when it starts from no Problem's page (spec #402): the address
// of its Repository, posted to the API, which answers 303 to the form, to the page of the Solution
// the Repository already is, or back here with why not. A block or a limit takes the place of the
// field, by the API's answer of now and not by a code the query string may carry from a while ago.
export default async function SolutionPostingPage({
  searchParams,
}: PageProps<"/publicar/solucion">) {
  const member = await currentMemberWithCurrentConsent();
  if (!member) redirect(LOG_IN_TO_POST_SOLUTION);
  const [state, query, t] = await Promise.all([
    readSolutionPostingState(),
    searchParams,
    getTranslations("SolutionPostingPage"),
  ]);
  const [closed, refused] = await Promise.all([
    whyClosed(state),
    repositoryRefusalIn(query.error),
  ]);

  return (
    <main className="page">
      <header className="page-header">
        <h1>{t("title")}</h1>
        <p>{t("lead")}</p>
      </header>
      {closed === null ? (
        <section className="proposing" aria-labelledby={HEADING_ID}>
          <h2 id={HEADING_ID}>{t("repository")}</h2>
          <RepositoryForm
            action={CHECK_STANDALONE_REPOSITORY_PATH}
            labelledBy={HEADING_ID}
            refused={refused}
          />
        </section>
      ) : (
        <div className="posting-summary" role="status">
          {/* The last check of the day may itself have been refused, which its Member still reads. */}
          {refused !== null && <RepositoryRefused>{refused}</RepositoryRefused>}
          <p>{closed}</p>
          <p>
            <Link href={solutionListPath()}>{t("toList")}</Link>
          </p>
        </div>
      )}
    </main>
  );
}

// Why the Member may give no address now, or null when they may: the block, a posting cap, which
// closes the form too, or the day's checks used up, which close this step alone.
async function whyClosed({
  posting,
  checksWait,
}: SolutionPostingState): Promise<ReactNode> {
  if (posting.refusal === "blocked") return <PostingBlocked />;
  if (posting.refusal !== null) {
    return solutionLimitInWords(posting.refusal, posting.wait);
  }
  return checksWait === null
    ? null
    : solutionLimitInWords("checksUsedUp", checksWait);
}
