use rand::{distributions::Alphanumeric, Rng};
use crate::*;

pub async fn generate_token() -> String {
    rand::thread_rng()
        .sample_iter(&Alphanumeric)
        .take(TOKEN_LEN)
        .map(char::from)
        .collect()
}

pub async fn generate_id() -> u32 {
    rand::thread_rng()
        .gen_range(ID_MIN_VALUE..ID_MAX_VALUE)
}