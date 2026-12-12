import Link from "next/link";
import { getTranslations } from "next-intl/server";
import { LOG_OUT_PATH, currentMember } from "@/lib/api/members";

// The site's name leads home and "Publicar un Problema" to the form from every page, logged in
// or not: logged out, /publicar itself sends the person to log in first. Logged out, the header
// then leads to the login page; logged in, it shows who the Member is, leads to their private
// profile page and lets them log out.
export async function SiteHeader() {
  const [member, t] = await Promise.all([currentMember(), getTranslations()]);
  return (
    <header className="site-header">
      <Link className="site-name" href="/">
        {t("Metadata.siteName")}
      </Link>
      <Link className="site-header-post" href="/publicar">
        {t("Header.post")}
      </Link>
      {member ? (
        <>
          <Link href="/perfil">{member.username}</Link>
          {/* A plain form the browser itself posts to the Rust API, which clears the cookie and
              answers 303 to the home page; it works without JavaScript (ADR 0011). */}
          <form method="post" action={LOG_OUT_PATH}>
            <button type="submit">{t("Header.logOut")}</button>
          </form>
        </>
      ) : (
        <Link href="/entrar">{t("Header.logIn")}</Link>
      )}
    </header>
  );
}
