#![feature(proc_macro_hygiene, decl_macro)]

#[macro_use] extern crate rocket;

use rocket::fs::{NamedFile, FileServer};
use rocket_db_pools::{sqlx, Database, Connection};

#[derive(Database)]
#[database("main")]
struct Chat(sqlx::SqlitePool);

#[get("/")]
async fn index() -> Result<NamedFile, std::io::Error> {
    NamedFile::open("static/index.html").await
}

#[post("/auth/<user>/<pswd>")]
async fn auth(mut db: Connection<Chat>, user: &str, pswd: &str) -> Result<(), std::io::Error> {
    let values = sqlx::query!("SELECT username, password FROM user WHERE id = ?",
        user);

    Ok(())
}

#[rocket::main]
async fn main() -> Result<(), rocket::Error> {

    rocket::build()
        .attach(Chat::init())
        .mount("/", routes![index, auth])
        .mount("/", FileServer::from("static"))
        .ignite().await?
        .launch().await?;

    Ok(())
}