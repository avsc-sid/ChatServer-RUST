use std::io::Cursor;

use rocket::{response::{Responder, Result}, Request, serde::json::{json, Value, serde_json}, tokio, Response, http::{ContentType, Status}};
use thiserror::Error;

#[derive(Error, Debug)]
pub enum Error {
    #[error("Invalid credentials or token")]
    Auth,

    #[error("Internal server error")]
    FileSystem(#[from] tokio::io::Error),

    #[error("Invalid JSON sent to server")]
    Json(#[from] serde_json::Error),

    #[error("Not found")]
    NotFound,

    #[error("Internal server error")]
    ParseInt(#[from] std::num::ParseIntError),

    #[error("Internal server error")]
    Rocket(#[from] rocket::Error),

    #[error("Database error")]
    Sql(#[from] sqlx::Error),

    #[error("User creation not allowed currently")]
    UserCreation,
}

impl<'r> Responder<'r, 'r> for Error {
    fn respond_to(self, _request: &'r Request<'_>) -> Result<'r> {
        println!("Error: {:?}", self);
        let json: Value = match self {
            Self::Auth => json!({
                "status": 403,
                "error": "Forbidden",
                "message": "Invalid credentials or token"
            }),

            Self::FileSystem(_) => json!({
                "status": 500,
                "error": "Internal Server Error",
                "message": "Error with Server's File System"
            }),

            Self::Json(_) => json!({
                "status": 400,
                "error": "Bad Request",
                "message": "Invalid JSON sent to server"
            }),

            Self::ParseInt(_) => json!({
                "status": 500,
                "error": "Internal Server Error",
                "message": "Could not parse string as integer"
            }),

            Self::Rocket(_) => json!({
                "status": 500,
                "error": "Internal Server Error",
                "message": "No message available"
            }),

            Self::Sql(e) => {
                match e {
                    sqlx::Error::ColumnNotFound(_) | sqlx::Error::RowNotFound => json!({
                        "status": 404,
                        "error": "Not Found",
                        "message": "Requested resource not available"
                    }),
                    _ => json!({
                        "status": 500,
                        "error": "Internal Server Error",
                        "message": "No message available"
                    })
                }
            },

            Self::NotFound => json!({
                "status": 404,
                "error": "Not Found",
                "message": "Requested resource not available"
            }),

            Self::UserCreation => json!({
                "status": 403,
                "error": "Forbidden",
                "message": "User creation not allowed currently"
            }),
        };
        let json_string = json.to_string();

        Response::build()
            .header(ContentType::JSON)
            .status(
                Status::new(json["status"].as_u64().unwrap_or(404) as u16)
            )
            .sized_body(json_string.len(), Cursor::new(json_string))
            .ok()
    }
}
