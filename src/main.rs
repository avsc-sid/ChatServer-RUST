#![feature(proc_macro_hygiene, decl_macro)]

#[macro_use] extern crate rocket;

use rocket::{fs::{NamedFile, FileServer}, serde::{Deserialize, Serialize, json::Json}, http::Status};
use rocket::error::Error as RocketError;
use rocket_db_pools::{sqlx, Database, Connection};
use rand::{distributions::Alphanumeric, Rng};

#[derive(Database)]
#[database("main")]
struct Chat(sqlx::SqlitePool);

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(crate = "rocket::serde")]
struct Auth {
    id: String,
    user: String,
    pswd: String
}

#[get("/")]
async fn index() -> std::result::Result<NamedFile, std::io::Error> {
    // make "/" an alias for "/index.html"
    NamedFile::open("static/index.html").await
}

#[post("/chat/auth", data = "<auth>")]
async fn auth(mut db: Connection<Chat>, auth: Json<Auth>) -> Result<String, Status> {
    // query the database for the values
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

                // return a random token
                Ok(rand::thread_rng()
                   .sample_iter(&Alphanumeric)
                   .take(7)
                   .map(char::from)
                   .collect())
            },
            None => Err(Status::NotFound)
        },
        Err(_) => Err(Status::InternalServerError)
    }
}

#[rocket::main]
async fn main() -> Result<(), RocketError> {
    rocket::build()
        .attach(Chat::init())
        .mount("/", routes![index])
        .mount("/", FileServer::from("static"))
        .ignite().await?
        .launch().await?;

    Ok(())
}
