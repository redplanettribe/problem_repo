import type { Metadata } from "next";
import Link from "next/link";
import { redirect } from "next/navigation";
import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { ClearDraftsOnSubmit } from "@/components/form-draft/clear-drafts";
import { ownCommentsPath } from "@/lib/api/comments";
import { LEAVE_THE_SITE_PATH, currentMember } from "@/lib/api/members";
import { countOwnProblems, publicPagePath } from "@/lib/api/problems";
import { publicPageSolutionsPath } from "@/lib/api/solutions";
import { RECONSENT_PAGE } from "@/lib/consent";

export async function generateMetadata(): Promise<Metadata> {
  const t = await getTranslations("LeavePage");
  return {
    title: t("title"),
    // Private to the Member it speaks to.
    robots: { index: false, follow: false },
  };
}

// What leaving does, in the order the page says it.
const CONSEQUENCES = [
  "erased",
  "avatar",
  "sessions",
  "username",
  "posts",
  "comments",
  "comingBack",
] as const;

export default async function LeavePage() {
  const member = await currentMember();
  if (!member) redirect("/entrar");
  const [t, problemsPosted] = await Promise.all([
    getTranslations("LeavePage"),
    countOwnProblems(member.usernameFolded),
  ]);
  // A Member whose consent is to an older Privacy notice can only be here because they do not
  // accept the one in force: every other page sends them to the re-consent page, whose "No
  // acepto" leads here. So the API's answer chooses this copy, not the URL.
  const declinedTheNotice = !member.consentIsCurrent;

  // Once gone, nobody but a maintainer can remove what they posted or wrote, so a Member with something
  // still on the site, Hidden or not, is told so and how much, with links to where they can remove it
  // first (spec #249). One who wrote no Comment reads nothing of them.
  const inWords = (consequence: (typeof CONSEQUENCES)[number]): ReactNode => {
    if (consequence === "comments") {
      if (member.commentCount === 0) return null;
      return t.rich("consequences.commentsToRemove", {
        comments: member.commentCount,
        toComments: (chunks: ReactNode) => (
          <Link href={ownCommentsPath()}>{chunks}</Link>
        ),
      });
    }
    if (consequence === "posts" && problemsPosted + member.solutionCount > 0) {
      return t.rich("consequences.postsToRemove", {
        problems: problemsPosted,
        solutions: member.solutionCount,
        toProblems: (chunks: ReactNode) => (
          <Link href={publicPagePath(member.usernameFolded)}>{chunks}</Link>
        ),
        toSolutions: (chunks: ReactNode) => (
          <Link href={publicPageSolutionsPath(member.usernameFolded)}>
            {chunks}
          </Link>
        ),
      });
    }
    return t(`consequences.${consequence}`, { username: member.username });
  };

  return (
    <main className="page">
      <header className="page-header">
        <h1>{t("title")}</h1>
        {declinedTheNotice && <p>{t("declined")}</p>}
        <p>{t("lead")}</p>
      </header>
      <ul className="consequences">
        {CONSEQUENCES.map((consequence) => {
          const said = inWords(consequence);
          return said && <li key={consequence}>{said}</li>;
        })}
      </ul>
      {/* A plain form the browser itself posts to the Rust API, which erases the Member, clears
          the cookies and answers 303 to the home page; it works without JavaScript. Opening this
          page changes nothing, and no Login code is asked for: this page is the confirmation
          (ADR 0017). */}
      <form className="form" method="post" action={LEAVE_THE_SITE_PATH}>
        <ClearDraftsOnSubmit />
        {/* Unticked: the Comments stay by default, so that conversations keep their sense (ADR 0017). */}
        {member.commentCount > 0 && (
          <label className="form-check">
            <input type="checkbox" name="remove_comments" />
            <span>{t("removeComments")}</span>
          </label>
        )}
        <button type="submit">{t("confirm")}</button>
      </form>
      <div className="form-links">
        {declinedTheNotice ? (
          <Link href={RECONSENT_PAGE}>{t("back")}</Link>
        ) : (
          <Link href="/perfil">{t("stay")}</Link>
        )}
      </div>
    </main>
  );
}
