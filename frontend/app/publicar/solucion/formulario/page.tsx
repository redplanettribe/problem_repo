import type { Metadata } from "next";
import { redirect } from "next/navigation";
import { getTranslations } from "next-intl/server";
import { CheckedRepository } from "@/components/checked-repository";
import {
  addressingBlockPath,
  LOG_IN_TO_POST_SOLUTION,
  readSolutionPostingState,
  readStandaloneProposal,
  repositoryIn,
  SOLUTION_POSTING_PATH,
  solutionPostingErrorPath,
} from "@/lib/api/solutions";
import { currentMemberWithCurrentConsent } from "@/lib/consent";

export async function generateMetadata(): Promise<Metadata> {
  const t = await getTranslations("SolutionPostingFormPage");
  return {
    title: t("title"),
    // Behind a login, not content, as the first step is.
    robots: { index: false, follow: false },
  };
}

// The second step of posting a Solution that starts from its Repository, at
// ?repositorio=<address>: a sheet of what the first step found, with no host asked here. The form
// under it is the next ticket's (#411). Whatever leaves nothing to do here leads elsewhere, as on
// a Problem's page: no check from the last hour or a Hidden Solution, to the first step, which
// says so; a Repository that became a Solution since, to its page; and a block or a posting cap,
// to the first step, which reads it from the API. Checks used up do not: the one made serves.
export default async function SolutionPostingFormPage({
  searchParams,
}: PageProps<"/publicar/solucion/formulario">) {
  const member = await currentMemberWithCurrentConsent();
  if (!member) redirect(LOG_IN_TO_POST_SOLUTION);
  const [proposal, { posting }, t] = await Promise.all([
    readStandaloneProposal(repositoryIn(await searchParams)),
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
    </main>
  );
}
