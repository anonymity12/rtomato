use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{fs, path::{Path, PathBuf}};
use std::default::Default;
use anyhow::{Result, Context};
use chrono::Local;
use redis::{AsyncCommands, RedisError};
use std::fmt::Debug;

use crate::redis_client;
pub use redis_client::{RedisClient, RedisError as RedisClientError};

#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    
    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
    
    #[error("Redis error: {0}")]
    Redis(#[from] RedisClientError),
    
    #[error("Application error: {0}")]
    Anyhow(#[from] anyhow::Error),
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct PomodoroData {
    pub total_sessions: u32,
    pub today_sessions: u32,
    pub last_updated: String,
}

const DATA_FILE: &str = "pomodoro_data.json";
const SETTINGS_FILE: &str = "pomodoro_settings.json";
const REDIS_DATA_KEY: &str = "pomodoro:data";
const REDIS_SETTINGS_KEY: &str = "pomodoro:settings";

async fn get_redis_client() -> Result<RedisClient, StorageError> {
    RedisClient::new().map_err(StorageError::from)
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Settings {
    pub work_duration: u32,          // in minutes
    pub break_duration: u32,         // in minutes
    pub long_break_duration: u32,    // in minutes
    pub sessions_until_long_break: u32,
    pub timezone_offset: i32,        // in seconds
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            work_duration: 25,        // 25 minutes
            break_duration: 5,         // 5 minutes
            long_break_duration: 15,   // 15 minutes
            sessions_until_long_break: 4,
            timezone_offset: 8 * 3600, // GMT+8 by default
        }
    }
}

pub async fn save_data(total_sessions: u32, today_sessions: u32) -> Result<(), StorageError> {
    let data = PomodoroData {
        total_sessions,
        today_sessions,
        last_updated: Local::now().format("%Y-%m-%d").to_string(),
    };

    // Save to file
    let json = serde_json::to_string_pretty(&data)?;
    fs::write(DATA_FILE, &json).context("Failed to write data to file")?;
    
    // Save to Redis
    let redis = get_redis_client().await?;
    redis.set_json(REDIS_DATA_KEY, &data, None).await?;
    
    Ok(())
}

pub async fn load_settings() -> Result<Settings, StorageError> {
    // Try to load from Redis first
    if let Ok(redis) = get_redis_client().await {
        if let Some(settings) = redis.get_json::<Settings>(REDIS_SETTINGS_KEY).await? {
            // Save a local copy for offline use
            let json = serde_json::to_string_pretty(&settings)?;
            let _ = fs::write(SETTINGS_FILE, &json);
            return Ok(settings);
        }
    }
    
    // Fall back to file if Redis is not available or has no data
    if !Path::new(SETTINGS_FILE).exists() {
        let default_settings = Settings::default();
        // Save default settings if file doesn't exist
        let json = serde_json::to_string_pretty(&default_settings)?;
        fs::write(SETTINGS_FILE, &json).context("Failed to write default settings")?;
        
        // Try to save to Redis in the background
        if let Ok(redis) = get_redis_client().await {
            let _ = redis.set_json(REDIS_SETTINGS_KEY, &default_settings, None).await;
        }
        
        return Ok(default_settings);
    }

    let json = fs::read_to_string(SETTINGS_FILE).context("Failed to read settings file")?;
    let settings: Settings = serde_json::from_str(&json).context("Failed to parse settings")?;
    
    // Try to update Redis in the background
    if let Ok(redis) = get_redis_client().await {
        let _ = redis.set_json(REDIS_SETTINGS_KEY, &settings, None).await;
    }
    
    Ok(settings)
}

pub async fn save_settings(settings: &Settings) -> Result<(), StorageError> {
    // Save to file
    let json = serde_json::to_string_pretty(settings)?;
    fs::write(SETTINGS_FILE, &json).context("Failed to write settings to file")?;
    
    // Save to Redis
    if let Ok(redis) = get_redis_client().await {
        redis.set_json(REDIS_SETTINGS_KEY, settings, None).await?;
    }
    
    Ok(())
}

pub async fn load_data() -> Result<PomodoroData, StorageError> {
    // Try to load from Redis first
    if let Ok(redis) = get_redis_client().await {
        if let Some(data) = redis.get_json::<PomodoroData>(REDIS_DATA_KEY).await? {
            // Save a local copy for offline use
            let json = serde_json::to_string_pretty(&data)?;
            let _ = fs::write(DATA_FILE, &json);
            return Ok(data);
        }
    }
    
    // Fall back to file if Redis is not available or has no data
    if !Path::new(DATA_FILE).exists() {
        let default_data = PomodoroData {
            total_sessions: 0,
            today_sessions: 0,
            last_updated: Local::now().format("%Y-%m-%d").to_string(),
        };
        
        // Save default data if file doesn't exist
        let json = serde_json::to_string_pretty(&default_data)?;
        fs::write(DATA_FILE, &json).context("Failed to write default data")?;
        
        // Try to save to Redis in the background
        if let Ok(redis) = get_redis_client().await {
            let _ = redis.set_json(REDIS_DATA_KEY, &default_data, None).await;
        }
        
        return Ok(default_data);
    }

    let json = fs::read_to_string(DATA_FILE).context("Failed to read data file")?;
    let data: PomodoroData = serde_json::from_str(&json).context("Failed to parse data")?;
    
    // Try to update Redis in the background
    if let Ok(redis) = get_redis_client().await {
        let _ = redis.set_json(REDIS_DATA_KEY, &data, None).await;
    }
    
    Ok(data)
}

