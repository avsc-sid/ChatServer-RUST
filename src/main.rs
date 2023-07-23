#![feature(proc_macro_hygiene, decl_macro)]

#[macro_use] extern crate rocket;

mod error;
use std::time::Duration;

use self::error::Error;

use rocket::{fs::FileServer, serde::{Deserialize, Serialize, json::{Json, Value, serde_json::json}}, tokio::time};
use rocket::error::Error as RocketError;
use rocket_db_pools::{sqlx, Database, Connection};
use ws::Message::*;

use rand::{distributions::Alphanumeric, Rng};

const STATIC_PATH: &str = "static";
const TOKEN_LEN: usize = 32;

// websocket stuff
enum ChatRequests {
    AuthAccepted,
    RelayedMessage,
    Backtrace,
    IsAlive,
    UpdateToStart,
    ClientAuth,
    ClientRelayMessage,
    ClientJumpToStart,
    ClientLoadMoreMessages
}

#[derive(Database)]
#[database("main")]
struct Chat(sqlx::SqlitePool);

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(crate = "rocket::serde")]
struct Auth {
    id: i32,
    user: String,
    pswd: String
}

#[post("/chat/auth", data = "<auth>")]
async fn auth(mut db: Connection<Chat>, auth: Json<Auth>) -> Result<Value, Error> {
    // will compare received details with details stored in database
    let values = sqlx::query!(
        "SELECT username, password FROM user WHERE id = ?",
        auth.id)
        .fetch_optional(&mut *db)
        .await?;

    if let Some(record) = values {
        let (user, pswd) = (record.username, record.password);

        if auth.user != user || auth.pswd != pswd {
            return Err(Error::Auth);
        }

        let token = generate_token().await;

        sqlx::query!("INSERT INTO tokens VALUES (?, ?)",
            token, auth.id
        )
        .execute(&mut *db)
        .await?;
        
        Ok(json!({
            "status": 200,
            "token": token
        }))
    } else {
        Err(Error::NotFound)
    }
}

#[get("/chat/ws")]
fn websocket(ws: ws::WebSocket) -> ws::Stream!['static] {
    let mut interval = time::interval(Duration::from_millis(50));

    ws::Stream! { ws =>

        // responding to the client
        for await message in ws {
            match message? {
                Text(_) => todo!(),
                Binary(_) => todo!(),
                Ping(_) => yield "iamalsoalive".into(),
                Pong(_) => todo!(),
                Close(_) => todo!(),
                Frame(_) => todo!(),
            }
        }

        loop {
            interval.tick().await;

            // for sending msgs to the client
            todo!()
        }
    }
}

async fn generate_token() -> String {
    rand::thread_rng()
        .sample_iter(&Alphanumeric)
        .take(TOKEN_LEN)
        .map(char::from)
        .collect()
}

#[rocket::main]
async fn main() -> Result<(), RocketError> {
    rocket::build()
        .attach(Chat::init())
        .mount("/", routes![auth, websocket])
        .mount("/", FileServer::from(STATIC_PATH))
        .ignite().await?
        .launch().await?;

    Ok(())
}
