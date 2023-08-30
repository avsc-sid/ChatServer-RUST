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

#[rocket::main]
async fn main() -> Result<(), RocketError> {
    dotenv::dotenv().ok();

    let config = Config::init();
    let static_path = config.static_path.to_owned();
    
    rocket::build()
        .attach(Chat::init())
        .manage(Arc::new(broadcast::channel:: <Message>(config.chat_channel_capacity).0))
        .manage(config)
        .mount("/", routes![admin, admin_page, auth, auth_page, each_members_page, logout_page, 
               members_page, register_page, send_chat, websocket])
        .mount("/", FileServer::from(static_path))
        .ignite().await?
        .launch().await?;

    Ok(())
}
