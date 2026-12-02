use async_trait::async_trait;
use chrono::{SubsecRound, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use locci_secrets_core::{
    error::{Result, SecretsError},
    models::*,
    repository::*,
};

fn db_err(e: sqlx::Error) -> SecretsError {
    match e {
        sqlx::Error::RowNotFound => SecretsError::NotFound("record not found".into()),
        other => SecretsError::Database(other.to_string()),
    }
}

pub struct PgProjectRepository {
    pub pool: PgPool,
}

#[async_trait]
impl ProjectRepository for PgProjectRepository {
    async fn list(&self) -> Result<Vec<Project>> {
        let rows = sqlx::query!(
            "SELECT id, name, description, created_at, updated_at
             FROM projects ORDER BY created_at DESC"
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(rows
            .into_iter()
            .map(|r| Project {
                id: r.id,
                name: r.name,
                description: r.description,
                created_at: r.created_at,
                updated_at: r.updated_at,
            })
            .collect())
    }

    async fn get(&self, id: Uuid) -> Result<Project> {
        let r = sqlx::query!(
            "SELECT id, name, description, created_at, updated_at FROM projects WHERE id = $1",
            id
        )
        .fetch_one(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(Project {
            id: r.id,
            name: r.name,
            description: r.description,
            created_at: r.created_at,
            updated_at: r.updated_at,
        })
    }

    async fn create(&self, input: CreateProject) -> Result<Project> {
        let id = Uuid::new_v4();
        let now = Utc::now();
        sqlx::query!(
            "INSERT INTO projects (id, name, description, created_at, updated_at) VALUES ($1,$2,$3,$4,$5)",
            id, input.name, input.description, now, now
        ).execute(&self.pool).await.map_err(db_err)?;
        self.get(id).await
    }

    async fn delete(&self, id: Uuid) -> Result<()> {
        sqlx::query!("DELETE FROM projects WHERE id = $1", id)
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(())
    }
}

pub struct PgSecretRepository {
    pub pool: PgPool,
}

#[async_trait]
impl SecretRepository for PgSecretRepository {
    async fn list(&self, project_id: Uuid, env: &str) -> Result<Vec<Secret>> {
        let rows = sqlx::query!(
            "SELECT id, project_id, environment, key, encrypted_value, kind, comment, created_at, updated_at
             FROM secrets WHERE project_id = $1 AND environment = $2 ORDER BY key ASC",
            project_id, env
        ).fetch_all(&self.pool).await.map_err(db_err)?;
        Ok(rows
            .into_iter()
            .map(|r| Secret {
                id: r.id,
                project_id: r.project_id,
                environment: r.environment,
                key: r.key,
                encrypted_value: r.encrypted_value,
                kind: r.kind.parse().unwrap_or(SecretKind::Generic),
                comment: r.comment,
                created_at: r.created_at,
                updated_at: r.updated_at,
            })
            .collect())
    }

    async fn get(&self, id: Uuid) -> Result<Secret> {
        let r = sqlx::query!(
            "SELECT id, project_id, environment, key, encrypted_value, kind, comment, created_at, updated_at
             FROM secrets WHERE id = $1", id
        ).fetch_one(&self.pool).await.map_err(db_err)?;
        Ok(Secret {
            id: r.id,
            project_id: r.project_id,
            environment: r.environment,
            key: r.key,
            encrypted_value: r.encrypted_value,
            kind: r.kind.parse().unwrap_or(SecretKind::Generic),
            comment: r.comment,
            created_at: r.created_at,
            updated_at: r.updated_at,
        })
    }

    async fn create(&self, input: CreateSecret) -> Result<Secret> {
        let id = Uuid::new_v4();
        let now = Utc::now();
        let kind = input.kind.to_string();
        if sqlx::query!(
            "SELECT id FROM secrets WHERE project_id=$1 AND environment=$2 AND key=$3",
            input.project_id,
            input.environment,
            input.key
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?
        .is_some()
        {
            return Err(SecretsError::Conflict(format!(
                "key '{}' already exists in environment '{}'",
                input.key, input.environment
            )));
        }
        sqlx::query!(
            "INSERT INTO secrets (id,project_id,environment,key,encrypted_value,kind,comment,created_at,updated_at)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)",
            id, input.project_id, input.environment, input.key,
            input.value, kind, input.comment, now, now
        ).execute(&self.pool).await.map_err(db_err)?;
        self.get(id).await
    }

    async fn update(&self, id: Uuid, input: UpdateSecret) -> Result<Secret> {
        let now = Utc::now();
        if let Some(val) = &input.value {
            sqlx::query!(
                "UPDATE secrets SET encrypted_value=$1, updated_at=$2 WHERE id=$3",
                val,
                now,
                id
            )
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        }
        if let Some(comment) = &input.comment {
            sqlx::query!(
                "UPDATE secrets SET comment=$1, updated_at=$2 WHERE id=$3",
                comment,
                now,
                id
            )
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        }
        self.get(id).await
    }

    async fn delete(&self, id: Uuid) -> Result<()> {
        sqlx::query!("DELETE FROM secrets WHERE id = $1", id)
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(())
    }
}

pub struct PgApiTokenRepository {
    pub pool: PgPool,
}

#[async_trait]
impl ApiTokenRepository for PgApiTokenRepository {
    async fn list(&self, project_id: Uuid) -> Result<Vec<ApiToken>> {
        let rows = sqlx::query!(
            "SELECT id, project_id, name, token_hash, lookup_key, environment, created_at, expires_at
             FROM api_tokens WHERE project_id = $1 ORDER BY created_at DESC",
            project_id
        ).fetch_all(&self.pool).await.map_err(db_err)?;
        Ok(rows
            .into_iter()
            .map(|r| ApiToken {
                id: r.id,
                project_id: r.project_id,
                name: r.name,
                token_hash: r.token_hash,
                lookup_key: r.lookup_key,
                environment: r.environment,
                created_at: r.created_at,
                expires_at: r.expires_at,
            })
            .collect())
    }

    async fn get_by_lookup_key(&self, lookup_key: &str) -> Result<ApiToken> {
        let r = sqlx::query!(
            "SELECT id, project_id, name, token_hash, lookup_key, environment, created_at, expires_at
             FROM api_tokens WHERE lookup_key = $1",
            lookup_key
        ).fetch_one(&self.pool).await.map_err(db_err)?;
        Ok(ApiToken {
            id: r.id,
            project_id: r.project_id,
            name: r.name,
            token_hash: r.token_hash,
            lookup_key: r.lookup_key,
            environment: r.environment,
            created_at: r.created_at,
            expires_at: r.expires_at,
        })
    }

    async fn create(
        &self,
        input: CreateApiToken,
        hash: String,
        lookup_key: String,
    ) -> Result<ApiToken> {
        let id = Uuid::new_v4();
        // Postgres keeps microseconds; match it so the returned token equals the stored row.
        let now = Utc::now().trunc_subsecs(6);
        sqlx::query!(
            "INSERT INTO api_tokens (id,project_id,name,token_hash,lookup_key,environment,created_at,expires_at)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8)",
            id, input.project_id, input.name, hash, lookup_key, input.environment, now, input.expires_at
        ).execute(&self.pool).await.map_err(db_err)?;
        // Every column is known here, so no need to read the row back.
        Ok(ApiToken {
            id,
            project_id: input.project_id,
            name: input.name,
            token_hash: hash,
            lookup_key,
            environment: input.environment,
            created_at: now,
            expires_at: input.expires_at,
        })
    }

    async fn delete(&self, id: Uuid) -> Result<()> {
        sqlx::query!("DELETE FROM api_tokens WHERE id = $1", id)
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(())
    }
}
