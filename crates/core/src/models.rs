use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

// ── Project ───────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Project {
    pub id:          Uuid,
    pub name:        String,
    pub description: Option<String>,
    pub created_at:  DateTime<Utc>,
    pub updated_at:  DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateProject {
    pub name:        String,
    pub description: Option<String>,
}

// ── Secret ────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum SecretKind {
    EnvVar,
    Certificate,
    ApiKey,
    Generic,
}

impl std::fmt::Display for SecretKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EnvVar      => write!(f, "env_var"),
            Self::Certificate => write!(f, "certificate"),
            Self::ApiKey      => write!(f, "api_key"),
            Self::Generic     => write!(f, "generic"),
        }
    }
}

impl std::str::FromStr for SecretKind {
    type Err = String;
    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s {
            "env_var"     => Ok(Self::EnvVar),
            "certificate" => Ok(Self::Certificate),
            "api_key"     => Ok(Self::ApiKey),
            "generic"     => Ok(Self::Generic),
            other         => Err(format!("unknown secret kind: {}", other)),
        }
    }
}

/// A secret with its value encrypted at rest.
/// The plaintext value is never stored.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Secret {
    pub id:              Uuid,
    pub project_id:      Uuid,
    pub environment:     String,       // e.g. "production", "staging", "dev"
    pub key:             String,       // e.g. "DATABASE_URL"
    pub encrypted_value: String,       // AES-GCM encrypted, base64 encoded
    pub kind:            SecretKind,
    pub comment:         Option<String>,
    pub created_at:      DateTime<Utc>,
    pub updated_at:      DateTime<Utc>,
}

/// Returned to callers — value is decrypted plaintext
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecretWithValue {
    pub id:          Uuid,
    pub project_id:  Uuid,
    pub environment: String,
    pub key:         String,
    pub value:       String,           // plaintext
    pub kind:        SecretKind,
    pub comment:     Option<String>,
    pub created_at:  DateTime<Utc>,
    pub updated_at:  DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateSecret {
    pub project_id:  Uuid,
    pub environment: String,
    pub key:         String,
    pub value:       String,           // plaintext — encrypted before storage
    pub kind:        SecretKind,
    pub comment:     Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateSecret {
    pub value:   Option<String>,
    pub comment: Option<String>,
}

// ── API Token (for runtime injection) ────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiToken {
    pub id:          Uuid,
    pub project_id:  Uuid,
    pub name:        String,
    pub token_hash:  String,           // argon2 hash
    pub lookup_key:  String,
    pub environment: String,           // which env this token may access
    pub created_at:  DateTime<Utc>,
    pub expires_at:  Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateApiToken {
    pub project_id:  Uuid,
    pub name:        String,
    pub environment: String,
    pub expires_at:  Option<DateTime<Utc>>,
}

/// Returned once on creation — the raw token is never stored
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiTokenCreated {
    pub token:  ApiToken,
    pub raw:    String,
}

// ── Runtime injection response ────────────────────────────────────────────────

/// Map of KEY -> plaintext value — what services pull at startup
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnvBundle {
    pub project_id:  Uuid,
    pub environment: String,
    pub secrets:     std::collections::HashMap<String, String>,
}
