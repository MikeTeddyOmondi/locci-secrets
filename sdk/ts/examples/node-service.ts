/**
 * node-service.ts — how to use Locci Secrets in a real Node.js service
 *
 * Call injectToEnv() at the very top of your entry point, before any
 * other imports that might read process.env. Everything downstream
 * sees secrets as normal environment variables — no dotenv needed.
 *
 * Run:
 *   LOCCI_SECRETS_TOKEN=lsk_... \
 *   LOCCI_SECRETS_SERVER_URL=http://localhost:4000 \
 *     npx tsx examples/node-service.ts
 */

/// <reference types="node" />

import { LocciSecrets } from "../src/index.js";

// ── Bootstrap — must be first ─────────────────────────────────────────────────
const secrets = new LocciSecrets({
  token: process.env.LOCCI_SECRETS_TOKEN!,
  apiUrl: process.env.LOCCI_SECRETS_SERVER_URL ?? "http://localhost:4000",
});

await secrets.injectToEnv("production");

// ── Everything below this line sees secrets as process.env ────────────────────

// simulate reading config that your app normally would
const config = {
  databaseUrl: process.env.LOCCI_DATABASE_URL ?? undefined,
  stripeKey: process.env.STRIPE_SECRET_KEY ?? undefined,
  vercelToken: process.env.VERCEL_API_KEY ?? undefined,
};

console.log("service config loaded:");
console.log(JSON.stringify(config, null, 2));
console.log({ env: process.env });

// your normal app startup continues here...
// const app = express()
// app.listen(3000)
