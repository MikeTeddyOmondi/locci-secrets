use crate::{error::Result, models::*};
use async_trait::async_trait;
use uuid::Uuid;

#[async_trait]
pub trait ProjectRepository: Send + Sync {
    async fn list(&self) -> Result<Vec<Project>>;
    async fn get(&self, id: Uuid) -> Result<Project>;
    async fn create(&self, input: CreateProject) -> Result<Project>;
    async fn delete(&self, id: Uuid) -> Result<()>;
}

#[async_trait]
pub trait SecretRepository: Send + Sync {
    async fn list(&self, project_id: Uuid, env: &str) -> Result<Vec<Secret>>;
    async fn get(&self, id: Uuid) -> Result<Secret>;
    async fn create(&self, input: CreateSecret) -> Result<Secret>;
    async fn update(&self, id: Uuid, input: UpdateSecret) -> Result<Secret>;
    async fn delete(&self, id: Uuid) -> Result<()>;
}

#[async_trait]
pub trait ApiTokenRepository: Send + Sync {
    async fn list(&self, project_id: Uuid) -> Result<Vec<ApiToken>>;
    async fn get_by_lookup_key(&self, lookup_key: &str) -> Result<ApiToken>;
    async fn create(
        &self,
        input: CreateApiToken,
        hash: String,
        lookup_key: String,
    ) -> Result<ApiToken>;
    async fn delete(&self, id: Uuid) -> Result<()>;
}
