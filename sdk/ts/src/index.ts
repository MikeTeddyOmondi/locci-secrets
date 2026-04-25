/**
 * @locci/secrets — TypeScript SDK
 *
 * Fetch secrets from Locci Secrets at runtime.
 * Zero runtime dependencies — uses the built-in fetch API.
 *
 * @example Node.js / Bun / Deno
 * ```ts
 * import { LocciSecrets } from "@locci/secrets";
 *
 * const client = new LocciSecrets({
 *   token:  process.env.LOCCI_SECRETS_TOKEN!,
 *   apiUrl: "https://secrets.locci.cloud",
 * });
 *
 * // Fetch and inject into process.env — no .env file needed
 * await client.injectToEnv("production");
 *
 * // process.env.DATABASE_URL is now available
 * ```
 */

// ── Types ─────────────────────────────────────────────────────────────────────

export interface EnvBundle {
  project_id:  string;
  environment: string;
  secrets:     Record<string, string>;
}

export interface Project {
  id:          string;
  name:        string;
  description: string | null;
  created_at:  string;
  updated_at:  string;
}

export interface Secret {
  id:          string;
  project_id:  string;
  environment: string;
  key:         string;
  value:       string;
  kind:        "env_var" | "certificate" | "api_key" | "generic";
  comment:     string | null;
  created_at:  string;
  updated_at:  string;
}

export interface ApiToken {
  id:          string;
  project_id:  string;
  name:        string;
  environment: string;
  created_at:  string;
  expires_at:  string | null;
}

export interface ApiTokenCreated {
  token: ApiToken;
  raw:   string;        // shown once — store it securely
}

export interface CreateSecretInput {
  environment: string;
  key:         string;
  value:       string;
  kind?:       Secret["kind"];
  comment?:    string;
}

export interface CreateTokenInput {
  project_id:  string;
  name:        string;
  environment: string;
  expires_at?: string;
}

export class LocciSecretsError extends Error {
  constructor(
    public readonly status: number,
    message: string,
  ) {
    super(`Locci Secrets error ${status}: ${message}`);
    this.name = "LocciSecretsError";
  }
}

// ── SecretBundle ──────────────────────────────────────────────────────────────

export class SecretBundle {
  constructor(private readonly bundle: EnvBundle) {}

  /** Inject all secrets into `process.env` (Node.js / Bun) */
  injectToEnv(): this {
    if (typeof process === "undefined" || !process.env) {
      throw new Error("process.env not available in this environment");
    }
    for (const [key, value] of Object.entries(this.bundle.secrets)) {
      process.env[key] = value;
    }
    return this;
  }

  /** Get a single secret value */
  get(key: string): string | undefined {
    return this.bundle.secrets[key];
  }

  /** Get all secrets as a plain object */
  toObject(): Record<string, string> {
    return { ...this.bundle.secrets };
  }

  /** Number of secrets in this bundle */
  get size(): number {
    return Object.keys(this.bundle.secrets).length;
  }
}

// ── Client ────────────────────────────────────────────────────────────────────

export interface LocciSecretOptions {
  /** API token (lsk_...) */
  token:  string;
  /** Base URL of your Locci Secrets server */
  apiUrl: string;
}

export class LocciSecrets {
  private readonly token:  string;
  private readonly apiUrl: string;

  constructor(opts: LocciSecretOptions) {
    this.token  = opts.token;
    this.apiUrl = opts.apiUrl.replace(/\/$/, "");
  }

  private url(path: string): string {
    return `${this.apiUrl}/api/v1${path}`;
  }

  private async request<T>(
    method: string,
    path:   string,
    body?:  unknown,
  ): Promise<T> {
    const res = await fetch(this.url(path), {
      method,
      headers: {
        "Authorization": `Bearer ${this.token}`,
        "Content-Type":  "application/json",
      },
      body: body !== undefined ? JSON.stringify(body) : undefined,
    });

    if (!res.ok) {
      const text = await res.text().catch(() => "");
      throw new LocciSecretsError(res.status, text);
    }

    // 204 No Content
    if (res.status === 204) return undefined as T;
    return res.json() as Promise<T>;
  }

  // ── Injection (primary use case) ───────────────────────────────────────────

  /** Fetch all secrets for an environment and return a SecretBundle */
  async inject(environment = "production"): Promise<SecretBundle> {
    const bundle = await this.request<EnvBundle>(
      "GET",
      `/inject?env=${encodeURIComponent(environment)}`,
    );
    return new SecretBundle(bundle);
  }

  /**
   * Fetch secrets and immediately inject them into `process.env`.
   * Returns the number of secrets injected.
   *
   * @example
   * ```ts
   * const count = await client.injectToEnv("production");
   * console.log(`Injected ${count} secrets`);
   * ```
   */
  async injectToEnv(environment = "production"): Promise<number> {
    const bundle = await this.inject(environment);
    bundle.injectToEnv();
    return bundle.size;
  }

  // ── Projects ───────────────────────────────────────────────────────────────

  async listProjects(): Promise<Project[]> {
    return this.request("GET", "/projects");
  }

  async getProject(id: string): Promise<Project> {
    return this.request("GET", `/projects/${id}`);
  }

  async createProject(name: string, description?: string): Promise<Project> {
    return this.request("POST", "/projects", { name, description });
  }

  async deleteProject(id: string): Promise<void> {
    return this.request("DELETE", `/projects/${id}`);
  }

  // ── Secrets ────────────────────────────────────────────────────────────────

  async listSecrets(projectId: string, environment = "production"): Promise<Secret[]> {
    return this.request("GET", `/projects/${projectId}/secrets?env=${encodeURIComponent(environment)}`);
  }

  async setSecret(projectId: string, input: CreateSecretInput): Promise<Secret> {
    return this.request("POST", `/projects/${projectId}/secrets`, input);
  }

  async updateSecret(
    projectId: string,
    secretId:  string,
    patch:     { value?: string; comment?: string },
  ): Promise<Secret> {
    return this.request("PUT", `/projects/${projectId}/secrets/${secretId}`, patch);
  }

  async deleteSecret(projectId: string, secretId: string): Promise<void> {
    return this.request("DELETE", `/projects/${projectId}/secrets/${secretId}`);
  }

  // ── API Tokens ─────────────────────────────────────────────────────────────

  async listTokens(projectId: string): Promise<ApiToken[]> {
    return this.request("GET", `/projects/${projectId}/tokens`);
  }

  async createToken(projectId: string, input: Omit<CreateTokenInput, "project_id">): Promise<ApiTokenCreated> {
    return this.request("POST", `/projects/${projectId}/tokens`, {
      ...input,
      project_id: projectId,
    });
  }

  async revokeToken(projectId: string, tokenId: string): Promise<void> {
    return this.request("DELETE", `/projects/${projectId}/tokens/${tokenId}`);
  }
}
