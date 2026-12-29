import type { Metadata } from "next";
import { notFound, redirect } from "next/navigation";
import { getTranslations } from "next-intl/server";
import { RemovalConfirmation } from "@/components/removal-confirmation";
import { currentMember } from "@/lib/api/members";
import {
  confirmRemovalPath,
  logInToProblemPath,
  problemPath,
  removalFormPath,
} from "@/lib/api/problems";
import { commentsGoingWith } from "@/lib/comment-thread";
import { problemAt } from "@/lib/problem-address";

// The Problem a confirmation page is for: only the Member who posted it may open it, Hidden or
// not and Blocked or not, since removing only takes content off the site (ADR 0020). Anyone
// else's is the 404 page, as an address that leads nowhere. Nobody logged in is sent to log in
// and come back to the Problem, whose page then shows "Eliminar" if it is theirs; a Problem
// nobody may see is the 404 page before that, so the login page says nothing about it.
//
// The Member is read without asking for consent to the Privacy notice in force, as the leave
// confirmation is: the API removes for a Member on an older consent too, so erasing never
// depends on consenting to more.
async function removableAt(segment: string) {
  const [problem, member] = await Promise.all([
    problemAt(segment, removalFormPath),
    currentMember(),
  ]);
  if (!member) redirect(logInToProblemPath(problem.number));
  if (!problem.postedByMe) notFound();
  return problem;
}

export async function generateMetadata({
  params,
}: PageProps<"/problemas/[address]/eliminar">): Promise<Metadata> {
  const { address } = await params;
  const [problem, t] = await Promise.all([
    removableAt(address),
    getTranslations("RemovalPage"),
  ]);
  return {
    title: t("title", { title: problem.title }),
    // A confirmation behind a login, not content: the Problem's own page is the one to find.
    robots: { index: false, follow: false },
  };
}

// The confirmation page of removing a Problem, at its address followed by /eliminar, which
// answers 308 and 404 by the same rules as the Problem's page. It says how many Votes go with the
// Problem, how many Solutions were proposed for it, which stay on the site, and how many Comments
// go, since most are other Members' words.
export default async function RemovalPage({
  params,
}: PageProps<"/problemas/[address]/eliminar">) {
  const { address } = await params;
  const [problem, t] = await Promise.all([
    removableAt(address),
    getTranslations("RemovalPage"),
  ]);
  const comments = await commentsGoingWith({
    kind: "problem",
    number: problem.number,
  });

  return (
    <RemovalConfirmation
      heading={problem.title}
      question={t("problemQuestion", {
        votes: problem.votes,
        solutions: problem.solutionCount,
        comments,
      })}
      action={confirmRemovalPath(problem.number)}
      cancelHref={problemPath(problem)}
    />
  );
}
