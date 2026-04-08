use crate::database::riichi_config::RiichiConfig;
use crate::database::{RiichiType, game_log::GameLogEntry};
use serde::{Deserialize, Serialize};
use serenity::model::id::GuildId;
use serenity::model::id::UserId;
use std::collections::HashMap;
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
    pub game_log: Vec<GameLogEntry>,
    #[serde(default)]
    pub player_registry: HashMap<UserId, PlayerStats>,
}

impl ServerData {
    pub fn new(default_config: RiichiConfig) -> Self {
        Self {
            default_config,
            game_log: Vec::new(),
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
        self.player_registry.insert(
            user_id,
            PlayerStats {
                player_id: user_id,
                player_name: trimmed_name.to_string(),
                games_played: 0,
                placements: [0; 4],
                total_score_change: 0,
                elo: 0,
            },
        );
        Ok(())
    }

    pub fn get_player_name(&self, user_id: UserId) -> Option<&str> {
        self.player_registry
            .get(&user_id)
            .map(|s| s.player_name.as_str())
    }

    pub fn is_registered(&self, user_id: UserId) -> bool {
        self.player_registry.contains_key(&user_id)
    }

    pub fn add_game(&mut self, entry: GameLogEntry) -> HashMap<UserId, f64> {
        let mut current_elos = HashMap::new();
        let target = entry.config().target_score() as f64;

        for player in entry.results().players() {
            let stats = self
                .player_registry
                .entry(player.player_id())
                .or_insert_with(|| PlayerStats {
                    player_id: player.player_id(),
                    player_name: player.player_name().to_string(),
                    games_played: 0,
                    placements: [0; 4],
                    total_score_change: 0,
                    elo: 1500.0,
                });
            current_elos.insert(player.player_id(), stats.elo);
        }

        let mut adjusted_pts = HashMap::new();
        let players = entry.results().players();

        for player in players {
            let mut total_opponent_elo = 0.0;
            for opponent in players {
                if opponent.player_id() != player.player_id() {
                    total_opponent_elo += current_elos[&opponent.player_id()];
                }
            }
            let avg_opponent_elo = total_opponent_elo / 3.0;
            let my_elo = current_elos[&player.player_id()];

            let mut factor = (avg_opponent_elo / my_elo).sqrt();
            factor = factor.max(0.5).min(2.0);

            let raw_pts = player.final_score() as f64 + player.oka_payment() as f64;
            let end_score = (raw_pts - target) / 1000.0 + player.uma_payment() as f64;

            let mut adj = if end_score >= 0.0 {
                end_score * factor
            } else {
                end_score / factor
            };
            adj = adj.clamp(-60.0, 60.0);

            adjusted_pts.insert(player.player_id(), adj);
        }

        for player in players {
            let stats = self.player_stats.get_mut(&player.player_id()).unwrap();
            stats.games_played += 1;
            stats.placements[(player.placement() - 1) as usize] += 1;
            stats.total_score_change += player.net_score();
            stats.elo += adjusted_pts[&player.player_id()];
        }
        // add game to log
        self.game_log.push(entry);
        adjusted_pts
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
            .unwrap_or_else(|| PlayerStats {
                player_id,
                player_name: player_name.to_string(),
                games_played: 0,
                placements: [0; 4],
                total_score_change: 0,
                elo: 1500.0,
            }))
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
}

impl PlayerStats {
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
}
