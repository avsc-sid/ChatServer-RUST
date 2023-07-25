#![feature(proc_macro_hygiene, decl_macro)]

#[macro_use] extern crate rocket;

mod error;
//#[cfg(test)] mod tests;

use std::{time::Duration, str::FromStr};

use self::error::Error;

use rocket::{fs::FileServer, serde::{Deserialize, Serialize, json::{Json, Value, serde_json::json}}, tokio::time};
use rocket::error::Error as RocketError;
use rocket_db_pools::{sqlx, Database, Connection};
use ws::Message::*;

use rand::{distributions::Alphanumeric, Rng};

const STATIC_PATH: &str = "static";
const TOKEN_LEN: usize = 32;
const ID_MIN_VALUE: u32 = 100_000_000;
const ID_MAX_VALUE: u32 = 1_000_000_000;
const ALLOW_USER_CREATION: bool = true;

type JsonResult = Result<Value, Error>;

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

impl FromStr for ChatRequests {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if let Some(c) = s.chars().next() {
            return match c {
                '0' => Ok(Self::AuthAccepted),
                '1' => Ok(Self::RelayedMessage),
                '2' => Ok(Self::Backtrace),
                '3' => Ok(Self::IsAlive),
                '4' => Ok(Self::UpdateToStart),
                '5' => Ok(Self::ClientAuth),
                '6' => Ok(Self::ClientRelayMessage),
                '7' => Ok(Self::ClientJumpToStart),
                '8' => Ok(Self::ClientLoadMoreMessages),
                _ => Err(())
            };
        }

        Err(())
    }
}

#[derive(Database)]
#[database("main")]
struct Chat(sqlx::SqlitePool);

#[derive(Debug, Clone, Deserialize)]
#[serde(crate = "rocket::serde")]
struct Auth {
    id: i32,
    username: String,
    password: String
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(crate = "rocket::serde")]
struct User {
    #[serde(skip_deserializing)]
    id: i32,
    username: String,
    color: u32,
    password: String,

    #[serde(skip_deserializing)]
    verified: bool,

    #[serde(skip_deserializing)]
    admin: bool
}

#[post("/chat/auth", data = "<auth>")]
async fn auth(mut db: Connection<Chat>, auth: Json<Auth>) -> JsonResult {
    // will compare received details with details stored in database
    let values = sqlx::query!(
        "SELECT username, password FROM user WHERE id = ?",
        auth.id)
        .fetch_optional(&mut *db)
        .await?;

    if let Some(record) = values {
        let (user, pswd) = (record.username, record.password);

        if auth.username != user || auth.password != pswd {
            return Err(Error::Auth);
        }

        let token = loop {
            let token = generate_token().await;

            let duplicates = sqlx::query!(
                "SELECT token FROM tokens WHERE token = ?",
                token
            )
            .fetch_all(&mut *db)
            .await?;

            if duplicates.is_empty() {
                break token;
            }
        };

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

#[post("/chat/user", data = "<user>")]
async fn create_user(mut db: Connection<Chat>, user: Json<User>) -> JsonResult {
    if !ALLOW_USER_CREATION {
        return Err(Error::UserCreation);
    }

    let user_duplicates = sqlx::query!(
        "SELECT username FROM user WHERE username = ?",
        user.username
    )
    .fetch_all(&mut *db)
    .await?;

    if user_duplicates.is_empty() {
        return Err(Error::DuplicateUser)
    }

    let id = loop {
        let id = generate_id().await;

        let duplicates = sqlx::query!(
            "SELECT id FROM user WHERE id = ?",
            id
        )
        .fetch_all(&mut *db)
        .await?;

        if duplicates.is_empty() {
            break id;
        }
    };

    sqlx::query!(
        "INSERT INTO user VALUES (?, ?, ?, ?, 0, 0)",
        id, user.username, user.color, user.password
    )
    .execute(&mut *db)
    .await?;

    Ok(json!({
        "status": 200,
        "message": "Created user successfully",
        "id": id
    }))
}

#[get("/chat/ws")]
async fn websocket(ws: ws::WebSocket) -> ws::Stream!['static] {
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

async fn generate_id() -> u32 {
    rand::thread_rng()
        .gen_range(ID_MIN_VALUE..ID_MAX_VALUE)
}

#[rocket::main]
async fn main() -> Result<(), RocketError> {
    rocket::build()
        .attach(Chat::init())
        .mount("/", routes![auth, create_user, websocket])
        .mount("/", FileServer::from(STATIC_PATH))
        .ignite().await?
        .launch().await?;

    Ok(())
}
