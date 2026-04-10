use crate::database::riichi_config::RiichiConfig;
use crate::database::{RiichiType, game_log::GameLogEntry};
use serde::{Deserialize, Serialize};
use serenity::model::id::GuildId;
use serenity::model::id::UserId;
use std::collections::HashMap;
use std::io::Error;
use tokio::fs;

type BoxError = Box<dyn std::error::Error + Send + Sync>;

/// Top level hashmap for each server where GuildId is the key
#[derive(Serialize, Deserialize, Default)]
pub struct PersistentData {
    pub servers: HashMap<GuildId, ServerData>,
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

/// Server specific data
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerData {
    pub default_config: RiichiConfig,
    pub game_log: HashMap<u32, GameLogEntry>,
    #[serde(default)]
    pub player_registry: HashMap<UserId, PlayerStats>,
}

impl ServerData {
    pub fn new(default_config: RiichiConfig) -> Self {
        Self {
            default_config,
            game_log: HashMap::new(),
            player_registry: HashMap::new(),
        }
    }

    pub fn register_player(&mut self, user_id: UserId, name: String) -> Result<(), RegisterError> {
        let trimmed_name = name.trim();
        if trimmed_name.is_empty() {
            return Err(RegisterError::EmptyName);
        }
        if trimmed_name.len() > 32 {
            return Err(RegisterError::NameTooLong(trimmed_name.len()));
        }
        if self.player_registry.contains_key(&user_id) {
            self.player_registry.get_mut(&user_id).unwrap().player_name = trimmed_name.to_string();
        } else {
            self.player_registry.insert(
                user_id,
                PlayerStats {
                    player_id: user_id,
                    player_name: trimmed_name.to_string(),
                    games_played: 0,
                    placements: [0; 4],
                    total_score_change: 0,
                    elo: 1500.0,
                    elo_history: Vec::new(),
                },
            );
        }
        Ok(())
    }

    pub fn get_player_name(&self, user_id: UserId) -> Option<&str> {
        self.player_registry
            .get(&user_id)
            .map(|s| s.player_name.as_str())
    }

    pub fn get_player_elo(&self, user_id: UserId) -> Option<f64> {
        self.player_registry.get(&user_id).map(|s| s.elo)
    }

    pub fn is_registered(&self, user_id: UserId) -> bool {
        self.player_registry.contains_key(&user_id)
    }

    /// Adds a game to the log and updates player stats. Returns a map of player_id -> adjusted points.
    pub fn add_game(&mut self, entry: GameLogEntry) -> Result<(), Error> {
        let elo_change = entry.results().calculate_elo_deltas(entry.config());

        for player in entry.results().players() {
            // adjust player stats
            let player_stats = self
                .player_registry
                .entry(player.player_id())
                .or_insert_with(|| {
                    PlayerStats::new(player.player_id(), player.player_name().to_string())
                });
            player_stats.games_played += 1;
            player_stats.placements[(player.placement() - 1) as usize] += 1;
            player_stats.total_score_change += player.raw_score();
            player_stats.elo_history.push(player_stats.elo);
            player_stats.elo += elo_change[&player.player_id()];
        }

        // add game to log
        self.game_log.insert(entry.id(), entry);
        Ok(())
    }

    /*
    pub fn recalculate_stats(&mut self) {
        for entry in &self.game_log {
            for player in entry.results().players() {
                let stats = self
                    .player_stats
                    .entry(player.player_id())
                    .or_insert_with(|| PlayerStats {
                        player_id: player.player_id(),
                        player_name: player.player_name().to_string(),
                        games_played: 0,
                        placements: [0; 4],
                        total_score_change: 0,
                        elo: 0,
                    });
                stats.games_played += 1;
                let placement = (player.placement() - 1) as usize;
                if placement < 4 {
                    stats.placements[placement] += 1;
                }
                stats.total_score_change += player.net_score();
            }
        }
    }
    */

    pub fn player_stats(&self, player_id: UserId) -> Result<PlayerStats, RegisterError> {
        let player_name = self
            .get_player_name(player_id)
            .ok_or(RegisterError::PlayerNotFound(player_id))?;

        Ok(self
            .player_registry
            .get(&player_id)
            .cloned()
            .unwrap_or_else(|| PlayerStats::new(player_id, player_name.to_string())))
    }
}

impl Default for ServerData {
    fn default() -> Self {
        let uma = [15, 5, -5, -15];
        let mut weights = HashMap::new();
        weights.insert(RiichiType::Hanchan, 1.0);
        weights.insert(RiichiType::EastOnly, 0.5);

        let config = RiichiConfig::new(uma, 25_000, 30_000, weights)
            .expect("Default config should be valid");
        Self::new(config)
    }
}

#[derive(Debug)]
pub enum RegisterError {
    PlayerNotFound(UserId),
    EmptyName,
    NameTooLong(usize),
}

impl std::fmt::Display for RegisterError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RegisterError::EmptyName => write!(f, "Name cannot be empty"),
            RegisterError::NameTooLong(len) => {
                write!(f, "Name too long: {} characters (max 32)", len)
            }
            RegisterError::PlayerNotFound(player_id) => {
                write!(f, "Player not found with id: {}", player_id)
            }
        }
    }
}

impl std::error::Error for RegisterError {}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerStats {
    pub player_id: UserId,
    pub player_name: String,
    pub games_played: u32,
    pub placements: [u32; 4],
    pub total_score_change: i32,
    pub elo: f64,
    pub elo_history: Vec<f64>,
}

impl Default for PlayerStats {
    fn default() -> Self {
        Self {
            player_id: UserId::new(1), // Dummy ID, usually overwritten
            player_name: String::new(),
            games_played: 0,
            placements: [0; 4],
            total_score_change: 0,
            elo: 1500.0,
            elo_history: Vec::new(),
        }
    }
}

impl PlayerStats {
    pub fn new(player_id: UserId, player_name: String) -> Self {
        Self {
            player_id,
            player_name,
            ..Default::default()
        }
    }
    pub fn average_placement(&self) -> f64 {
        if self.games_played == 0 {
            return 0.0;
        }
        let weighted_sum = (1 * self.placements[0]
            + 2 * self.placements[1]
            + 3 * self.placements[2]
            + 4 * self.placements[3]) as f64;
        weighted_sum / self.games_played as f64
    }

    pub fn average_score_change(&self) -> f64 {
        if self.games_played == 0 {
            return 0.0;
        }
        self.total_score_change as f64 / self.games_played as f64
    }

    pub fn generate_scorecard(&self) -> String {
        todo!()
    }
}
