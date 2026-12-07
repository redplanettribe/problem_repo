import { getRequestConfig } from "next-intl/server";
import { locale, timeZone } from "./locale";
import { messages } from "./messages";

// next-intl's per-request configuration, found through the plugin in next.config.ts.
export default getRequestConfig(async () => ({ locale, timeZone, messages }));
