use crate::database::riichi_config::RiichiConfig;
use crate::database::{RiichiType, game_log::GameLogEntry};
use serde::{Deserialize, Serialize};
use serenity::model::id::UserId;
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerData {
    pub default_config: RiichiConfig,
    pub game_log: Vec<GameLogEntry>,
    pub player_registry: HashMap<UserId, String>,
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
        self.player_registry
            .insert(user_id, trimmed_name.to_string());
        Ok(())
    }

    pub fn get_player_name(&self, user_id: UserId) -> Option<&str> {
        self.player_registry.get(&user_id).map(|s| s.as_str())
    }

    pub fn is_registered(&self, user_id: UserId) -> bool {
        self.player_registry.contains_key(&user_id)
    }

    pub fn add_game(&mut self, entry: GameLogEntry) {
        self.game_log.push(entry);
    }

    pub fn player_stats(&self, player_id: UserId) -> PlayerStats {
        let mut player_name = self
            .get_player_name(player_id)
            .unwrap_or("Unknown")
            .to_string();

        let mut stats = PlayerStats {
            player_id,
            player_name: String::new(),
            games_played: 0,
            placements: [0; 4],
            total_score_change: 0,
        };

        for entry in &self.game_log {
            for player in entry.results().players() {
                if player.player_id() == player_id {
                    // Update name from history if we don't have a registry name
                    if player_name == "Unknown" {
                        player_name = player.player_name().to_string();
                    }
                    stats.games_played += 1;
                    let placement = (player.placement() - 1) as usize;
                    if placement < 4 {
                        stats.placements[placement] += 1;
                    }
                    stats.total_score_change += player.net_score();
                }
            }
        }
        stats.player_name = player_name;
        stats
    }
}

impl Default for ServerData {
    fn default() -> Self {
        let uma = [15, 5, -5, -15];
        let mut weights = HashMap::new();
        weights.insert(RiichiType::Hanchan, 1.0);
        weights.insert(RiichiType::EastOnly, 0.5);

        let config = RiichiConfig::new(uma, 0, 25_000, 30_000, weights)
            .expect("Default config should be valid");
        Self::new(config)
    }
}

#[derive(Debug)]
pub enum RegisterError {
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
        }
    }
}

impl std::error::Error for RegisterError {}

pub struct PlayerStats {
    pub player_id: UserId,
    pub player_name: String,
    pub games_played: u32,
    pub placements: [u32; 4],
    pub total_score_change: i32,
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
