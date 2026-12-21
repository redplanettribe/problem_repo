import Link from "next/link";
import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { Avatar } from "@/components/avatar";
import { type PublicPage, publicPagePath } from "@/lib/api/problems";
import { publicPageSolutionsPath } from "@/lib/api/solutions";

// What the two lists of a Member's Public page share: their Avatar as a small circle at the left
// of their Username as they typed it, or nothing in its place without one, how many Problems and
// Solutions they posted, each count a link to its list, and the sentence in place of an empty
// list. Nothing else about them: no Votes they cast, no join date, no mark of a block.
//
// To its own Member, and only to them, the API also lists and counts their Hidden posts, and the
// page opens with a notice that this is what others see. `anyHidden` speaks of the list shown,
// whose cards are the ones the notice's second line explains.
export async function PublicPageFrame({
  shown,
  publicPage,
  problemCount,
  solutionCount,
  children,
}: {
  shown: "problems" | "solutions";
  publicPage: Pick<
    PublicPage,
    "username" | "usernameFolded" | "avatarKey" | "isMe" | "anyHidden"
  >;
  problemCount: number;
  solutionCount: number;
  children: ReactNode;
}) {
  const t = await getTranslations("PublicPage");
  const { username, usernameFolded, avatarKey, isMe, anyHidden } = publicPage;
  const isEmpty = (shown === "problems" ? problemCount : solutionCount) === 0;
  const emptySentence = problemCount + solutionCount === 0 ? "nothing" : shown;
  return (
    <main className="page">
      {isMe && (
        <div className="form-status public-page-own">
          <p>
            {t.rich("own", {
              profile: (chunks: ReactNode) => (
                <Link href="/perfil">{chunks}</Link>
              ),
            })}
          </p>
          {anyHidden && <p>{t("ownHidden")}</p>}
        </div>
      )}
      <header className="page-header public-page-head">
        {avatarKey && <Avatar avatarKey={avatarKey} username={username} />}
        <h1>{username}</h1>
      </header>
      <p className="list-counts">
        <Link
          href={publicPagePath(usernameFolded)}
          aria-current={shown === "problems" ? "page" : undefined}
        >
          {t("problems", { count: problemCount })}
        </Link>
        {" · "}
        <Link
          href={publicPageSolutionsPath(usernameFolded)}
          aria-current={shown === "solutions" ? "page" : undefined}
        >
          {t("solutions", { count: solutionCount })}
        </Link>
      </p>
      {isEmpty ? (
        <div className="public-page-empty">
          <p>{t(`${isMe ? "emptyOwn" : "empty"}.${emptySentence}`)}</p>
          {/* Only under the Problems: posting a Solution is offered by the lists, the Member menu
              and a Problem's page. */}
          {isMe && shown === "problems" && (
            <p>
              <Link href="/publicar">{t("post")}</Link>
            </p>
          )}
        </div>
      ) : (
        children
      )}
    </main>
  );
}
