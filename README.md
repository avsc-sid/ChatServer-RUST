# SkyChat backend
this is the full stack code for skychat, codename `collo`
[view here](https://skyclan.us.to)

## Features 
1. members page
2. built in chat with automatic message loading
3. login and register (with admin approval system!)
4. admin console
5. strong client side password hashing + rehashed on server!

## Todo 
1. Ping other users support (in chat)
2. e2e encryption
3. invite only
4. better noscript/outdated js support
5. better html sanitizer
6. remove bcrypt.js to fully be in public domain (wasm, maybe)
7. better error pages

## Bugs
1. sanitize html
2. " in member name
3. futex bug
4. lots of loadmoremessages

## Install
This has been configured to work pretty well even if it is hosted on a relative path, but just `cargo run -r` will get the job done. This is used with nginx.

## Note
this is very specific for skyclan's purposes and it is highly unlikely you will ever use this. but the source code is available.
