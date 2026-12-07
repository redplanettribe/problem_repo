import createClient from "openapi-fetch";

import { apiInternalUrl } from "./api-internal-url";
import type { paths } from "./api-types";

// The only way the frontend calls the API: typed by `lib/api-types.ts`, which `just gen`
// generates from `backend/openapi.json`, so a contract change is a type error here.
export const api = createClient<paths>({ baseUrl: apiInternalUrl });
