/**
 * manage.ts — full CRUD walkthrough
 *
 * Creates a project, sets secrets, lists them, updates one,
 * creates a token, then cleans up.
 *
 * Run:
 *   LOCCI_SECRETS_TOKEN=lsk_... \
 *   LOCCI_SECRETS_SERVER_URL=http://localhost:4000 \
 *     npx tsx examples/manage.ts
 */

/// <reference types="node" />

import { LocciSecrets } from "../src/index.js";

const client = new LocciSecrets({
  token:  process.env.LOCCI_SECRETS_TOKEN!,
  apiUrl: process.env.LOCCI_SECRETS_SERVER_URL ?? "http://localhost:4000",
});

// ── 1. Create a project ───────────────────────────────────────────────────────
console.log("creating project...");
const project = await client.createProject(
  "ts-sdk-example",
  "created by the TypeScript SDK example",
);
console.log(`  ✓ project: ${project.name} (${project.id})`);

// ── 2. Set secrets ────────────────────────────────────────────────────────────
console.log("\nsetting secrets...");

const dbSecret = await client.setSecret(project.id, {
  environment: "production",
  key:         "DATABASE_URL",
  value:       "postgres://user:pass@db/myapp",
  kind:        "env_var",
  comment:     "primary database",
});
console.log(`  ✓ DATABASE_URL (${dbSecret.id})`);

const apiSecret = await client.setSecret(project.id, {
  environment: "production",
  key:         "STRIPE_SECRET_KEY",
  value:       "sk_live_example_key",
  kind:        "api_key",
  comment:     "Stripe live key",
});
console.log(`  ✓ STRIPE_SECRET_KEY (${apiSecret.id})`);

// ── 3. List secrets ───────────────────────────────────────────────────────────
console.log("\nlisting production secrets...");
const secrets = await client.listSecrets(project.id, "production");
for (const s of secrets) {
  console.log(`  ${s.key} = ${s.value} [${s.kind}]`);
}

// ── 4. Update a secret ────────────────────────────────────────────────────────
console.log("\nupdating DATABASE_URL...");
const updated = await client.updateSecret(project.id, dbSecret.id, {
  value: "postgres://user:newpass@db/myapp",
});
console.log(`  ✓ updated: ${updated.value}`);

// ── 5. Create a scoped API token ──────────────────────────────────────────────
console.log("\ncreating API token...");
const result = await client.createToken(project.id, {
  name:        "ci-pipeline",
  environment: "production",
});
console.log(`  ✓ token: ${result.raw}`);
console.log(`  (save this — it won't be shown again)`);

// ── 6. Clean up ───────────────────────────────────────────────────────────────
console.log("\ncleaning up...");
await client.deleteProject(project.id);
console.log("  ✓ project deleted");

console.log("\ndone.");
