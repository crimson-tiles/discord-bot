pub mod game_log;
pub mod persistent_data;
pub mod riichi_config;
pub mod riichi_results;
pub mod server_data;

pub use game_log::{GameLogEntry, GameLogError, RiichiType};
pub use persistent_data::PersistentData;
pub use riichi_config::{ConfigError, RiichiConfig};
pub use riichi_results::{PlayerResult, ResultError, RiichiResults};
pub use server_data::{PlayerStats, RegisterError, ServerData};

pub type BoxError = Box<dyn std::error::Error + Send + Sync>;
