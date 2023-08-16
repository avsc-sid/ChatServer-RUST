use std::str::FromStr;

use rocket::serde::{json::Value, Deserialize, Serialize};
use rocket_db_pools::{Database, Connection};

use crate::error::Error;


pub type JsonResult = Result<Value, Error>;

#[derive(Debug, PartialEq)]
pub enum ChatRequests {
    RelayedMessage,
    Backtrace,
    IsAlive,
    UpdateToStart,
    ClientAuth,
    ClientRelayMessage,
    ClientJumpToStart,
    ClientLoadMoreMessages,
    None
}

impl FromStr for ChatRequests {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if let Some(c) = s.chars().next() {
            return Ok(Self::from(c));
        }

        Err(())
    }
}

impl From<char> for ChatRequests {
    fn from(value: char) -> Self {
        match value {
            '0' => Self::RelayedMessage,
            '1' => Self::Backtrace,
            '2' => Self::IsAlive,
            '3' => Self::UpdateToStart,
            '4' => Self::ClientAuth,
            '5' => Self::ClientRelayMessage,
            '6' => Self::ClientJumpToStart,
            '7' => Self::ClientLoadMoreMessages,
            _ => Self::None
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum AuthRequests {
    RequestSalt,
    GenerateToken,
    None
}

impl From<char> for AuthRequests {
    fn from(value: char) -> Self {
        match value {
            '0' => Self::RequestSalt,
            '1' => Self::GenerateToken,
            _ => Self::None
        }
    }
}

pub enum UserStatus {
    Unauthorized,
    Admin,
    Leader,
    Deputy,
    Healer,
    Mediator,
    SeniorWarrior,
    Warrior,
    Apprentice,
    Kit,
    None
}

impl From<char> for UserStatus {
    fn from(value: char) -> Self {
        match value {
            '0' => Self::Unauthorized,
            '1' => Self::Admin,
            '2' => Self::Leader,
            '3' => Self::Deputy,
            '4' => Self::Healer,
            '5' => Self::Mediator,
            '6' => Self::SeniorWarrior,
            '7' => Self::Warrior,
            '8' => Self::Apprentice,
            '9' => Self::Kit,
            _ => Self::None
        }
    }
}

#[derive(Database)]
#[database("main")]
pub struct Chat(sqlx::SqlitePool);

#[derive(Debug, Clone, Deserialize)]
#[serde(crate = "rocket::serde")]
pub struct Auth {
    pub username: String,
    pub password: String
}

#[derive(Debug, Clone, Deserialize, Serialize)]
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
            "SELECT username, color, password, status FROM user WHERE id = ?",
            self.author
        )
        .fetch_optional(&mut *db)
        .await?;

        if let Some(u) = user {
            return Ok(User {
                id: self.author,
                username: u.username,
                color: u.color as u32,
                password: u.password,
                status: u.status as u32,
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

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(crate = "rocket::serde")]
pub struct User {
    #[serde(skip_deserializing)]
    pub id: u32,
    pub username: String,
    pub color: u32,
    pub password: String,

    #[serde(skip_deserializing)]
    pub status: u32

}
