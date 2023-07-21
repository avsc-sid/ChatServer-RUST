#![feature(proc_macro_hygiene, decl_macro)]

#[macro_use] extern crate rocket;

use rocket::{fs::FileServer, serde::{Deserialize, Serialize, json::Json}, http::Status};
use rocket::error::Error as RocketError;
use rocket_db_pools::{sqlx, Database, Connection};
use rand::{distributions::Alphanumeric, Rng};

const STATIC_PATH: &str = "static";
const TOKEN_LEN: usize = 32;

// websocket stuff
enum ChatRequests {
    AUTH_ACCEPTED,
    RELAYED_MESSAGE,
    BACKTRACE,
    IS_ALIVE,
    UPDATE_TO_START,
    CLIENT_AUTH,
    CLIENT_RELAY_MESSAGE,
    CLIENT_JUMP_TO_START,
    CLIENT_LOAD_MORE_MESSAGES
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
async fn auth(mut db: Connection<Chat>, auth: Json<Auth>) -> Result<String, Status> {
    // will compare received details with details stored in database
    let values = sqlx::query!(
        "SELECT username, password FROM user WHERE id = ?",
        auth.id)
        .fetch_optional(&mut *db)
        .await;

    match values {
        Ok(record) => match record {
            Some(r) => {
                let (user, pswd) = (r.username, r.password);

                if auth.user != user || auth.pswd != pswd {
                    return Err(Status::Forbidden);
                }

                let token = generate_token().await;

                let sqlx_request = sqlx::query!("INSERT INTO tokens VALUES (?, ?)",
                    token, auth.id
                )
                .execute(&mut *db)
                .await;

                if sqlx_request.is_err() {
                    return Err(Status::InternalServerError);
                }

                Ok(token)
            },
            None => Err(Status::NotFound)
        },
        Err(_) => Err(Status::InternalServerError)
    }
}

// my stupid test script
#[get("/chat/ws")]
fn websocket_idk(ws: ws::WebSocket) -> ws::Stream!['static] {
    ws::Stream! { ws =>
        for await message in ws {
            yield "Smoke".into();
            if message == ws::Message::Text {
                println!(message);
            }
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
        .mount("/", routes![auth])
        .mount("/", FileServer::from(STATIC_PATH))
        .ignite().await?
        .launch().await?;

    Ok(())
}
