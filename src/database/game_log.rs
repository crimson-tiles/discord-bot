use crate::database::riichi_config::RiichiConfig;
use crate::database::riichi_results::{ResultError, RiichiResults};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(
    Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, poise::ChoiceParameter,
)]
pub enum RiichiType {
    Hanchan,
    #[name = "East Only"]
    EastOnly,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameLogEntry {
    date: DateTime<Utc>,
    game_type: RiichiType,
    config: RiichiConfig,
    results: RiichiResults,
}

impl GameLogEntry {
    pub fn new(
        date: DateTime<Utc>,
        game_type: RiichiType,
        config: RiichiConfig,
        results: RiichiResults,
    ) -> Result<Self, GameLogError> {
        if let Err(e) = results.validate_with_config(&config) {
            return Err(GameLogError::InvalidResults(e));
        }
        Ok(Self {
            date,
            game_type,
            config,
            results,
        })
    }

    pub fn date(&self) -> DateTime<Utc> {
        self.date
    }

    pub fn game_type(&self) -> RiichiType {
        self.game_type
    }

    pub fn config(&self) -> &RiichiConfig {
        &self.config
    }

    pub fn results(&self) -> &RiichiResults {
        &self.results
    }
}

#[derive(Debug)]
pub enum GameLogError {
    InvalidResults(ResultError),
}

impl std::fmt::Display for GameLogError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GameLogError::InvalidResults(e) => write!(f, "Invalid results: {}", e),
        }
    }
}

impl std::error::Error for GameLogError {}
