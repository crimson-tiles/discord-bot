use crate::database::RiichiType;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Game configuration settings
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RiichiConfig {
    /// UMA payments for [1st, 2nd, 3rd, 4th] placements
    uma: [i32; 4],
    /// Starting point score for players
    starting_score: i32,
    /// Target score to reach (typically equals starting_score)
    target_score: i32,
    /// Weights for different game types (e.g., "south" -> 1.0, "east" -> 0.5)
    game_type_weights: HashMap<RiichiType, f64>,
}

impl RiichiConfig {
    pub fn new(
        uma: [i32; 4],
        starting_score: i32,
        target_score: i32,
        game_type_weights: HashMap<RiichiType, f64>,
    ) -> Result<Self, ConfigError> {
        if uma.iter().sum::<i32>() != 0 {
            return Err(ConfigError::UmaNotZeroSum(uma.iter().sum()));
        }
        if starting_score <= 0 {
            return Err(ConfigError::InvalidStartingScore(starting_score));
        }
        if target_score < starting_score {
            return Err(ConfigError::InvalidTargetScore {
                target: target_score,
                starting: starting_score,
            });
        }
        if game_type_weights.is_empty() {
            return Err(ConfigError::EmptyGameTypeWeights);
        }
        if !game_type_weights.values().any(|&w| w > 0.0) {
            return Err(ConfigError::NoPositiveWeights);
        }
        for (gtype, &weight) in &game_type_weights {
            if weight < 0.0 {
                return Err(ConfigError::NegativeWeight(*gtype));
            }
        }
        Ok(Self {
            uma,
            starting_score,
            target_score,
            game_type_weights,
        })
    }

    pub fn uma(&self) -> [i32; 4] {
        self.uma
    }

    pub fn oka(&self) -> i32 {
        (self.target_score - self.starting_score) * 4
    }
    pub fn starting_score(&self) -> i32 {
        self.starting_score
    }
    pub fn target_score(&self) -> i32 {
        self.target_score
    }
    pub fn game_type_weights(&self) -> &HashMap<RiichiType, f64> {
        &self.game_type_weights
    }
}

#[derive(Debug)]
pub enum ConfigError {
    UmaNotZeroSum(i32),
    InvalidStartingScore(i32),
    InvalidTargetScore { target: i32, starting: i32 },
    EmptyGameTypeWeights,
    NoPositiveWeights,
    NegativeWeight(RiichiType),
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConfigError::UmaNotZeroSum(sum) => write!(f, "UMA must sum to 0, but sums to {}", sum),
            ConfigError::InvalidStartingScore(score) => {
                write!(f, "Starting score must be positive, got {}", score)
            }
            ConfigError::InvalidTargetScore { target, starting } => write!(
                f,
                "Target score ({}) must be >= starting score ({})",
                target, starting
            ),
            ConfigError::EmptyGameTypeWeights => write!(f, "Game type weights cannot be empty"),
            ConfigError::NoPositiveWeights => {
                write!(f, "At least one game type weight must be positive")
            }
            ConfigError::NegativeWeight(game_type) => {
                write!(f, "Game type '{:#?}' has negative weight", game_type)
            }
        }
    }
}

impl std::error::Error for ConfigError {}
