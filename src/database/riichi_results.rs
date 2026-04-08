use crate::database::riichi_config::RiichiConfig;
use serde::{Deserialize, Serialize};
use serenity::model::id::UserId;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerResult {
    player_id: UserId,
    player_name: String,
    placement: u32,
    final_score: i32,
    uma_payment: i32,
    oka_payment: i32,
    previous_elo: i32,
}

impl PlayerResult {
    pub fn new(
        player_id: UserId,
        player_name: String,
        placement: u32,
        final_score: i32,
        uma_payment: i32,
        oka_payment: i32,
        previous_elo: i32,
    ) -> Result<Self, ResultError> {
        if player_name.trim().is_empty() {
            return Err(ResultError::EmptyPlayerName);
        }
        if player_name.len() > 32 {
            return Err(ResultError::PlayerNameTooLong(player_name.len()));
        }
        if placement < 1 || placement > 4 {
            return Err(ResultError::InvalidPlacement(placement));
        }
        Ok(Self {
            player_id,
            player_name,
            placement,
            final_score,
            uma_payment,
            oka_payment,
            previous_elo,
        })
    }

    pub fn player_id(&self) -> UserId {
        self.player_id
    }
    pub fn player_name(&self) -> &str {
        &self.player_name
    }
    pub fn placement(&self) -> u32 {
        self.placement
    }
    pub fn final_score(&self) -> i32 {
        self.final_score
    }
    pub fn uma_payment(&self) -> i32 {
        self.uma_payment
    }
    pub fn oka_payment(&self) -> i32 {
        self.oka_payment
    }
    pub fn net_score(&self) -> i32 {
        self.final_score + self.uma_payment + self.oka_payment
    }
    pub fn previous_elo(&self) -> i32 {
        self.previous_elo
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RiichiResults {
    players: [PlayerResult; 4],
}

impl RiichiResults {
    pub fn new(player_results: [PlayerResult; 4]) -> Result<Self, ResultError> {
        let mut placements = [false; 5];
        for player in &player_results {
            let p = player.placement() as usize;
            if placements[p] {
                return Err(ResultError::DuplicatePlacement(player.placement()));
            }
            placements[p] = true;
        }
        let mut ids = Vec::with_capacity(4);
        for player in &player_results {
            let id = player.player_id();
            if ids.contains(&id) {
                return Err(ResultError::DuplicatePlayer(id));
            }
            ids.push(id);
        }
        Ok(Self {
            players: player_results,
        })
    }

    pub fn players_by_placement(&self) -> [&PlayerResult; 4] {
        let mut sorted = [
            &self.players[0],
            &self.players[1],
            &self.players[2],
            &self.players[3],
        ];
        sorted.sort_by_key(|p| p.placement());
        sorted
    }

    pub fn players(&self) -> &[PlayerResult; 4] {
        &self.players
    }

    pub fn validate_with_config(&self, config: &RiichiConfig) -> Result<(), ResultError> {
        let uma = config.uma();
        let oka = config.oka();
        let mut uma_by_placement = [0; 5];
        for (i, &u) in uma.iter().enumerate() {
            uma_by_placement[i + 1] = u;
        }
        
        let total_expected_score = config.starting_score() * 4;
        let mut total_score = 0;
        
        for player in &self.players {
            let expected_uma = uma_by_placement[player.placement() as usize];
            if player.uma_payment() != expected_uma {
                return Err(ResultError::UmaMismatch {
                    placement: player.placement(),
                    expected: expected_uma,
                    got: player.uma_payment(),
                });
            }
            let expected_oka = if player.placement() == 1 { oka } else { 0 };
            if player.oka_payment() != expected_oka {
                return Err(ResultError::OkaMismatch {
                    placement: player.placement(),
                    expected: expected_oka,
                    got: player.oka_payment(),
                });
            }
            total_score += player.final_score();
        }
        if total_score != total_expected_score {
            return Err(ResultError::ScoreMismatch {
                expected: total_expected_score,
                got: total_score,
            });
        }
        Ok(())
    }
}

#[derive(Debug)]
pub enum ResultError {
    EmptyPlayerName,
    PlayerNameTooLong(usize),
    InvalidPlacement(u32),
    DuplicatePlacement(u32),
    DuplicatePlayer(UserId),
    UmaMismatch {
        placement: u32,
        expected: i32,
        got: i32,
    },
    OkaMismatch {
        placement: u32,
        expected: i32,
        got: i32,
    },
    ScoreMismatch {
        expected: i32,
        got: i32,
    },
}

impl std::fmt::Display for ResultError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ResultError::EmptyPlayerName => write!(f, "Player name cannot be empty"),
            ResultError::PlayerNameTooLong(len) => {
                write!(f, "Player name too long: {} characters (max 32)", len)
            }
            ResultError::InvalidPlacement(p) => write!(f, "Invalid placement: {}. Must be 1-4.", p),
            ResultError::DuplicatePlacement(p) => write!(
                f,
                "Duplicate placement: {}. Each placement must be unique.",
                p
            ),
            ResultError::DuplicatePlayer(id) => write!(
                f,
                "Duplicate player: {}. Each player can only appear once.",
                id
            ),
            ResultError::UmaMismatch {
                placement,
                expected,
                got,
            } => write!(
                f,
                "UMA mismatch for placement {}: expected {}, got {}",
                placement, expected, got
            ),
            ResultError::OkaMismatch {
                placement,
                expected,
                got,
            } => write!(
                f,
                "OKA mismatch for placement {}: expected {}, got {}",
                placement, expected, got
            ),
            ResultError::ScoreMismatch { expected, got } => write!(
                f,
                "Score mismatch: expected {}, got {}",
                expected, got
            ),
        }
    }
}

impl std::error::Error for ResultError {}
