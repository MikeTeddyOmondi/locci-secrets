# @locci/secrets

TypeScript SDK for [Locci Secrets](https://github.com/locci-cloud/locci-secrets) — fetch and inject secrets at runtime without `.env` files or `dotenv` packages.

Zero runtime dependencies. Uses the native `fetch` API.

## Installation

```bash
npm install @locci/secrets
# or
pnpm add @locci/secrets
# or
bun add @locci/secrets
```

## Quick start

```ts
import { LocciSecrets } from "@locci/secrets";

const client = new LocciSecrets({
  token:  process.env.LOCCI_SECRETS_TOKEN!,
  apiUrl: process.env.LOCCI_SECRETS_SERVER_URL ?? "http://localhost:4000",
});

// fetch production secrets and inject into process.env
await client.injectToEnv("production");

// now works like any other env var — no dotenv needed
const dbUrl = process.env.DATABASE_URL;
```

## Environment variables

| Variable | Description |
|---|---|
| `LOCCI_SECRETS_TOKEN` | API token (`lsk_...`) |
| `LOCCI_SECRETS_SERVER_URL` | Server base URL (default `http://localhost:4000`) |

## API

### Injection

```ts
// fetch and inject into process.env
const count = await client.injectToEnv("production");

// fetch without injecting — access secrets explicitly
const bundle = await client.inject("production");

bundle.get("DATABASE_URL");   // string | undefined
bundle.toObject();            // Record<string, string>
bundle.size;                  // number

// inject later if needed
bundle.injectToEnv();
```

### Projects

```ts
const projects = await client.listProjects();
const project  = await client.getProject("uuid");

const project  = await client.createProject("my-service", "optional description");

await client.deleteProject("uuid");
```

### Secrets

```ts
const secrets = await client.listSecrets("project-id", "production");

const secret = await client.setSecret("project-id", {
  environment: "production",
  key:         "DATABASE_URL",
  value:       "postgres://...",
  kind:        "env_var",       // env_var | api_key | certificate | generic
  comment:     "primary db",
});

const updated = await client.updateSecret("project-id", "secret-id", {
  value: "postgres://new-value",
});

await client.deleteSecret("project-id", "secret-id");
```

### Tokens

```ts
const tokens = await client.listTokens("project-id");

const result = await client.createToken("project-id", {
  name:        "ci-pipeline",
  environment: "production",   // or "*" for all environments
  expires_at:  undefined,      // ISO string or undefined for no expiry
});

console.log(result.raw); // shown once — save it

await client.revokeToken("project-id", "token-id");
```

## Examples

Install `tsx` to run TypeScript examples directly:

```bash
cd sdk/ts && npm install
```

```bash
# inject secrets into process.env
LOCCI_SECRETS_TOKEN=lsk_... npm run example:inject

# fetch without injecting
LOCCI_SECRETS_TOKEN=lsk_... npm run example:bundle

# full CRUD walkthrough
LOCCI_SECRETS_TOKEN=lsk_... npm run example:manage

# real service bootstrap pattern
LOCCI_SECRETS_TOKEN=lsk_... npm run example:service
```

Or run directly with `tsx`:

```bash
LOCCI_SECRETS_TOKEN=lsk_... \
LOCCI_SECRETS_SERVER_URL=http://localhost:4000 \
  npx tsx examples/inject.ts
```

## Usage in a Node.js service

Call `injectToEnv()` at the very top of your entry point — before any imports that read `process.env`:

```ts
// index.ts — must be first
import { LocciSecrets } from "@locci/secrets";

await new LocciSecrets({
  token:  process.env.LOCCI_SECRETS_TOKEN!,
  apiUrl: "https://secrets.locci.cloud",
}).injectToEnv("production");

// everything below sees secrets as normal env vars
import { createServer } from "./server.js";
createServer().listen(3000);
```

## Error handling

```ts
import { LocciSecrets, LoccSecretsError } from "@locci/secrets";

try {
  await client.injectToEnv("production");
} catch (err) {
  if (err instanceof LocciSecretsError) {
    console.error(`server ${err.status}: ${err.message}`);
  }
  throw err;
}
```

## Runtimes

Works anywhere the native `fetch` API is available:

| Runtime | Supported |
|---|---|
| Node.js 18+ | ✓ |
| Bun | ✓ |
| Deno | ✓ |
| Cloudflare Workers | ✓ |
| Browser | ✓ (no `injectToEnv` — no `process.env`) |

## Building

```bash
npm run build    # compile to dist/
npm run dev      # watch mode
npm run check    # type check src + examples
```

## License

Apache 2.0 — see [LICENSE](../../LICENSE).
