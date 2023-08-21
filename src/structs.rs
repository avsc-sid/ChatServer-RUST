use rand::{Rng, distributions::Alphanumeric};
use rocket::serde::{json::Value, Deserialize, Serialize};
use rocket_db_pools::{Database, Connection};

use crate::{error::Error, create_enums, dotenv_get};

pub type JsonResult = Result<Value, Error>;

create_enums! {
    AuthRequests: ['0' => RequestSalt, '1' => GenerateToken, '2' => Register, '3' => Logout],
    ChatRequests: ['0' => RelayedMessage, '1' => Backtrace, '2' => IsAlive, '3' => UpdateToStart, '4' => ClientAuth, '5' => ClientRelayMessage, '6' => ClientJumpToStart, '7' => ClientLoadMoreMessages],
    UserStatus: ['0' => Unauthorized, '1' => Admin, '2' => Leader, '3' => Deputy, '4' => Healer, '5' => Mediator, '6' => SeniorWarrior, '7' => Warrior, '8' => Apprentice, '9' => Kit]
}

#[derive(Database)]
#[database("main")]
pub struct Chat(sqlx::SqlitePool);

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(crate = "rocket::serde")]
pub struct Auth {
    pub username: String,
    pub password: String
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(crate = "rocket::serde")]
pub struct Message {
    #[serde(skip_deserializing)]
    pub id: u32,
    pub author: u32,

    #[serde(skip_deserializing)]
    pub timestamp: i64,
    pub content: String,

    #[serde(rename = "repliedTo")]
    pub replied_to: Option<u32>
}

impl Message {
    pub async fn _get_user(&self, mut db: Connection<Chat>) -> Result<User, Error>  {
        let user = sqlx::query!(
            "SELECT username, color, password, status, description FROM user WHERE id = ?",
            self.author
        )
        .fetch_optional(&mut *db)
        .await?;

        if let Some(u) = user {
            return Ok(User {
                id: self.author,
                username: u.username,
                color: u.color as u32,
                password: String::from_utf8(u.password).unwrap(),
                status: u.status as u32,
                description: u.description
            });
        }

        Err(Error::NotFound)
    }

    pub async fn _get_message_replied_to(&self, mut db: Connection<Chat>) -> Result<Message, Error> {
        let message_replied_to = sqlx::query!(
            "SELECT author, timestamp, content, replied_to FROM message WHERE id = ?",
            self.replied_to
        )
        .fetch_optional(&mut *db)
        .await?;

        if let Some(m) = message_replied_to {
            let replied_to: Option<u32> = m.replied_to.map(|n| n as u32);
            return Ok(Message {
                id: self.replied_to.unwrap(),
                author: m.author as u32,
                timestamp: m.timestamp,
                content: m.content,
                replied_to
            })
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

    #[serde(skip_deserializing)]
    pub status: u32,
    pub description: String
}

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub static_path: String,
    pub token_len: usize,
    pub chat_channel_capacity: usize,
    pub id_min_value: u32,
    pub id_max_value: u32,
    pub allow_user_creation: bool,
    pub domain: String
}

impl Config {
    pub fn init() -> Self {
        Self {
            static_path: dotenv_get!("STATIC_PATH"),
            token_len: dotenv_get!("TOKEN_LEN", usize), 
            chat_channel_capacity: dotenv_get!("CHAT_CHANNEL_CAPACITY", usize),
            id_min_value: dotenv_get!("ID_MIN_VALUE", u32),
            id_max_value: dotenv_get!("ID_MAX_VALUE", u32),
            allow_user_creation: dotenv_get!("ALLOW_USER_CREATION", bool),
            domain: dotenv_get!("DOMAIN")
        }
    }

    pub async fn generate_token(&self) -> String {
        rand::thread_rng()
            .sample_iter(&Alphanumeric)
            .take(self.token_len)
            .map(char::from)
            .collect()
    }
    
    pub async fn generate_id(&self) -> u32 {
        rand::thread_rng()
            .gen_range(self.id_min_value..self.id_max_value
            )
    }
}
