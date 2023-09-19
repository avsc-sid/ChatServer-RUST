use std::sync::Arc;

use lazy_static::lazy_static;
use rand::{thread_rng, Rng};
use rocket::{
    fs::FileServer,
    http::Status,
    local::asynchronous::Client,
    time::OffsetDateTime,
    tokio::{self, sync::broadcast},
    Build, Rocket,
};
use rocket_db_pools::Database;

use crate::{
    error::Error,
    routes::*,
    structs::{Chat, Message},
    *,
};

lazy_static! {
    static ref CONFIG: Config = Config::init();
}

#[rocket::async_test]
async fn static_files() -> Result<(), Error> {
    let client = Client::tracked(rocket()).await?;
    let (req1, req2) = tokio::join!(
        client.get("/index.html").dispatch(),
        client.get("/").dispatch()
    );

    assert_eq!(req1.status(), req2.status());
    assert_eq!(req1.status(), Status::Ok);
    assert_eq!(req1.content_type(), req2.content_type());

    let (s1, s2) = tokio::join!(req1.into_string(), req2.into_string());

    assert_eq!(s1, s2);

    Ok(())
}

#[rocket::async_test]
async fn messages() -> Result<(), Error> {
    let mut message_counter = 0;
    let (tx, mut rx) = broadcast::channel(CONFIG.chat_channel_capacity);

    let mut rng = thread_rng();
    let mut messages: Vec<Message> = vec![];

    for _ in 0..50 {
        messages.push(Message {
            id: CONFIG.generate_id(),
            author_id: CONFIG.generate_id(),
            author_name: CONFIG.generate_token(),
            author_color: rng.gen(),
            timestamp: OffsetDateTime::now_utc().unix_timestamp(),
            content: CONFIG.generate_token(),
            replied_to: match rng.gen_bool(0.5) {
                true => Some(CONFIG.generate_id()),
                false => None,
            },
        });
    }

    assert_eq!(messages.len(), 50);

    let receiving = tokio::spawn(async move {
        while rx.recv().await.is_ok() {
            message_counter += 1;
        }

        assert_eq!(message_counter, 50);
    });

    let sending = tokio::spawn(async move {
        messages.into_iter().for_each(|msg| {
            let _ = tx.send(msg);
        });
    });

    let _ = tokio::join!(receiving, sending);

    Ok(())
}

fn rocket() -> Rocket<Build> {
    rocket::build()
        .attach(Chat::init())
        .manage(Arc::new(
            broadcast::channel::<Message>(CONFIG.chat_channel_capacity).0,
        ))
        .mount("/", routes![auth, logout_page, send_chat, websocket])
        .mount("/", FileServer::from(CONFIG.static_path.clone()))
}
