-- Add migration script here
PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS "messages" (
	"id"	INTEGER NOT NULL UNIQUE,
	"author"	INTEGER NOT NULL,
	"timestamp"	INTEGER NOT NULL,
	"content"	INTEGER NOT NULL,
	"repliedTo"	INTEGER,
	PRIMARY KEY("id"),
	FOREIGN KEY("author") REFERENCES "user"("id"),
	FOREIGN KEY("repliedTo") REFERENCES "messages"("id")
);

CREATE TABLE IF NOT EXISTS "pins" (
	"msg"	INTEGER NOT NULL UNIQUE,
	"timestamp"	INTEGER NOT NULL,
	FOREIGN KEY("msg") REFERENCES "messages"("id") ON DELETE CASCADE,
	PRIMARY KEY("msg")
);

CREATE TABLE IF NOT EXISTS "tokens" (
    "token" TEXT NOT NULL UNIQUE,
    "userid" INTEGER NOT NULL,
    PRIMARY KEY("token"),
    FOREIGN KEY("userid") REFERENCES "user"("id") ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS "user" (
	"id"	INTEGER NOT NULL UNIQUE,
	"username"	TEXT NOT NULL UNIQUE,
	"color"	INTEGER NOT NULL,
	"password"	INTEGER NOT NULL,
	"verified"	INTEGER NOT NULL,
	"admin"	INTEGER NOT NULL,
	PRIMARY KEY("id")
);