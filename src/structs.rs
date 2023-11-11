use rand::{distributions::Alphanumeric, Rng};
use rocket::serde::{json::Value, Deserialize, Serialize};
use rocket_db_pools::{Connection, Database};
use std::fmt;

use crate::{create_enums, dotenv_get, error::Error};

pub type JsonResult = Result<Value, Error>;

create_enums! {
    AuthRequests: [0 => RequestSalt, 1 => GenerateToken, 2 => Register, 3 => Logout],
    ChatRequests: [0 => RelayedMessage, 1 => LoadMoreMessages],
    AdminRequests: [0 => Update, 1 => Delete, 2 => Create],

    // admins have a negative status
    UserStatus: [0 => Leader, 1 => Deputy, 2 => Healer, 3 => Mediator, 4 => SeniorWarrior, 5 => Warrior, 6 => Apprentice, 7 => Kit]
}

#[derive(Debug, Clone, PartialEq)]
pub enum ChatRequestsWithType {
    RelayedMessage(Message),
    LoadMoreMessages(Vec<Message>),
}

#[derive(Database)]
#[database("main")]
pub struct Chat(sqlx::SqlitePool);

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(crate = "rocket::serde")]
pub struct Auth {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(crate = "rocket::serde")]
pub struct Message {
    #[serde(skip_deserializing)]
    pub id: u32,

    #[serde(skip_deserializing)]
    #[serde(rename = "authorId")]
    pub author_id: u32,

    #[serde(skip_deserializing)]
    #[serde(rename = "authorName")]
    pub author_name: String,

    #[serde(skip_deserializing)]
    #[serde(rename = "authorColor")]
    pub author_color: u32,

    #[serde(skip_deserializing)]
    pub timestamp: i64,

    pub content: String,

    #[serde(rename = "repliedTo")]
    pub replied_to: Option<u32>,
}

impl Message {
    pub async fn _get_user(&self, mut db: Connection<Chat>) -> Result<User, Error> {
        let user = sqlx::query!(
            "SELECT username, color, password, status, description FROM user WHERE id = ?",
            self.author_id
        )
        .fetch_optional(&mut *db)
        .await?;

        if let Some(u) = user {
            return Ok(User {
                id: self.author_id,
                username: u.username,
                color: u.color as u32,
                password: String::from_utf8(u.password).unwrap(),
                salt: "".into(), // other users do not need access to the salt
                status: Some(u.status as i8),
                description: u.description,
            });
        }

        Err(Error::NotFound)
    }

    pub async fn _get_message_replied_to(
        &self,
        mut db: Connection<Chat>,
    ) -> Result<Message, Error> {
        let message_replied_to = sqlx::query!(
            "SELECT author, timestamp, content, replied_to FROM messages WHERE id = ?",
            self.replied_to
        )
        .fetch_optional(&mut *db)
        .await?;

        if let Some(m) = message_replied_to {
            let replied_to: Option<u32> = m.replied_to.map(|n| n as u32);
            // get the information about the user as well, we dont need everything so dont call
            // get_user
            let user = sqlx::query!("SELECT username, color FROM user WHERE id = ?", m.author)
                .fetch_optional(&mut *db)
                .await?;

            if let Some(u) = user {
                return Ok(Message {
                    id: self.replied_to.unwrap(),
                    author_id: m.author as u32,
                    author_color: u.color as u32,
                    author_name: u.username,
                    timestamp: m.timestamp,
                    content: m.content,
                    replied_to,
                });
            }
        }

        Err(Error::NotFound)
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(crate = "rocket::serde")]
pub struct User {
    #[serde(skip_deserializing)]
    pub id: u32,

    pub username: String,
    pub color: u32,
    pub password: String,

    #[serde(skip_serializing)]
    pub salt: String,
    pub status: Option<i8>,

    pub description: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub static_path: String,
    pub private_path: String,
    pub token_len: usize,
    pub chat_channel_capacity: usize,
    pub allow_user_creation: bool,
    pub domain: String,
    pub read_timeout: Option<u32>,
    pub git_url: String,
}

impl Config {
    pub fn init() -> Self {
        Self {
            static_path: dotenv_get!("STATIC_PATH"),
            private_path: dotenv_get!("PRIVATE_PATH"),
            token_len: dotenv_get!("TOKEN_LEN", usize),
            chat_channel_capacity: dotenv_get!("CHAT_CHANNEL_CAPACITY", usize),
            allow_user_creation: dotenv_get!("ALLOW_USER_CREATION", bool),
            domain: dotenv_get!("DOMAIN"),
            read_timeout: Some(dotenv_get!("READ_TIMEOUT").parse::<u32>().unwrap()),
            git_url: dotenv_get!("GIT_URL"),
        }
    }

    pub fn generate_token(&self) -> String {
        rand::thread_rng()
            .sample_iter(&Alphanumeric)
            .take(self.token_len)
            .map(char::from)
            .collect()
    }
}
