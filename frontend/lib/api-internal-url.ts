// Where server-side code reaches the Rust API. In the production container Rust listens on
// 127.0.0.1:8081 (ADR 0003); compose points it at the `backend` service instead. Kept apart
// from the client so next.config.ts can read it without loading openapi-fetch.
export const apiInternalUrl =
  process.env.API_INTERNAL_URL ?? "http://127.0.0.1:8081";
