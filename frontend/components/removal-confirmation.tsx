import Link from "next/link";
import { getTranslations } from "next-intl/server";

/**
 * The confirmation of removing a Problem or a Solution: its title or name, the `question` that
 * says what goes with it and that removing cannot be undone, so a stray click removes nothing,
 * and the way back to its page. Opening it changes nothing; "Sí, eliminar" does.
 */
export async function RemovalConfirmation({
  heading,
  question,
  action,
  cancelHref,
}: {
  heading: string;
  question: string;
  action: string;
  cancelHref: string;
}) {
  const t = await getTranslations("RemovalPage");
  return (
    <main className="page">
      <header className="page-header">
        <h1>{heading}</h1>
        <p>{question}</p>
      </header>
      {/* A plain form the browser itself posts to the Rust API, which erases the post and answers
          303 to the home page; it works without JavaScript. A second press answers the same. */}
      <form className="form" method="post" action={action}>
        <button type="submit">{t("confirm")}</button>
      </form>
      <div className="form-links">
        <Link href={cancelHref}>{t("cancel")}</Link>
      </div>
    </main>
  );
}
