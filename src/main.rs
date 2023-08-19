#![feature(proc_macro_hygiene, decl_macro)]

#[macro_use] extern crate rocket;

mod error;
mod structs;
mod routes;
mod utils;
#[cfg(test)] mod tests;

use std::sync::Arc;

use rocket::{fs::FileServer, serde::json::serde_json::{json, self}, tokio::{sync::broadcast::{self, Sender, error::RecvError}, select}, State, Shutdown};
use rocket::error::Error as RocketError;
use rocket_db_pools::Database;

use crate::{structs::*, routes::*};

const STATIC_PATH: &str = "./static";
const TOKEN_LEN: usize = 32;
const CHAT_CHANNEL_CAPACITY: usize = 4096;
const ID_MIN_VALUE: u32 = 100_000_000;
const ID_MAX_VALUE: u32 = 1_000_000_000;
const ALLOW_USER_CREATION: bool = true;

#[rocket::main]
async fn main() -> Result<(), RocketError> {
    dotenv::dotenv().ok();
    
    rocket::build()
        .attach(Chat::init())
        .manage(Arc::new(broadcast::channel:: <Message>(CHAT_CHANNEL_CAPACITY).0))
        .mount("/", routes![auth, create_user, send_chat, websocket])
        .mount("/", FileServer::from(STATIC_PATH))
        .ignite().await?
        .launch().await?;

    Ok(())
}
