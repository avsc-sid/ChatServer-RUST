use rocket::{serde::json::Json, futures::StreamExt, http::{CookieJar, Cookie, SameSite}, fs::NamedFile, time::{OffsetDateTime, Duration}, response::Redirect, Either};
use rocket_db_pools::Connection;
use ws::Message::*;
use sha2::{Sha512, Digest};

use crate::{*, structs::*, error::Error, utils::*};

#[post("/auth", data = "<auth>")]
pub async fn auth(mut db: Connection<Chat>, jar: &CookieJar<'_>, mut auth: String) -> JsonResult {
    if auth.len() <= 1 {
        return Err(Error::NotFound);
    }

    let data = auth.remove(0);

    match AuthRequests::from(data) {
        AuthRequests::RequestSalt => {
            let values = sqlx::query!(
                "SELECT salt FROM user WHERE username = ?;",
                auth) // first char has already been removed, all chars afterwards will be the username
                .fetch_optional(&mut *db)
                .await?;
                
            if let Some(record) = values {
                let salt = record.salt;
    
                Ok(json!({
                    "status": 200,
                    "salt": salt 
                }))
            } else {
                Err(Error::NotFound)
            }
        },
        AuthRequests::GenerateToken => {
            let json_data = serde_json::from_str::<Auth>(auth.as_str())?;

            // will compare received details with details stored in database
            let values = sqlx::query!(
                "SELECT password, id FROM user WHERE username = ?;",
                json_data.username)
                .fetch_optional(&mut *db)
                .await?;

            if let Some(record) = values {
                let (pswd, id): (Vec<u8>, _) = (record.password, record.id);
                let pswd: String = {
                    let mut string = String::new();

                    for c in pswd {
                        for i in u8_to_hex_string(&c) {
                            string.push(i);
                        }
                    }
                    string
                };

                let hashed_sent_pswd = Sha512::digest(json_data.password.as_bytes());
                let hashed_sent_pswd = format!("{:x}", hashed_sent_pswd);
                
                if hashed_sent_pswd != pswd {
                    println!("{} : {}", hashed_sent_pswd, pswd);
                    return Err(Error::Auth);
                }

                let token = loop {
                    let token = generate_token().await;

                    let query = sqlx::query!(
                        "SELECT COUNT(token) as count FROM token WHERE token = ?;",
                        token
                    )
                    .fetch_one(&mut *db)
                    .await?;

                    if query.count == 0 {
                        break token;
                    }
                };

                sqlx::query!("INSERT INTO token
                VALUES (?, ?, unixepoch())",
                    token, id
                )
                .execute(&mut *db)
                .await?;
                
                jar.add_private(
                    Cookie::build("token", token.clone())
                        //.domain("skyclan.us.to")
                        .path("/")
                        .secure(true)
                        .http_only(true)
                        .expires(OffsetDateTime::now_utc() + Duration::days(30))
                        .same_site(SameSite::Strict)
                        .finish()
                );

                Ok(json!({
                    "status": 200,
                    "token": token
                }))
            } else {
                Err(Error::NotFound)
            }
        },
        AuthRequests::None => Err(Error::NotFound)
    }
}

#[get("/chat.html")]
pub async fn send_chat(mut db: Connection<Chat>, jar: &CookieJar<'_>) -> Result<Either<NamedFile, Redirect>, Error> {
    let token = jar.get_private("token");

    if token.is_none() {
        return Ok(
            Either::Right(Redirect::to(uri!("/auth.html?redirectTo=chat.html"))
        ));
    }

    let token = token.unwrap();
    let token_value = token.value();

    let record = sqlx::query!(
        "SELECT COUNT(token) AS count FROM token WHERE token = ?;",
        token_value
    )
    .fetch_one(&mut *db)
    .await?;

    if record.count != 1 {
        Ok(
            Either::Right(Redirect::to(uri!("/auth.html?redirectTo=chat.html"))
        ))
    } else {
        Ok(
            Either::Left(NamedFile::open(format!("{}/chat.html", STATIC_PATH)).await?
        ))
    }
} 

#[post("/chat/user", data = "<user>")]
pub async fn create_user(mut db: Connection<Chat>, user: Json<User>) -> JsonResult {
    //TODO: dont handle this here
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
        "INSERT INTO user VALUES (?, ?, ?, ?, ?, 0)",
        id, user.username, user.color, user.password, "TODO GENERATE SALT"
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
pub async fn websocket(ws: ws::WebSocket, queue: &State<Arc<Sender<Message>>>, mut end: Shutdown) -> ws::Stream!['static] {
    let mut rx = queue.subscribe();
    let tx = Arc::clone(queue);

    ws::Stream! { ws =>
        let mut ws = ws;

        loop {
            select! {
                // responding to the client
                msg = ws.next() => match msg {
                    Some(Ok(message)) => match message {
                        // removed first char from t, will be able to deserialize json later
                        Text(mut t) => match ChatRequests::from(t.remove(0)) {
                            ChatRequests::ClientRelayMessage => {
                                if let Ok(m) = serde_json::from_str::<Message>(t.as_str()) {
                                    let _ = tx.send(m);
                                }
                            },
                            _ => continue
                        }
                        Close(_) => break,
                        _ => continue,

                    },
                    _ => continue
                },
                // sending messages to each receiver (client)
                msg = rx.recv() => match msg {
                    Ok(msg) => {
                        yield match serde_json::to_string(&msg) {
                            Ok(s) => format!("1{}", s).into(),
                            Err(_) => break,
                        };        
                    },
                    Err(RecvError::Closed) => break,
                    Err(RecvError::Lagged(_)) => continue,
                },
                _ = &mut end => break,
            };
        }
    }
}
