use rocket::{
    fs::NamedFile,
    futures::StreamExt,
    http::{Cookie, CookieJar, SameSite, Accept, Status},
    response::{content::RawHtml, Redirect},
    serde::json::Value,
    time::{Duration, OffsetDateTime},
    Request,
    Either,
};
use rocket_db_pools::Connection;
use sha2::{Digest, Sha512};
use ws::Message::*;

use crate::{error::Error, structs::*, utils::*, *};

#[catch(500)]
pub async fn internal_error() -> RawHtml<&'static str> {
    RawHtml("<h1>you found a bug!</h1><p>please report any relevant information to
            <a href=\"mailto:spikey@rslp.org\">spikey@rslp.org</a></p>")
}

#[catch(404)]
pub async fn not_found(req: &Request<'_>) -> Either<RawHtml<&'static str>, Value> {
    if req.accept() == Some(&Accept::JSON) {
        Either::Right(json!({
            "response": "404"
        }))
    } else {
        Either::Left(RawHtml("<h1>not found</h1><p>go <a href=\"/\">home?</a></p>"))
    } 
}

// this page isn't meant for websites to access.. auth.html will be replaced by logout.html if you
// are logged in.
#[get("/logout.html")]
pub async fn logout_page() -> Status {
    Status::NotFound
}

#[get("/partial/<_file>")]
pub async fn partial_file(_file: &str) -> Status {
    Status::NotFound
} 

#[get("/private/<file>")]
pub async fn private_pages(
    mut db: Connection<Chat>,
    config: &State<Config>,
    jar: &CookieJar<'_>,
    file: &str,
) -> Result<Either<NamedFile, Status>, Error> {
    let token = db_get!(token: jar);
    
    if let Some(token_value) = token {
        if db_exists!(token: token_value, db) {
            Ok(Either::Left(NamedFile::open(
                format!("{}/{}", config.private_path, file)).await?))
        } else {
            Ok(Either::Right(Status::NotFound))
        }
    } else {
        Ok(Either::Right(Status::NotFound))
    } 
}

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
            let values = sqlx::query!(
                "SELECT salt, status FROM user WHERE username = ?;", 
                auth,
            ) 
            .fetch_optional(&mut *db)
            .await?;

            if let Some(record) = values {
                let salt = record.salt;

                if UserStatus::from_int_unchecked(record.status.unsigned_abs() as u8) != UserStatus::None {
                    Ok(json!({
                        "status": 200,
                        "salt": salt
                    }))
                } else {
                    Err(Error::Auth)
                } 
            } else {
                Err(Error::NotFound)
            }
        }
        AuthRequests::GenerateToken => {
            let json_data = serde_json::from_str::<Auth>(auth.as_str())?;

            // will compare received details with details stored in database
            let values = sqlx::query!(
                "SELECT password, id, status FROM user WHERE username = ?;",
                json_data.username,
            )
            .fetch_optional(&mut *db)
            .await?;

            if let Some(record) = values {
                let (pswd, id, status): (Vec<u8>, _, _) =
                    (record.password, record.id, record.status);

                if UserStatus::from_int_unchecked(status.abs() as u8) == UserStatus::None {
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
                    "INSERT INTO token VALUES (?, ?, unixepoch())",
                    token,
                    id,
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

            if !user.username.chars().all(char::is_alphanumeric) {
                return Err(Error::UserCreation);
            } 

            let username = format!("{}kit", user.username);

            if db_exists!(username: username, db) {
                return Err(Error::UserCreation);
            }

            let hashed_password = Sha512::digest(user.password.as_bytes()).to_vec();

            sqlx::query!(
                "INSERT INTO user (username, color, password, salt, status, description) VALUES (?, ?, ?, ?, ?, ?)",
                username,
                user.color,
                hashed_password,
                user.salt,
                UserStatus::None as u8,
                user.description,
            )
            .execute(&mut *db)
            .await?;

            Ok(json!({
                "status": 200,
                "message": "Created user successfully"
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

// settings endpoint to modify user table
#[post("/settings", data = "<data>")]
pub async fn settings(mut db: Connection<Chat>, jar: &CookieJar<'_>, mut data: String) -> JsonResult {
    let token = db_get!(token: jar);

    if let Some(ref token_value) = token {
        let self_admin = is_admin!(db, jar);
        let request = data.remove(0);

        let query = sqlx::query!(
            "SELECT user_id AS value FROM token WHERE token = ?", 
            token_value,
        )
        .fetch_one(&mut *db)
        .await;

        if let Ok(self_id) = query {
            match AdminRequests::from(request) {
                AdminRequests::Update => {
                    let json_data: Value = serde_json::from_str(data.as_str())?;

                    // we get with the id as the key and a json with the user inside
                    if let Some(json) = json_data.as_object() {
                        for (key, value) in json {
                            let user_id: u32 = key.parse()?;
                            if self_id.value as u32 == user_id || self_admin {
                                let hashed_pswd = if let Some(pswd) = value.get("password") {
                                    Sha512::digest(pswd.as_str().unwrap_or("").as_bytes()).to_vec()
                                } else {
                                    vec![]
                                };

                                if let Some(v) = value.get("username") {
                                    if let Some(s) = v.as_str() {
                                        sqlx::query!(
                                            "UPDATE user SET username = ? WHERE id = ?", 
                                            s, 
                                            user_id,
                                        )
                                        .execute(&mut *db)
                                        .await?;
                                    }
                                }

                                if let Some(v) = value.get("color") {
                                    if let Some(s) = v.as_i64() {
                                        sqlx::query!(
                                            "UPDATE user SET color = ? WHERE id = ?", 
                                            s, 
                                            user_id,
                                        )
                                        .execute(&mut *db)
                                        .await?;
                                    }
                                }

                                if let Some(v) = value.get("status") {
                                    if let Some(s) = v.as_i64() {
                                        sqlx::query!(
                                            "UPDATE user SET status = ? WHERE id = ?", 
                                            s, 
                                            user_id,
                                        )
                                        .execute(&mut *db)
                                        .await?;
                                    }
                                }

                                if let Some(v) = value.get("description") {
                                    if let Some(s) = v.as_str() {
                                        sqlx::query!(
                                            "UPDATE user SET description = ? WHERE id = ?",
                                            s,
                                            user_id,
                                        )
                                        .execute(&mut *db)
                                        .await?;
                                    }
                                }

                                if !hashed_pswd.is_empty() {
                                    if let Some(v) = value.get("salt") {
                                        if let Some(salt) = v.as_str() {
                                            sqlx::query!(
                                                "UPDATE user SET password = ?, salt = ? WHERE id = ?",
                                                hashed_pswd,
                                                salt,
                                                user_id,
                                            )
                                            .execute(&mut *db)
                                            .await?;
                                        }
                                    }
                                }
                            } 
                        }
                    }

                    Err(Error::NotFound)
                }
                AdminRequests::Create => {
                    let user = serde_json::from_str::<User>(data.as_str())?;

                    if !is_admin!(db, jar) {
                        return Err(Error::UserCreation);
                    }

                    let hashed_password = Sha512::digest(user.password.as_bytes()).to_vec();

                    sqlx::query!(
                        "INSERT INTO user (username, color, password, salt, status, description)
                            VALUES (?, ?, ?, ?, ?, ?)",
                        user.username,
                        user.color,
                        hashed_password,
                        user.salt,
                        user.status,
                        user.description,
                    )
                    .execute(&mut *db)
                    .await?;
                    Ok(json!({
                        "status": 200
                    }))
                }
                AdminRequests::Delete => {
                    let id: u32 = data.parse().unwrap(); // user id
                    if let Some(token_value) = db_get!(id: token, db) {
                        if is_admin!(db, jar) || token_value as u32 == id {
                            sqlx::query!(
                                "DELETE FROM user WHERE id = ?", 
                                id,
                            )
                            .execute(&mut *db)
                            .await?;

                            sqlx::query!(
                                "DELETE FROM token WHERE user_id = ?", 
                                id,
                            )
                            .execute(&mut *db)
                            .await?;

                            Ok(json!({
                                "status": 200
                            }))
                        } else {
                            Err(Error::Auth)
                        } 
                    } else {
                        Err(Error::Auth)
                    } 
                }
                AdminRequests::None => Err(Error::NotFound),
            }
        } else {
            Err(Error::NotFound)
        } 
    } else {
        Err(Error::NotFound)
    } 
}

// partial file
#[get("/")]
pub async fn index_page(
    mut db: Connection<Chat>,
    config: &State<Config>,
    jar: &CookieJar<'_>,
) -> Result<Either<RawHtml<String>, Status>, Error> {
    let top_contents = String::from_utf8(
        read(&format!("{}/partial/index.html.top", config.static_path)).await?);

    if let Ok(mut html) = top_contents {
        if let Some(token_value) = db_get!(token: jar) {
            html.push_str(&format!(r#"
	<a href="{}">git</a> | 
	<a href="settings.html">settings</a> |
    <button onclick="logout()">Log Out</button>
                "#, 
                config.git_url,
             ));

            if let Some(name) = db_get!(name: token_value, db) {
                html.push_str(&format!(r#"
    <h3>Welcome back, {}</h3>
                    "#, 
                    name,
                 ));
            } 
        } else {
            html.push_str(&format!(r#"
	<a href="auth.html">login</a> | 
	<a href="register.html">register</a> |
	<a href="settings.html">settings</a> |
	<a href="{}">git</a>
                "#, 
                config.git_url,
            ));
        } 

        if let Ok(bottom_html) = String::from_utf8(
                read(&format!("{}/partial/index.html.bottom", config.static_path)).await?) {
            html.push_str(&bottom_html);
            Ok(Either::Left(RawHtml(html)))
        } else {
            Ok(Either::Right(Status::InternalServerError))
        } 
    } else {
        Ok(Either::Right(Status::InternalServerError))
    } 
} 

// dynamically generated HTML to list and hyperlink all members
#[get("/members.html")]
pub async fn members_page(
    mut db: Connection<Chat>,
    jar: &CookieJar<'_>,
) -> Result<Either<Redirect, RawHtml<String>>, Error> {
    let token = db_get!(token: jar);
    
    if let Some(token_value) = token {
        if !db_exists!(token: token_value, db) {
            return Ok(Either::Left(Redirect::to(uri!(
                "/auth.html?redirectTo=members.html"
            ))));
        }

        // start generating html
        let mut html = String::from(
            r#"
    <!DOCTYPE html>
    <html>
        <head>
            <title>Members</title>
        </head>
        <body>
            <h1>Members</h1>
        "#,
        );

        let rows = sqlx::query!(r#"SELECT username, color, status, id as "id!" FROM user ORDER BY ABS(status)"#)
            .fetch_all(&mut *db)
            .await?;

        // the status thats currently being printed
        let mut current_status = UserStatus::Leader;
        html.push_str(&format!(
            r#"<h2>{}</h2>"#,
            UserStatus::from_int_unchecked(current_status as u8)
        ));

        for user in rows {
            // because the database contains negative numbers for admin
            let status = UserStatus::from_int_unchecked(user.status.unsigned_abs() as u8);

            if status as u8 > current_status as u8 {
                current_status = status;
                html.push_str(&format!(r#"<h2>{}</h2>"#, status));
            }

            html.push_str(&format!(
                r#"<a href="members/{:?}" style="color: #{:x}; background-color: #{:x}">{}"#,
                user.id,
                user.color,
                if is_too_light(user.color) {
                    0xFFFFFF
                } else {
                    0x24273a
                },
                user.username
            ));

            if user.status <= 0 {
                html.push_str(" [ADMIN]");
            }

            html.push_str("</a><br>");
        }

        html.push_str("</body></html>");

        Ok(Either::Right(RawHtml(html)))
    } else {
        Ok(Either::Left(Redirect::to(uri!(
            "/auth.html?redirectTo=members.html"
        ))))
    } 
}

// basically, render the description as HTML
#[get("/members/<id>")]
pub async fn each_members_page(
    mut db: Connection<Chat>,
    jar: &CookieJar<'_>,
    id: u32,
) -> Result<Either<Redirect, RawHtml<String>>, Error> {
    let token = db_get!(token: jar);

    if let Some(token_value) = token {
        if !db_exists!(token: token_value, db) {
            return Ok(Either::Left(Redirect::to(format!(
                "/auth.html?redirectTo=members/{}",
                id
            ))));
        }

        // start rendering html
        let user = sqlx::query!(
            "SELECT username, description FROM user WHERE id = ?", 
            id,
        )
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
    } else {
        Ok(Either::Left(Redirect::to(format!(
            "/auth.html?redirectTo=members/{}",
            id
        ))))
    } 
}

// dynamically generated HTML that serves as settings and admin page for admins 
#[get("/settings.html")]
pub async fn settings_page(
    mut db: Connection<Chat>,
    jar: &CookieJar<'_>,
) -> Result<Either<Redirect, RawHtml<String>>, Error> {
    let token = db_get!(token: jar);

    if let Some(token_value) = token {
        // we don't use macros because we need the id from the token
        let query = sqlx::query!(
            "SELECT user_id AS value FROM token WHERE token = ?",
            token_value,
        )
        .fetch_one(&mut *db)
        .await;

        if let Ok(user_id) = query{
            let user_query = sqlx::query!(
                "SELECT username, color, status, description FROM user WHERE id = ?",
                user_id.value,
            )
            .fetch_one(&mut *db)
            .await;

            // entire if to check if they're not admin, this is irrelevant if they are
            if let Ok(user_info) = user_query {
                if user_info.status > 0 {
                    let html = format!(r##"
    <!DOCTYPE html>
    <html>
        <head>
            <title>Settings</title>
            <link rel="stylesheet" href="auth.css">
        </head>
        <body>
            <h1>Do stuff!</h1>
            <p>Hello {}</p><br>
            <p>ID: <p id="userid">{}</p></p>
            <p>Status: {}</p>
            <input type="color" id="color" name="color" value="#{3:x}" placeholder="#{3:x}" />
            <label for="color" value="{}" placeholder="{3}">Color</label><br><br>
            <input id="password" type="password" placeholder="Passcode"><br><br>
            <textarea id="description" placeholder="{}" rows="20" cols="60">{4}</textarea><br><br>
            <button onclick="update()" type="reset">Update</button>
            <button onclick="deleteUser()" type="rest">Delete</button>
            <script src="bcrypt.min.js"></script>
            <script src="settings.js"></script>
            <noscript>JavaScript is required for the client-side bcrypt hash and color picker.</noscript>
        </body>
    </html>
                    "##,
                    user_info.username,
                    user_id.value,
                    UserStatus::from_int_unchecked(user_info.status.unsigned_abs() as u8),
                    user_info.color,
                    user_info.description,
                    );
                    return Ok(Either::Right(RawHtml(html)));
                } 
            } 

            // for admins, we do dynamic html generation

            // make the header before we insert columns using sql
            let mut html = String::from(
                r#"
    <!DOCTYPE html>
    <html>
        <head>
            <title>Settings</title>
            <script src="bcrypt.min.js"></script>
        </head>
        <body>
            <noscript><p>Enter the <b>hashed password</b>into the password fields as JS is disabled.</p></noscript>
            <button onclick="update()">Update</button>
            <table id="userTable">
                <tr>
                    <th>Delete?</th>
                    <th>Username</th>
                    <th>Color</th>
                    <th>Password</th>
                    <th>Salt</th>
                    <th>Status</th>
                    <th>Description</th>
                </tr>
                                              "#
            );


            let mut dropdown_html = String::from(r#"
    <label for="usersForDesc">Choose a user:</label>

    <select name="usersForDesc" id="usersForDesc">
            "#);

            // now lets add the actual rows
            let rows = sqlx::query!("SELECT id, username, color, status, description FROM user")
                .fetch_all(&mut *db)
                .await?;

            for user in &rows {
                html.push_str(&format!(
                    r##"
    <tr>
        <td><button id="{0}" onclick="deleteUser({0})">Delete</button></td>
        <td><input placeholder="{1}"></input></td>
        <td><input placeholder="{2:x}" type="color" value="#{2:x}"></input></td>
        <td><input placeholder="password" type="password"></input></td>
        <td><input placeholder="salt"></input></td>
        <td><input placeholder="{3}"></input></td>
        <td>
            <input placeholder="{4}" value="{4}" size="40"></input>
            <button onclick="clearDescription({0})">Clear?</button>
        </td>
    </tr>
                    "##,
                    user.id, user.username, user.color, user.status, sanitize_html(&user.description)
                ));

                dropdown_html.push_str(&format!(
                        r##"
    <option value="{0}" id="{1}">{0}</option>
                        "##, user.username, user.id)
                );


            }

            // add one extra row in case admin wants to make new user
            // browser thinks color and password is for logging in, so turn autocomplete off there
            
            // first description for value for bigDescription

            if let Some(one) = rows.first() {
                html.push_str(&format!(
                    r##"
        <tr>
            <td><button onclick="createUser()">Create</button></td>
            <td><input placeholder="name" id="name"></input></td>
            <td><input placeholder="color" id="color" name="color" autocomplete="off" type="color" value="#ffffff"></input></td>
            <td><input placeholder="password" id="password" type="password" name="password" autocomplete="off"></input></td>
            <noscript><td><input placeholder="salt"></input></td></noscript>
            <td><input placeholder="status" id="status"></input></td>
            <td><input placeholder="description" size="40" id="description"></input></td>
        </tr>
        </table>

        <br><textarea id="bigDescription" placeholder="{0}"
        rows="20" cols="60">{}</textarea><br><br>{}

        </body>
        <script src="adminsettings.js"></script>
        </html>
                "##, sanitize_html(&one.description), dropdown_html,
                ));
            } 

            Ok(Either::Right(RawHtml(html)))
        } else {
            return Ok(Either::Left(Redirect::to(uri!(
                "/auth.html?redirectTo=settings.html"
            ))));
        }
    } else {
        Ok(Either::Left(Redirect::to(uri!(
            "/auth.html?redirectTo=settings.html"
        ))))
    } 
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

    let mut html = String::from(
        r#"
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
    "#,
    );

    let rows = sqlx::query!(
        r#"SELECT id as "id!", timestamp, author, content FROM 
            (SELECT  * FROM messages ORDER BY timestamp DESC LIMIT 50) 
        T ORDER BY timestamp"#
    )
    .fetch_all(&mut *db)
    .await?;

    for message in rows {
        let user = sqlx::query!(
            "SELECT username, color FROM user WHERE id = ?",
            message.author,
        )
        .fetch_one(&mut *db)
        .await;

        if let Ok(u) = user {
            html.push_str(&format!(
                r#"
<li id="{0:?}">
    <button class="timestamp" onclick="attemptReply({0}, '{2}')">{1}</button>
    <span class="author" style="color: #{3:x}" data="{4}">{2}</span>: {5}
</li>"#,
                message.id,
                message.timestamp,
                u.username,
                u.color,
                message.author,
                message.content
            ));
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
    jar: &CookieJar<'_>,
    queue: &State<Arc<Sender<ChatRequestsWithType>>>,
    mut end: Shutdown,
) -> Result<ws::Stream!['static], Error> {
    // checking if user is authenticated
    let token = jar.get_private("token");
    let token_value;

    if let Some(t) = token {
        token_value = String::from(t.value());
        if !db_exists!(token: token_value, db) {
            return Err(Error::Auth);
        }
    } else {
        return Err(Error::NotFound);
    }
    let id_query = sqlx::query!(
        "SELECT user_id AS value FROM token WHERE token = ?;",
        token_value,
    )
    .fetch_optional(&mut *db)
    .await;

    if let Ok(Some(user_id)) = id_query {
        // transmission and receiving messages
        let mut rx = queue.subscribe();
        let tx = Arc::clone(queue);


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
                                            m.author_id = user_id.value as u32;
                                            m.timestamp = OffsetDateTime::now_utc().unix_timestamp();

                                            let author_query = sqlx::query!(
                                                "SELECT username, color FROM user WHERE id = ?",
                                                m.author_id,
                                            )
                                            .fetch_one(&mut *db)
                                            .await;

                                            if let Ok(u) = author_query {
                                                m.author_name = u.username;
                                                m.author_color = u.color as u32;
                                            } else {
                                                m.author_name = String::from("(deleted)");
                                                m.author_color = 0xffffff;
                                            }

                                            m.content = sanitize_html(&m.content);

                                            let q = sqlx::query!(
                                                "INSERT INTO messages (author, timestamp, content, replied_to)
                                                VALUES (?, ?, ?, ?) RETURNING id",
                                                m.author_id,
                                                m.timestamp,
                                                m.content,
                                                m.replied_to,
                                            )
                                            .fetch_one(&mut *db)
                                            .await;

                                            if let Ok(user) = q {
                                                m.id = user.id as u32;
                                            }

                                            let _ = tx.send(ChatRequestsWithType::RelayedMessage(m));
                                        }
                                    },
                                    ChatRequests::LoadMoreMessages => {
                                        let id = t.parse::<i64>().unwrap();

                                        let rows = sqlx::query!(
                                            "SELECT * FROM messages WHERE id <= ? ORDER BY id DESC LIMIT 50",
                                            id,
                                        )
                                        .fetch_all(&mut *db)
                                        .await
                                        .unwrap_or(Vec::new());

                                        let mut messages: Vec<Message> = Vec::new();
                                        for message in rows {
                                            let user = sqlx::query!(
                                                "SELECT username, color FROM user WHERE id = ?",
                                                message.author,
                                            )
                                            .fetch_one(&mut *db)
                                            .await;

                                            let mut serialized_message = Message {
                                                id: message.id as u32,
                                                author_id: message.author as u32,
                                                timestamp: message.timestamp,
                                                content: message.content,
                                                replied_to: message.replied_to.map(|id| id as u32),
                                                author_name: "(deleted)".to_string(),
                                                author_color: 0xFFFFFF,
                                            };

                                            if let Ok(u) = user {
                                                serialized_message.author_name = u.username;
                                                serialized_message.author_color = u.color as u32;
                                            }


                                            messages.push(serialized_message);
                                        }

                                        let _ = tx.send(ChatRequestsWithType::LoadMoreMessages(messages));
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
                            
                            Ok(ChatRequestsWithType::RelayedMessage(msg)) => {
                                // convert the json to string and send & handle errors
                                yield match serde_json::to_string(&msg) {
                                    Ok(s) => format!("{}{}", ChatRequests::RelayedMessage as u8, s).into(),
                                    Err(_) => break,
                                };
                            },
                            Ok(ChatRequestsWithType::LoadMoreMessages(msgs)) => {
                                yield match serde_json::to_string(&msgs) {
                                    Ok(s) => format!("{}{}", ChatRequests::LoadMoreMessages as u8, s).into(),
                                    Err(_) => break,
                                }
                            }
                            
                            Err(RecvError::Closed) => break,
                            Err(RecvError::Lagged(_)) => continue,
                        },
                        _ = &mut end => break,
                    };
                }
            }
        })
    } else {
        Err(Error::Auth)
    } 
}
