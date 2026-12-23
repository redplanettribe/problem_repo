import type { Metadata } from "next";
import Link from "next/link";
import { notFound, redirect } from "next/navigation";
import { getTranslations } from "next-intl/server";
import { cache } from "react";
import { CheckedRepository } from "@/components/checked-repository";
import { PROPOSAL_ERRORS, SolutionForm } from "@/components/solution-form";
import { UnknownRefusal } from "@/components/unknown-refusal";
import { type Problem, problemPath } from "@/lib/api/problems";
import {
  logInToProposePath,
  postSolutionPath,
  type ProposedSolution,
  proposalPath,
  proposingBlockPath,
  readProblemSolutions,
  readProposal,
  repositoryIn,
  type Repository,
  repositoryUrl,
} from "@/lib/api/solutions";
import type { CurrentMember } from "@/lib/api/members";
import { currentMemberWithCurrentConsent } from "@/lib/consent";
import { DRAFT_FORMS, draftKey } from "@/lib/form-draft";
import { readOutcome } from "@/lib/outcome-code";
import { refusedTagIn } from "@/lib/outcome-parameters";
import { problemAt } from "@/lib/problem-address";
import {
  backInTheForm,
  filingValues,
  isTextMissing,
  textCameBack,
  typedSolutionIn,
} from "@/lib/solution-form-values";
import { ExistingSolution } from "./_components/existing-solution";

type Step = {
  member: CurrentMember;
  problem: Problem;
  repository: Repository;
  solution: ProposedSolution | null;
};

// What the second step is about, read once per request for the metadata and the page: the
// Problem, the Repository as its host described it to this Member in the first step, and the
// Solution it already is, if it is one. No host is asked here.
//
// A Problem nobody can see, a Hidden one to its poster too, is the 404 page, and nobody logged in
// is sent to log in and come back to the block. Whatever leaves nothing to do here leads back to
// the block, which says why: no check from the last hour, a Solution that is Hidden or already
// addresses the Problem, and a block or the limits when they refuse both a post and a
// confirmation. One limit alone is the first step's to refuse, as the API does not name it here;
// reached since, it refuses what this step sends. Checks used up refuse neither, since this step
// needs the one already made. All of it is thrown before anything renders.
const stepAt = cache(
  async (segment: string, repository: string): Promise<Step> => {
    const [problem, member] = await Promise.all([
      problemAt(segment, (current) => proposalPath(current, repository)),
      currentMemberWithCurrentConsent(),
    ]);
    if (problem.hidden) notFound();
    if (!member) redirect(logInToProposePath(problem.number));
    const [proposal, problemSolutions] = await Promise.all([
      readProposal(problem.number, repository),
      readProblemSolutions(problem.number),
    ]);
    // Hidden or Removed since it was read a moment ago.
    if (!proposal || !problemSolutions) notFound();
    const { refusal, solution } = proposal;
    if (refusal !== null || proposal.repository === null) {
      redirect(
        proposingBlockPath(problem, {
          error: refusal ?? "repositorio-vencido",
          ...(solution && { solution: solution.number }),
        }),
      );
    }
    const closed = problemSolutions.proposing?.refusal ?? null;
    if (closed !== null && closed !== "checksUsedUp") {
      redirect(proposingBlockPath(problem));
    }
    return { member, problem, repository: proposal.repository, solution };
  },
);

export async function generateMetadata({
  params,
  searchParams,
}: PageProps<"/problemas/[address]/proponer">): Promise<Metadata> {
  const [{ address }, query] = await Promise.all([params, searchParams]);
  const [, t] = await Promise.all([
    stepAt(address, repositoryIn(query)),
    getTranslations("ProposalPage"),
  ]);
  return {
    title: t("title"),
    // A form behind a login, not content: the Problem's own page is the one to find.
    robots: { index: false, follow: false },
  };
}

// The second step of proposing a Solution, at the Problem's address followed by /proponer, which
// answers 308 and 404 by the same rules as the Problem's page: a sheet of what the first step
// found, then the form that posts the Solution, its Categories and Tags those of the Problem until
// the Member changes them, or, for a Repository that is one already, the
// confirmation that it addresses this Problem too.
export default async function ProposalPage({
  params,
  searchParams,
}: PageProps<"/problemas/[address]/proponer">) {
  const [{ address }, query] = await Promise.all([params, searchParams]);
  const [{ member, problem, repository, solution }, t] = await Promise.all([
    stepAt(address, repositoryIn(query)),
    getTranslations("ProposalPage"),
  ]);
  const typed = typedSolutionIn(query);
  const refusal = readOutcome(PROPOSAL_ERRORS, query.error);

  return (
    <main className="page">
      {refusal.unknown && <UnknownRefusal />}
      <p className="back-link">
        <Link href={problemPath(problem)}>{t("back")}</Link>
      </p>
      <header className="page-header">
        <h1>{t("title")}</h1>
      </header>
      <dl className="fact-sheet">
        <dt>{t("problem")}</dt>
        <dd>{problem.title}</dd>
        <CheckedRepository
          repository={repository}
          changeHref={proposingBlockPath(problem)}
        />
      </dl>
      {solution === null ? (
        <SolutionForm
          purpose="post"
          action={postSolutionPath(problem.number)}
          cancelHref={problemPath(problem)}
          repositoryUrl={repositoryUrl(repository)}
          values={backInTheForm(typed, {
            name: "",
            description: "",
            whereToUse: "",
            ...filingValues(problem),
          })}
          justFilledIn={
            !textCameBack(typed) &&
            typed.categories.length === 0 &&
            problem.categories.length > 0
          }
          textMissing={isTextMissing(query)}
          draft={{
            draftKey: draftKey(
              DRAFT_FORMS.newSolution(
                problem.number,
                repositoryUrl(repository),
              ),
              member,
            ),
            restore: true,
          }}
          refusal={refusal.copy}
          tag={refusedTagIn(query)}
        />
      ) : (
        <ExistingSolution problem={problem} solution={solution} />
      )}
    </main>
  );
}
