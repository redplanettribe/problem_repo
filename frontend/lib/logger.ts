import { format } from "node:util";
import pino, { type LoggerOptions } from "pino";
import pinoPretty from "pino-pretty";

// The frontend's logger (observability decision #29). With LOG_FORMAT=json, the default as in
// production, every line is one flat JSON object with the same top-level keys as the Rust
// API's: `timestamp`, `level`, `service`, `message` and, inside a request, `request_id`.
// LOG_FORMAT=pretty prints readable lines for local development. pino stays external to the
// bundle (it is on Next's serverExternalPackages list).

type LogFormat = "json" | "pretty";

function logFormat(): LogFormat {
  const value = process.env.LOG_FORMAT || "json";
  if (value !== "json" && value !== "pretty") {
    throw new Error(
      `LOG_FORMAT must be \`json\` or \`pretty\`, not \`${value}\``,
    );
  }
  return value;
}

const options: LoggerOptions = {
  level: "info",
  messageKey: "message",
  // Replaces pino's default pid and hostname.
  base: { service: "frontend" },
  serializers: { error: pino.stdSerializers.err },
};

const pretty = logFormat() === "pretty";

export const logger = pretty
  ? pino(options, pinoPretty({ messageKey: "message", singleLine: true }))
  : pino({
      ...options,
      timestamp: () => `,"timestamp":"${new Date().toISOString()}"`,
      // `info` rather than pino's numeric 30, as Rust writes it.
      formatters: { level: (label) => ({ level: label }) },
    });

// In JSON, what Next.js and libraries print through `console` (startup lines, Next's own copy of
// an uncaught error) becomes a JSON line too, so no line of the process is plain text. It has no
// request id; the "uncaught server error" line from onRequestError has it.
export function routeConsoleToLogger() {
  if (pretty) return;
  const route =
    (level: "debug" | "info" | "warn" | "error") =>
    (...args: unknown[]) =>
      logger[level](format(...args));
  console.debug = route("debug");
  console.log = route("info");
  console.info = route("info");
  console.warn = route("warn");
  console.error = route("error");
}
