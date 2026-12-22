import Link from "next/link";
import { getTranslations } from "next-intl/server";
import { currentMember } from "@/lib/api/members";
import { MemberMenu } from "./member-menu";
import { currentList, currentSearchedWords } from "@/lib/request-context";
import { listPath } from "@/lib/list-address";
import { solutionListPath } from "@/lib/solution-list-address";
import {
  SEARCHED_WORDS_MAX,
  SEARCH_FIELD,
  SEARCH_PATH,
} from "@/lib/searched-words";

// "Problemas" leads to the list of Problems and "Soluciones" to the list of Solutions; the link of
// the list being read is marked as the current page (spec #383), and neither on the home page. Then
// a search box: a GET form that works without JavaScript (ADR 0001), holding the words searched on
// /buscar, which takes the header's free room. Logged out, or with a Pending login, the header ends
// with the login page; logged in, with the Member menu. "Publicar un Problema" and "Publicar una
// Solución" are not in the row: the headers of both lists and the home page offer them to everyone,
// and the Member menu to a Member on every page. The site's name is not here: it is in every page's
// title and in the footer, where it leads home.
export async function SiteHeader() {
  const [member, searchedWords, list, t] = await Promise.all([
    currentMember(),
    currentSearchedWords(),
    currentList(),
    getTranslations("Header"),
  ]);
  // aria-current tells a screen reader which list is being read; the stylesheet draws it heavier
  // for everyone else.
  const current = (linked: typeof list) =>
    list === linked ? ("page" as const) : undefined;
  return (
    <header className="site-header">
      <Link href={listPath()} aria-current={current("problems")}>
        {t("problems")}
      </Link>
      <Link href={solutionListPath()} aria-current={current("solutions")}>
        {t("solutions")}
      </Link>
      <form
        className="site-header-search"
        method="get"
        action={SEARCH_PATH}
        role="search"
      >
        <label className="visually-hidden" htmlFor="site-header-search-words">
          {t("searchLabel")}
        </label>
        <input
          id="site-header-search-words"
          type="search"
          name={SEARCH_FIELD}
          defaultValue={searchedWords}
          maxLength={SEARCHED_WORDS_MAX}
          placeholder={t("searchPlaceholder")}
        />
        <button type="submit">{t("search")}</button>
      </form>
      {member ? (
        <MemberMenu member={member} />
      ) : (
        <Link className="site-header-end" href="/entrar">
          {t("logIn")}
        </Link>
      )}
    </header>
  );
}
