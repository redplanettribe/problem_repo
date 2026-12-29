import type { Metadata } from "next";
import { notFound, redirect } from "next/navigation";
import { getTranslations } from "next-intl/server";
import { RemovalConfirmation } from "@/components/removal-confirmation";
import { currentMember } from "@/lib/api/members";
import {
  confirmSolutionRemovalPath,
  logInToSolutionPath,
  solutionPath,
  solutionRemovalFormPath,
} from "@/lib/api/solutions";
import { commentsGoingWith } from "@/lib/comment-thread";
import { solutionAt } from "@/lib/solution-address";

// The Solution a confirmation page is for, by the rules of a Problem's: only the Member who
// posted it may open it, Hidden or not, Blocked or not, and on an older consent too, since
// erasing never depends on consenting to more. Anyone else's is the 404 page, and nobody logged
// in is sent to log in and come back to the Solution.
async function removableAt(segment: string) {
  const [solution, member] = await Promise.all([
    solutionAt(segment, solutionRemovalFormPath),
    currentMember(),
  ]);
  if (!member) redirect(logInToSolutionPath(solution.number));
  if (!solution.postedByMe) notFound();
  return solution;
}

export async function generateMetadata({
  params,
}: PageProps<"/soluciones/[address]/eliminar">): Promise<Metadata> {
  const { address } = await params;
  const [solution, t] = await Promise.all([
    removableAt(address),
    getTranslations("RemovalPage"),
  ]);
  return {
    title: t("title", { title: solution.name }),
    // A confirmation behind a login, not content: the Solution's own page is the one to find.
    robots: { index: false, follow: false },
  };
}

// The confirmation page of removing a Solution, at its address followed by /eliminar, which
// answers 308 and 404 by the same rules as the Solution's page. It says how many Votes go
// with the Solution, how many visible Problems it addresses, which lose it from their pages, and
// how many Comments go, as a Problem's does.
export default async function SolutionRemovalPage({
  params,
}: PageProps<"/soluciones/[address]/eliminar">) {
  const { address } = await params;
  const [solution, t] = await Promise.all([
    removableAt(address),
    getTranslations("RemovalPage"),
  ]);
  const comments = await commentsGoingWith({
    kind: "solution",
    number: solution.number,
  });

  return (
    <RemovalConfirmation
      heading={solution.name}
      question={t("solutionQuestion", {
        votes: solution.votes,
        problems: solution.problemCount,
        comments,
      })}
      action={confirmSolutionRemovalPath(solution.number)}
      cancelHref={solutionPath(solution)}
    />
  );
}
