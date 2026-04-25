use async_trait::async_trait;
use std::sync::Arc;
use uuid::Uuid;

use crate::postgres::{PgApiTokenRepository, PgProjectRepository, PgSecretRepository};
use locci_secrets_core::{error::Result, models::*, repository::*};

pub enum ProjectRepo {
    Postgres(Arc<dyn ProjectRepository>),
}

#[async_trait]
impl ProjectRepository for ProjectRepo {
    async fn list(&self) -> Result<Vec<Project>> {
        match self {
            Self::Postgres(r) => r.list().await,
        }
    }
    async fn get(&self, id: Uuid) -> Result<Project> {
        match self {
            Self::Postgres(r) => r.get(id).await,
        }
    }
    async fn create(&self, i: CreateProject) -> Result<Project> {
        match self {
            Self::Postgres(r) => r.create(i).await,
        }
    }
    async fn delete(&self, id: Uuid) -> Result<()> {
        match self {
            Self::Postgres(r) => r.delete(id).await,
        }
    }
}

pub enum SecretRepo {
    Postgres(Arc<dyn SecretRepository>),
}

#[async_trait]
impl SecretRepository for SecretRepo {
    async fn list(&self, pid: Uuid, env: &str) -> Result<Vec<Secret>> {
        match self {
            Self::Postgres(r) => r.list(pid, env).await,
        }
    }
    async fn get(&self, id: Uuid) -> Result<Secret> {
        match self {
            Self::Postgres(r) => r.get(id).await,
        }
    }
    async fn create(&self, i: CreateSecret) -> Result<Secret> {
        match self {
            Self::Postgres(r) => r.create(i).await,
        }
    }
    async fn update(&self, id: Uuid, i: UpdateSecret) -> Result<Secret> {
        match self {
            Self::Postgres(r) => r.update(id, i).await,
        }
    }
    async fn delete(&self, id: Uuid) -> Result<()> {
        match self {
            Self::Postgres(r) => r.delete(id).await,
        }
    }
}

pub enum ApiTokenRepo {
    Postgres(Arc<dyn ApiTokenRepository>),
}

#[async_trait]
impl ApiTokenRepository for ApiTokenRepo {
    async fn list(&self, pid: Uuid) -> Result<Vec<ApiToken>> {
        match self {
            Self::Postgres(r) => r.list(pid).await,
        }
    }
    async fn get_by_lookup_key(&self, key: &str) -> Result<ApiToken> {
        match self {
            Self::Postgres(r) => r.get_by_lookup_key(key).await,
        }
    }
    async fn create(
        &self,
        i: CreateApiToken,
        hash: String,
        lookup_key: String,
    ) -> Result<ApiToken> {
        match self {
            Self::Postgres(r) => r.create(i, hash, lookup_key).await,
        }
    }
    async fn delete(&self, id: Uuid) -> Result<()> {
        match self {
            Self::Postgres(r) => r.delete(id).await,
        }
    }
}

pub struct Repos {
    pub projects: ProjectRepo,
    pub secrets: SecretRepo,
    pub tokens: ApiTokenRepo,
}

pub async fn connect(database_url: &str) -> Result<(sqlx::PgPool, Repos)> {
    let pool = sqlx::PgPool::connect(database_url)
        .await
        .map_err(|e| locci_secrets_core::error::SecretsError::Database(e.to_string()))?;

    let repos = Repos {
        projects: ProjectRepo::Postgres(Arc::new(PgProjectRepository { pool: pool.clone() })),
        secrets: SecretRepo::Postgres(Arc::new(PgSecretRepository { pool: pool.clone() })),
        tokens: ApiTokenRepo::Postgres(Arc::new(PgApiTokenRepository { pool: pool.clone() })),
    };

    Ok((pool, repos))
}

pub async fn run_migrations(pool: &sqlx::PgPool) -> Result<()> {
    sqlx::migrate!("../../migrations")
        .run(pool)
        .await
        .map_err(|e| {
            locci_secrets_core::error::SecretsError::Database(format!(
                "Migration error: {}",
                e.to_string()
            ))
        })
}
