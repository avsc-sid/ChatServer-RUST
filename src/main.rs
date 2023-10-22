#![feature(proc_macro_hygiene, decl_macro)]

#[macro_use]
extern crate rocket;

mod error;
mod routes;
mod structs;
#[cfg(test)]
mod tests;
mod utils;

use std::sync::Arc;

use rocket::error::Error as RocketError;
use rocket::{
    fs::FileServer,
    serde::json::serde_json::{self, json},
    tokio::{
        select,
        sync::broadcast::{self, error::RecvError, Sender},
    },
    Shutdown, State,
};
use rocket_db_pools::Database;

use crate::{routes::*, structs::*};

#[rocket::main]
async fn main() -> Result<(), RocketError> {
    dotenv::dotenv().ok();

    let config = Config::init();
    let static_path = config.static_path.to_owned();

    rocket::build()
        .attach(Chat::init())
        .manage(Arc::new(
            broadcast::channel::<ChatRequestsWithType>(config.chat_channel_capacity).0,
        ))
        .manage(config)
        .mount(
            "/",
            routes![
                admin,
                admin_page,
                auth,
                auth_page,
                each_members_page,
                logout_page,
                members_page,
                register_page,
                send_chat,
                websocket,
            ],
        )
        .mount("/", FileServer::from(static_path))
        .register("/", catchers![internal_error, not_found])
        .ignite()
        .await?
        .launch()
        .await?;

    Ok(())
}
