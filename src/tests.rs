use std::sync::Arc;

use chrono::Local;
use rand::{thread_rng, Rng};
use rocket::{local::asynchronous::Client, Rocket, Build, tokio::{sync::broadcast, self}, fs::FileServer, http::Status};
use rocket_db_pools::Database;

use crate::{structs::{Chat, Message}, routes::*, *, error::Error, utils::{generate_id, generate_token}};

#[rocket::async_test]
async fn static_files() -> Result<(), Error> {
    let client = Client::tracked(rocket()).await?;
    let (req1, req2) = tokio::join!(client.get("/index.html").dispatch(), client.get("/").dispatch());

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
    let (tx, mut rx) = broadcast::channel(CHAT_CHANNEL_CAPACITY);

    let mut rng = thread_rng();
    let mut messages: Vec<Message> = vec![];

    for _ in 0..50 {
        messages.push(Message {
            id: generate_id().await,
            author: generate_id().await,
            timestamp: Local::now().timestamp_millis(),
            content: generate_token().await, // token is just like a random string,
            replied_to: match rng.gen_bool(0.5) {
                true => Some(generate_id().await),
                false => None
            }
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
        .manage(Arc::new(broadcast::channel::<Message>(CHAT_CHANNEL_CAPACITY).0))
        .mount("/", routes![auth, create_user, send_chat, websocket])
        .mount("/", FileServer::from(STATIC_PATH))
}