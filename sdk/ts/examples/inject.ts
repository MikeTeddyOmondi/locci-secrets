/**
 * inject.ts — fetch secrets and inject into process.env
 *
 * Run:
 *   LOCCI_SECRETS_TOKEN=lsk_... \
 *   LOCCI_SECRETS_SERVER_URL=http://localhost:4000 \
 *     npx tsx examples/inject.ts
 */

/// <reference types="node" />

import { LocciSecrets } from "../src/index.js";

const client = new LocciSecrets({
  token:  process.env.LOCCI_SECRETS_TOKEN!,
  apiUrl: process.env.LOCCI_SECRETS_SERVER_URL ?? "http://localhost:4000",
});

// fetch and inject — after this, process.env.MY_KEY works normally
const count = await client.injectToEnv("production");
console.log(`✓ injected ${count} secrets into process.env`);

// now available as normal env vars
if (process.env.LOCCI_DATABASE_URL) {
  console.log(`LOCCI_DATABASE_URL = ${process.env.LOCCI_DATABASE_URL}`);
}
