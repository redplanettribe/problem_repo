import type { Metadata } from "next";
import { redirect } from "next/navigation";
import { getTranslations } from "next-intl/server";
import { CheckedRepository } from "@/components/checked-repository";
import { SolutionForm } from "@/components/solution-form";
import {
  addressingBlockPath,
  LOG_IN_TO_POST_SOLUTION,
  POST_STANDALONE_SOLUTION_PATH,
  readSolutionPostingState,
  readStandaloneProposal,
  repositoryIn,
  repositoryUrl,
  SOLUTION_POSTING_PATH,
  solutionPostingErrorPath,
} from "@/lib/api/solutions";
import { currentMemberWithCurrentConsent } from "@/lib/consent";
import { postNumberIn } from "@/lib/post-number";
import { searchedWordsOf } from "@/lib/search-address";
import { SEARCH_FIELD } from "@/lib/searched-words";
import { solutionListPath } from "@/lib/solution-list-address";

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
// here with what was typed in the query string, under the names of the fields. Whatever leaves
// nothing to do here leads elsewhere, as on a Problem's page: no check from the last hour or a Hidden Solution, to the first step, which
// says so; a Repository that became a Solution since, to its page; and a block or a posting cap,
// to the first step, which reads it from the API. Checks used up do not: the one made serves.
export default async function SolutionPostingFormPage({
  searchParams,
}: PageProps<"/publicar/solucion/formulario">) {
  const member = await currentMemberWithCurrentConsent();
  if (!member) redirect(LOG_IN_TO_POST_SOLUTION);
  const query = await searchParams;
  // A field missing or repeated opens empty.
  const typed = (field: string) => {
    const value = query[field];
    return typeof value === "string" ? value : "";
  };
  const [proposal, { posting }, t] = await Promise.all([
    readStandaloneProposal(repositoryIn(query)),
    readSolutionPostingState(),
    getTranslations("SolutionPostingFormPage"),
  ]);
  const { refusal, repository, solution } = proposal;
  if (refusal !== null || repository === null) {
    redirect(solutionPostingErrorPath(refusal ?? "repositorio-vencido"));
  }
  if (solution !== null) redirect(addressingBlockPath(solution));
  if (posting.refusal !== null) redirect(SOLUTION_POSTING_PATH);

  return (
    <main className="page">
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
        values={{
          name: typed("name"),
          description: typed("description"),
          whereToUse: typed("where_to_use"),
        }}
        search={{
          words: searchedWordsOf(query[SEARCH_FIELD]),
          picked: postNumberIn(typed("problem")),
        }}
        error={query.error}
      />
    </main>
  );
}
