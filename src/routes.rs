use rocket::{
    fs::NamedFile,
    futures::StreamExt,
    http::{Cookie, CookieJar, SameSite},
    response::{content::RawHtml, Redirect},
    serde::json::Value,
    time::{Duration, OffsetDateTime},
    Either,
};
use rocket_db_pools::Connection;
use sha2::{Digest, Sha512};
use ws::Message::*;

use crate::{error::Error, structs::*, utils::*, *};

#[post("/auth", data = "<auth>")]
pub async fn auth(
    mut db: Connection<Chat>,
    config: &State<Config>,
    jar: &CookieJar<'_>,
    mut auth: String,
) -> JsonResult {
    if auth.len() <= 1 && auth != (AuthRequests::Logout as u8).to_string() {
        return Err(Error::NotFound);
    }

    let data = auth.remove(0);

    match AuthRequests::from(data) {
        AuthRequests::RequestSalt => {
            let values = sqlx::query!("SELECT salt FROM user WHERE username = ?;", auth) // first char has already been removed, all chars afterwards will be the username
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
        }
        AuthRequests::GenerateToken => {
            let json_data = serde_json::from_str::<Auth>(auth.as_str())?;

            // will compare received details with details stored in database
            let values = sqlx::query!(
                "SELECT password, id, status FROM user WHERE username = ?;",
                json_data.username
            )
            .fetch_optional(&mut *db)
            .await?;

            if let Some(record) = values {
                let (pswd, id, status): (Vec<u8>, _, _) =
                    (record.password, record.id, record.status);

                if status == 0 {
                    return Err(Error::Auth);
                }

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
                    return Err(Error::Auth);
                }

                let token = loop {
                    let token = config.generate_token();

                    if !db_exists!(token: token, db) {
                        break token;
                    }
                };

                sqlx::query!(
                    "INSERT INTO token
                VALUES (?, ?, unixepoch())",
                    token,
                    id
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
                        .finish(),
                );

                Ok(json!({
                    "status": 200,
                    "token": token
                }))
            } else {
                Err(Error::NotFound)
            }
        }
        AuthRequests::Register => {
            if !config.allow_user_creation {
                return Err(Error::UserCreation);
            }
            let user = serde_json::from_str::<User>(auth.as_str())?;
            let username = format!("{}kit", user.username);

            if db_exists!(username: username, db) {
                return Err(Error::UserCreation);
            }

            // generate a unique ID
            let id = loop {
                let id = config.generate_id();

                if !db_exists!(id: id, db) {
                    break id;
                }
            };

            let hashed_password = Sha512::digest(user.password.as_bytes()).to_vec();

            sqlx::query!(
                "INSERT INTO user VALUES (?, ?, ?, ?, ?, ?, ?)",
                id,
                username,
                user.color,
                hashed_password,
                user.salt,
                UserStatus::Unauthorized as u8,
                user.description
            )
            .execute(&mut *db)
            .await?;

            Ok(json!({
                "status": 200,
                "message": "Created user successfully",
                "id": id
            }))
        }
        AuthRequests::Logout => {
            jar.remove_private(Cookie::named("token"));

            Ok(json!({
                "status": 200,
                "message": "Logged out of user successfully",
            }))
        }
        AuthRequests::None => Err(Error::NotFound),
    }
}

// admin endpoint to modify user table
#[post("/admin", data = "<data>")]
pub async fn admin(
    mut db: Connection<Chat>,
    jar: &CookieJar<'_>,
    config: &State<Config>,
    mut data: String,
) -> JsonResult {
    if !is_admin!(db, jar) && data.len() <= 1 {
        return Err(Error::NotFound);
    }

    let request = data.remove(0);

    match AdminRequests::from(request) {
        AdminRequests::Update => {
            let json_data: Value = serde_json::from_str(data.as_str())?;

            // we get with the id as the key and a json with the user inside
            if let Some(json) = json_data.as_object() {
                for (key, value) in json {
                    let user_id: u32 = key.parse()?;

                    let hashed_pswd = if let Some(pswd) = value.get("password") {
                        let hashed = Sha512::digest(pswd.as_str().unwrap_or("").as_bytes());
                        format!("{:x}", hashed)
                    } else {
                        "".to_string()
                    };

                    if let Some(v) = value.get("username") {
                        if let Some(s) = v.as_str() {
                            sqlx::query!(
                                "UPDATE user SET username = ? WHERE id = ?",
                                s, user_id
                            )
                            .execute(&mut *db)
                            .await?;
                        }
                    }

                    if let Some(v) = value.get("color") {
                        if let Some(s) = v.as_i64() {
                            sqlx::query!(
                                "UPDATE user SET color = ? WHERE id = ?",
                                s, user_id
                            )
                            .execute(&mut *db)
                            .await?;
                        }
                    }

                    if let Some(v) = value.get("status") {
                        if let Some(s) = v.as_i64() {
                            sqlx::query!(
                                "UPDATE user SET status = ? WHERE id = ?",
                                s, user_id
                            )
                            .execute(&mut *db)
                            .await?;
                        }
                    }

                    if let Some(v) = value.get("description") {
                        if let Some(s) = v.as_str() {
                            sqlx::query!(
                                "UPDATE user SET description = ? WHERE id = ?",
                                s, user_id
                            )
                            .execute(&mut *db)
                            .await?;
                        }
                    }

                    if !hashed_pswd.is_empty() {
                        sqlx::query!(
                            "UPDATE user SET password = ? WHERE id = ?",
                            hashed_pswd, user_id
                        )
                        .execute(&mut *db)
                        .await?;
                    }
                }
                return Ok(json!({
                    "status": 200
                }));
            }

            Err(Error::NotFound)
        }
        AdminRequests::Create => {
            let user = serde_json::from_str::<User>(data.as_str())?;

            if db_exists!(username: user.username, db) {
                return Err(Error::UserCreation);
            }

            // generate a unique ID
            let id = loop {
                let id = config.generate_id();

                if !db_exists!(id: id, db) {
                    break id;
                }
            };

            let hashed_password = Sha512::digest(user.password.as_bytes()).to_vec();

            sqlx::query!(
                "INSERT INTO user VALUES (?, ?, ?, ?, ?, ?, ?)",
                id,
                user.username,
                user.color,
                hashed_password,
                user.salt,
                user.status,
                user.description
            )
            .execute(&mut *db)
            .await?;
            Ok(json!({
                "status": 200
            }))
        }
        AdminRequests::Delete => {
            let id: u32 = data.parse().unwrap(); // user id
            sqlx::query!("DELETE FROM user WHERE id = ?", id)
                .execute(&mut *db)
                .await?;

            sqlx::query!("DELETE FROM token WHERE user_id = ?", id)
                .execute(&mut *db)
                .await?;

            Ok(json!({
                "status": 200
            }))
        }
        AdminRequests::None => Err(Error::NotFound),
    }
}

// dynamically generated HTML to list and hyperlink all members
#[get("/members.html")]
pub async fn members_page(
    mut db: Connection<Chat>,
    jar: &CookieJar<'_>,
) -> Result<Either<Redirect, RawHtml<String>>, Error> {
    // first authorize
    let token = jar.get_private("token");

    if token.is_none() {
        return Ok(Either::Left(Redirect::to(uri!(
            "/auth.html?redirectTo=members.html"
        ))));
    }

    let token = token.unwrap();
    let token_value = token.value();

    if !db_exists!(token: token_value, db) {
        return Ok(Either::Left(Redirect::to(uri!(
            "/auth.html?redirectTo=members.html"
        ))));
    }

    // start generating html
    let mut html = r#"
<!DOCTYPE html>
<html>
    <head>
        <title>Members</title>
    </head>
    <body>
        <h1>Members</h1>
    "#
    .to_string();

    let rows = sqlx::query!(
        "SELECT username, color, status, id FROM user ORDER BY ABS(status)"
    )
    .fetch_all(&mut *db)
    .await?;

    // the status thats currently being printed
    let mut current_status = 0;
    html.push_str(&format!(r#"<h2>{}</h2>"#,
        UserStatus::from_int_unchecked(current_status as u8)
    ));

    for user in rows {
        // because the database contains negative numbers for admin
        let status = user.status.abs(); 

        if status > current_status {
            current_status = status;
            html.push_str(&format!(r#"<h2>{}</h2>"#,
                UserStatus::from_int_unchecked(current_status as u8)
            ));
        } 

        // figure out if text should be on light or dark background
        let r = (user.color >> 16) & 0xff;
        let g = (user.color >> 8) & 0xff;
        let b = user.color & 0xff;

        // per ITU-R BT.709
        let luma = 0.2126 * (r as f32) + 0.7152 * (g as f32) + 0.0722 * (b as f32);

        let background_color = if luma < 40.0 { 0xFFFFFF } else { 0x24273a };

        html.push_str(&format!(
            r#"<a href="members/{}" style="color: #{:x}; background-color: #{:x}">{}"#,
            user.id,
            user.color,
            background_color,
            user.username
        ));

        if user.status < 0 {
            html.push_str(" [ADMIN]");
        } 

        html.push_str("</a><br>");
    }

    html.push_str("</body></html>");

    Ok(Either::Right(RawHtml(html)))
}

// basically, render the description as HTML
#[get("/members/<id>")]
pub async fn each_members_page(
    mut db: Connection<Chat>,
    jar: &CookieJar<'_>,
    id: u32,
) -> Result<Either<Redirect, RawHtml<String>>, Error> {
    // first authorize
    let token = jar.get_private("token");

    if token.is_none() {
        return Ok(Either::Left(Redirect::to(format!(
            "/auth.html?redirectTo=members/{}",
            id
        ))));
    }

    let token = token.unwrap();
    let token_value = token.value();

    if !db_exists!(token: token_value, db) {
        return Ok(Either::Left(Redirect::to(format!(
            "/auth.html?redirectTo=members/{}",
            id
        ))));
    }

    // start rendering html
    let user = sqlx::query!("SELECT username, description FROM user WHERE id = ?", id)
        .fetch_one(&mut *db)
        .await;

    if let Ok(u) = user {
        Ok(Either::Right(RawHtml(format!(
            r#"
<!DOCTYPE html>
<html>
    <head>
        <title>{}</title>
    </head>
    <body>
        {}
    </body>
</html>
                                 "#,
            u.username, u.description
        ))))
    } else {
        // unable to parse the user, so this situation is rare.
        // further investigation would be required.
        Err(Error::NotFound)
    }
}

// dynamically generated HTML that serves as an admin console
#[get("/admin.html")]
pub async fn admin_page(
    mut db: Connection<Chat>,
    jar: &CookieJar<'_>,
) -> Result<Either<Redirect, RawHtml<String>>, Error> {
    if !is_admin!(db, jar) {
        return Err(Error::NotFound);
    }

    // make the header before we insert columns using sql
    let mut html = String::from(
        r#"
<!DOCTYPE html>
<html>
    <head>
        <title>Administrative Console</title>
        <script src="bcrypt.min.js"></script>
        <script src="admin.js"></script>
    </head>
    <body>
        <p><b>Warning:</b>Passing incorrect values can corrupt the database.</p>
        <table id="userTable">
            <tr>
                <th>Delete?</th>
                <th>Username</th>
                <th>Color</th>
                <th>Password</th>
                <th>Status</th>
                <th>Description</th>
            </tr>
                                          "#,
    );

    // now lets add the actual rows
    let rows = sqlx::query!("SELECT id, username, color, status, description FROM user")
        .fetch_all(&mut *db)
        .await?;

    for user in rows {
        html.push_str(&format!(
            r#"
<tr>
    <td><button id="{0}" onclick="deleteUser({0})">Delete</button></td>
    <td><input placeholder="{1}"></input></td>
    <td><input placeholder="{2}"></input></td>
    <td><input placeholder="password" type="password"></input></td>
    <td><input placeholder="{3}"></input></td>
    <td><input placeholder="{4}" size="40"></input></td>
</tr>
            "#,
            user.id, user.username, user.color, user.status, user.description
        ));
    }

    // add one extra row in case admin wants to make new user
    // browser thinks color and password is for logging in, so turn autocomplete off there
    html.push_str(
        r#"
<tr>
    <td><button onclick="createUser()">Create</button></td>
    <td><input placeholder="name" id="name"></input></td>
    <td><input placeholder="color" id="color" name="color" autocomplete="off"></input></td>
    <td><input placeholder="password" id="password" type="password" name="password" autocomplete="off"></input></td>
    <td><input placeholder="status" id="status"></input></td>
    <td><input placeholder="description" size="40" id="description"></input></td>
</tr>

<button onclick="update()">Update</button>

</table>
</body>
</html>
    "#,
    );

    Ok(Either::Right(RawHtml(html)))
}

// this page isn't meant for websites to access.. auth.html will be replaced by logout.html if you
// are logged in.
#[get("/logout.html")]
pub async fn logout_page() -> JsonResult {
    Err(Error::NotFound)
}

// if logged in, return logout.html
#[get("/auth.html")]
pub async fn auth_page(
    mut db: Connection<Chat>,
    config: &State<Config>,
    jar: &CookieJar<'_>,
) -> Result<NamedFile, Error> {
    authed_page_changer!(db, config, jar, "logout", "auth")
}

// same goes for register page
#[get("/register.html")]
pub async fn register_page(
    mut db: Connection<Chat>,
    config: &State<Config>,
    jar: &CookieJar<'_>,
) -> Result<NamedFile, Error> {
    authed_page_changer!(db, config, jar, "logout", "register")
}

// only allow access to this page if logged in
#[get("/chat.html")]
pub async fn send_chat(
    mut db: Connection<Chat>,
    jar: &CookieJar<'_>,
) -> Result<Either<RawHtml<String>, Redirect>, Error> {
    let token = jar.get_private("token");

    if token.is_none() {
        return Ok(Either::Right(Redirect::to(uri!(
            "/auth.html?redirectTo=chat.html"
        ))));
    }

    let token = token.unwrap();
    let token_value = token.value();

    if !db_exists!(token: token_value, db) {
        return Ok(Either::Right(Redirect::to(uri!(
            "/auth.html?redirectTo=chat.html"
        ))));
    }

    let mut html = r#"
<!DOCTYPE html>
<html lang="en">
<head>
        <title id="title-block">SkyChat</title>
        <meta name="viewport" content="width=device-width, initial-scale=1.0">
        <link id="statusDot" rel="icon" type="image/x-icon" href="logo.png">
        <link rel="stylesheet" href="chat.css">
</head>
<body>
        <ul id="messages">
                <div id="messageContainer">
    "#
    .to_string();


    let rows = sqlx::query!(
        "SELECT * FROM (SELECT  * FROM messages ORDER BY timestamp DESC LIMIT 50) T ORDER BY timestamp"
    )
    .fetch_all(&mut *db)
    .await?;

    for message in rows {
        let user = sqlx::query!(
            "SELECT username, color FROM user WHERE id = ?",
            message.author
        )
        .fetch_one(&mut *db)
        .await;

        if let Ok(u) = user {
            html.push_str(&format!(r#"
<li id="{0}">
    <button class="timestamp" onclick="attemptReply({0}, '{1}')">{2}</button>
    <span class="author" style="color: #{3:x}" data="{4}">{1}</span>: {5}
</li>"#, 
                message.timestamp, u.username, message.timestamp, u.color, 
                message.author, message.content));
        } 
    } 

    html.push_str(r#"
    </div>
                <div class="space"></div>
        </ul>
        <div id="messageButtons">
                <!--<input display="none" style="left:-5000px" autocomplete="false"></input>-->
                <input onclick="setTimeout(_=>{window.scrollTo(0,document.body.scrollHeight)},500)" id="message"
                        autocomplete="off" placeholder="Enter a message">
                <button id="send">Send</button>
                <button id="reconnect">Reconnect</button>
        </div>
        <script src="chat.js" defer></script>
</body>
</html>
    "#);

    Ok(Either::Left(RawHtml(html)))
}

#[get("/chat/ws")]
pub async fn websocket(
    ws: ws::WebSocket,
    mut db: Connection<Chat>,
    config: &State<Config>,
    jar: &CookieJar<'_>,
    queue: &State<Arc<Sender<Message>>>,
    mut end: Shutdown,
) -> Result<ws::Stream!['static], Error> {
    // checking if user is authenticated
    let token = jar.get_private("token");
    let token_value;

    if let Some(t) = token {
        token_value = t.value().to_string();
        if !db_exists!(token: token_value, db) {
            return Err(Error::Auth);
        }
    } else {
        return Err(Error::NotFound);
    }

    // transmission and receiving messages
    let mut rx = queue.subscribe();
    let tx = Arc::clone(queue);

    let (min, max) = (config.id_min_value, config.id_max_value);

    Ok({
        ws::Stream! { ws =>
            let mut ws = ws;

            loop {
                select! {
                    // reading client's message
                    msg = ws.next() => match msg {
                        Some(Ok(message)) => match message {
                            // removed first char from t, will be able to deserialize json later
                            Text(mut t) => match ChatRequests::from(t.remove(0)) {
                                ChatRequests::RelayedMessage => {
                                    if let Ok(mut m) = serde_json::from_str::<Message>(t.as_str()) {
                                        // query here before broadcasting
                                        let message_id = loop {
                                            let id = generate_id_with_range(min, max);
                                            let duplicates = sqlx::query!(
                                                "SELECT id FROM messages WHERE id = ?",
                                                id
                                            )
                                            .fetch_all(&mut *db)
                                            .await;

                                            if let Ok(d) = duplicates {
                                                if d.is_empty() {
                                                    break id;
                                                }
                                            }
                                        };
                                        m.id = message_id;

                                        let user_id = sqlx::query!(
                                            "SELECT user_id FROM token WHERE token = ?;",
                                            token_value,
                                        )
                                        .fetch_optional(&mut *db)
                                        .await;


                                        if let Ok(Some(u)) = user_id {
                                            let user_info = sqlx::query!(
                                                "SELECT username, color FROM user WHERE id = ?;",
                                                u.user_id
                                            )
                                            .fetch_one(&mut *db)
                                            .await;

                                            if let Ok(u) = user_info {
                                                m.author_name = u.username;
                                                m.author_color = u.color as u32;
                                            }

                                            m.author_id = u.user_id as u32;
                                            m.timestamp = OffsetDateTime::now_utc().unix_timestamp();
                                            let _ = sqlx::query!(
                                                "INSERT INTO messages
                                            VALUES (?, ?, ?, ?, ?)",
                                                m.id,
                                                m.author_id,
                                                m.timestamp,
                                                m.content,
                                                m.replied_to
                                            )
                                            .execute(&mut *db)
                                            .await;

                                            let _ = tx.send(m);
                                        }
                                    }
                                },
                                ChatRequests::LoadMoreMessages => {
                                    todo!()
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
                            // convert the json to string and send & handle errors
                            yield match serde_json::to_string(&msg) {
                                Ok(s) => format!("{}{}", ChatRequests::RelayedMessage as u8, s).into(),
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
    })
}
