use redis::{Client, RedisResult, AsyncCommands};
use std::env;
use std::time::Duration;
use thiserror::Error;
use dotenv::dotenv;

const REDIS_URL_ENV: &str = "REDIS_URL";
const DEFAULT_REDIS_URL: &str = "redis://localhost:6379/";

#[derive(Error, Debug)]
pub enum RedisError {
    #[error("Redis connection error: {0}")]
    ConnectionError(#[from] redis::RedisError),
    
    #[error("Environment error: {0}")]
    EnvError(#[from] env::VarError),
}

pub struct RedisClient {
    client: Client,
}

impl RedisClient {
    pub fn new() -> Result<Self, RedisError> {
        dotenv::dotenv().ok();
        let redis_url = env::var(REDIS_URL_ENV).unwrap_or_else(|_| DEFAULT_REDIS_URL.to_string());
        let client = Client::open(redis_url)?;
        Ok(Self { client })
    }

    pub async fn set_json<T: serde::Serialize>(
        &self,
        key: &str,
        value: &T,
        ttl_seconds: Option<u64>,
    ) -> Result<(), RedisError> {
        let json = serde_json::to_string(value).map_err(|e| {
            redis::RedisError::from((redis::ErrorKind::TypeError, "Serialization error", e.to_string()))
        })?;

        let mut conn = self.client.get_async_connection().await?;
        
        if let Some(ttl) = ttl_seconds {
            redis::cmd("SETEX")
                .arg(key)
                .arg(ttl)
                .arg(&json)
                .query_async::<_, ()>(&mut conn)
                .await?;
        } else {
            conn.set::<_, _, ()>(key, &json).await?;
        }
        
        Ok(())
    }

    pub async fn get_json<T: serde::de::DeserializeOwned>(
        &self,
        key: &str,
    ) -> Result<Option<T>, RedisError> {
        let mut conn = self.client.get_async_connection().await?;
        let json: Option<String> = conn.get(key).await?;
        
        match json {
            Some(json_str) => {
                let value = serde_json::from_str(&json_str).map_err(|e| {
                    redis::RedisError::from((redis::ErrorKind::TypeError, "Deserialization error", e.to_string()))
                })?;
                Ok(Some(value))
            }
            None => Ok(None),
        }
    }

    pub async fn delete(&self, key: &str) -> Result<(), RedisError> {
        let mut conn = self.client.get_async_connection().await?;
        conn.del::<_, ()>(key).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::{Deserialize, Serialize};
    use std::time::Duration;

    #[derive(Debug, Serialize, Deserialize, PartialEq)]
    struct TestData {
        name: String,
        value: i32,
    }

    #[tokio::test]
    async fn test_redis_operations() -> Result<(), Box<dyn std::error::Error>> {
        let redis = RedisClient::new()?;
        let test_key = "test:redis:key";
        
        // Clean up before test
        let _ = redis.delete(test_key).await;
        
        // Test set and get
        let test_data = TestData {
            name: "test".to_string(),
            value: 42,
        };
        
        redis.set_json(test_key, &test_data, Some(60)).await?;
        
        let retrieved: Option<TestData> = redis.get_json(test_key).await?;
        assert_eq!(retrieved, Some(test_data));
        
        // Clean up after test
        redis.delete(test_key).await?;
        
        Ok(())
    }
}
