# SkyChat backend
this is the full stack code for skychat, codename `collo`
[view here](https://skyclan.us.to)

## Features 
1. members page
2. built in chat 
- automatic message loading
- reply to other people
- partially works without javascript
3. login and register (with admin approval system!)
4. dynamically generated settings
5. strong client side password hashing + rehashed on server!

## Todo 
1. Ping other users support (in chat)
2. e2e encryption
3. invite only
4. better noscript/outdated js support
6. remove bcrypt.js to fully be in public domain (wasm, maybe)

## Bugs
1. sanitize html (CRITICAL) like " in member name
2. futex bug (is it actually resolved?)
3. loadmoremessages doesn't do date thingy
4. parseint error & funny requests should handle correctly
5. concise the code a bit like db_get macro
6. generate secret on first run

## Install
First, `cp .env.example .env` and edit the variables. 
Upgrade toolchain to nightly, install sqlx-cli, and run the following:
```sh
sqlx database create
sqlx migrate run
```

Now, compile and run the executable. You can navigate, either using curl or a web browser, to /auth.html and use one of the following default users:
"spikestar","hey"
"leafshade","hey"

CHANGE THE PASSWORD BEFORE DEPLOYING IN PRODUCTION.

## Note
this is very specific for skyclan's purposes and it is highly unlikely you will ever use this. but the source code is available.
