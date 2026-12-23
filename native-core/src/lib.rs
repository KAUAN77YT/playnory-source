// Núcleo nativo compartilhável da Playnory.

pub const CORE_VERSION: &str = env!("CARGO_PKG_VERSION");

pub mod supabase_config;

pub mod auth;

pub mod assistant;


pub mod playnory_session_store;



pub mod playnory_auth_session;

pub mod social;
