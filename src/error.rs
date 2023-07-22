use rocket::{response::{Responder, Result}, Request, serde::json::{json, Value}};
use thiserror::Error;

#[derive(Error, Debug)]
pub enum Error {
    #[error("Invalid credentials or token")]
    Auth,

    #[error("Internal server error")]
    Rocket(#[from] rocket::Error),

    #[error("Database error")]
    Sql(#[from] sqlx::Error),

    #[error("Not found")]
    NotFound
}

impl<'r> Responder<'r, 'r> for Error {
    fn respond_to(self, request: &'r Request<'_>) -> Result<'r> {
        let json: Value = match self {
            Self::Auth => json!({
                "status": 403,
                "error": "Forbidden",
                "message": "Invalid credentials or token"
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
            })
        };

        json.respond_to(request)
    }
}