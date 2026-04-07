use crate::database::server_data::ServerData;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tokio::fs;

type BoxError = Box<dyn std::error::Error + Send + Sync>;

#[derive(Serialize, Deserialize, Default)]
pub struct PersistentData {
    pub servers: HashMap<String, ServerData>,
}

impl PersistentData {
    pub async fn load(path: &str) -> Result<Self, BoxError> {
        match fs::read_to_string(path).await {
            Ok(content) => {
                let data = serde_json::from_str(&content).map_err(|e| Box::new(e) as BoxError)?;
                println!("Loaded data from {}", path);
                Ok(data)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                println!(
                    "No existing data file found at {}. A new file will be created.",
                    path
                );
                Ok(Self::default())
            }
            Err(e) => Err(Box::new(e) as BoxError),
        }
    }

    pub async fn save(&self, path: &str) -> Result<(), BoxError> {
        let content = serde_json::to_string_pretty(self).map_err(|e| Box::new(e) as BoxError)?;
        fs::write(path, content)
            .await
            .map_err(|e| Box::new(e) as BoxError)?;
        println!("Saved data to {}", path);
        Ok(())
    }
}
