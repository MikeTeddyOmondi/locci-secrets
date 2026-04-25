/**
 * bundle.ts — fetch secrets without injecting into process.env
 *
 * Useful when you want explicit access rather than global env pollution.
 *
 * Run:
 *   LOCCI_SECRETS_TOKEN=lsk_... \
 *   LOCCI_SECRETS_SERVER_URL=http://localhost:4000 \
 *     npx tsx examples/bundle.ts
 */

/// <reference types="node" />

import { LocciSecrets } from "../src/index.js";

const client = new LocciSecrets({
  token:  process.env.LOCCI_SECRETS_TOKEN!,
  apiUrl: process.env.LOCCI_SECRETS_SERVER_URL ?? "http://localhost:4000",
});

// fetch without touching process.env
const bundle = await client.inject("production");

console.log(`fetched ${bundle.size} secrets\n`);

// access individually
const db = bundle.get("LOCCI_DATABASE_URL");
if (db) {
  console.log(`LOCCI_DATABASE_URL = ${db}`);
}

// or iterate the full map with masked values
for (const [key, value] of Object.entries(bundle.toObject())) {
  const masked = value.length > 4 ? `${value.slice(0, 4)}...` : "****";
  console.log(`  ${key} = ${masked}`);
}
