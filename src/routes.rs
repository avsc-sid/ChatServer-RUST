use rocket::{serde::json::Json, futures::StreamExt};
use rocket_db_pools::Connection;
use ws::Message::*;
use sha2::Sha512;
use tinyjson::{JsonParseError, JsonValue};

use crate::{*, structs::*, error::Error, utils::*};

#[post("/auth", data = "<auth>")]
pub async fn auth(mut db: Connection<Chat>, auth: &str) -> String {
    let mut hasher = Sha512::new();
    let data = auth.chars().next().as_str(); // removes the request type char
    // first, figure out what kind of request it is
    if string.char_at(0) == AuthRequests::RequestSalt {
        let query_results = sqlx::query!(
            "SELECT salt FROM user WHERE username = ?;",
            data)
            .fetch_optional(&mut *db)
            .await?;
            
        if let Some(record) = values {
            let salt = record.salt;
            
            //TODO: is this correct?
            if !salt {
                return Err(Error::Auth);
            }

            Ok(json!({
                "status": 200,
                "salt": salt 
            }))
        }
    } else if string.char_at(0) == AuthRequests::GenerateToken {
        // will compare received details with details stored in database
        let json_data: JsonValue = auth.parse()?;
        let values = sqlx::query!(
            "SELECT password, id FROM user WHERE username = ?;",
            json_data.username)
            .fetch_optional(&mut *db)
            .await?;

        if let Some(record) = values {
            let (pswd, id) = (record.password, record.id);

            //TODO: hash this before checking
            if json_data.password != pswd {
                return Err(Error::Auth);
            }

            let token = loop {
                let token = generate_token().await;

                let duplicates = sqlx::query!(
                    "SELECT token FROM token WHERE token = ?",
                    token
                )
                .fetch_all(&mut *db)
                .await?;

                if duplicates.is_empty() {
                    break token;
                }
            };

            sqlx::query!("INSERT INTO token
             VALUES (?, ?)",
                token, id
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
    } else {
        Err(Error::NotFound)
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
