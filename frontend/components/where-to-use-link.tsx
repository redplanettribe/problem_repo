import { getTranslations } from "next-intl/server";
import { OutsideLink } from "./outside-link";

// The host of Where to use it, which the API answers as `https://<host>` and what follows. Cut
// from the text, since `new URL` throws in some versions of Node on names the API takes, such as
// `xn--a.org`, and one Solution would then fail the whole page.
function hostOf(address: string): string {
  return address.replace(/^https:\/\/([^/?#]*).*$/, "$1");
}

/** "Úsala en <host>", the link to where a Solution is used, as the lists of Solutions show it. */
export async function WhereToUseLink({ whereToUse }: { whereToUse: string }) {
  const t = await getTranslations("Solution");
  return (
    <OutsideLink href={whereToUse}>
      {t("whereToUse", { host: hostOf(whereToUse) })}
    </OutsideLink>
  );
}
