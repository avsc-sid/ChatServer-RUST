PRAGMA foreign_keys = ON;

CREATE TABLE "messages" (
	"id"	INTEGER NOT NULL UNIQUE,
	"author"	INTEGER NOT NULL,
	"timestamp"	INTEGER NOT NULL,
	"content"	INTEGER NOT NULL,
	"repliedTo"	INTEGER,
	PRIMARY KEY("id"),
	FOREIGN KEY("author") REFERENCES "user"("id"),
	FOREIGN KEY("repliedTo") REFERENCES "messages"("id")
);

CREATE TABLE "pins" (
	"msg"	INTEGER NOT NULL UNIQUE,
	"timestamp"	INTEGER NOT NULL,
	FOREIGN KEY("msg") REFERENCES "messages"("id") ON DELETE CASCADE,
	PRIMARY KEY("msg")
);

CREATE TABLE "user" (
	"id"	INTEGER NOT NULL UNIQUE,
	"username"	TEXT NOT NULL,
	"color"	INTEGER NOT NULL,
	"password"	INTEGER NOT NULL,
	"verified"	INTEGER NOT NULL,
	"admin"	INTEGER NOT NULL,
	PRIMARY KEY("id")
);