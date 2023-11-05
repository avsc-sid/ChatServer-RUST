pub fn nibble_to_hexchar(b: &u8) -> char {
    match b {
        0 => '0',
        1 => '1',
        2 => '2',
        3 => '3',
        4 => '4',
        5 => '5',
        6 => '6',
        7 => '7',
        8 => '8',
        9 => '9',
        10 => 'a',
        11 => 'b',
        12 => 'c',
        13 => 'd',
        14 => 'e',
        15 => 'f',
        _ => '0', // this should never happen
    }
}

pub fn u8_to_hex_string(b: &u8) -> [char; 2] {
    let upper = nibble_to_hexchar(&((b & 0xf0) >> 4));
    let lower = nibble_to_hexchar(&(b & 0x0f));
    [upper, lower]
}


pub fn sanitize_html(html: &String) -> String {
     // this algorithm right now is very basic.. it closes open html
     let mut open_html = false;
 
     for c in html.chars() {
         if c == '<' {
             if open_html {
                 return "<i>Invalid opening bracket in HTML.</i>".to_string();
             } 
 
             open_html = true;
         } 
 
         if c == '>' {
             if !open_html {
                 return "<i>Invalid closing bracket in HTML.</i>".to_string();
             } 
 
             open_html = false;

         } 

    } 

    if open_html {
        return format!("{}>", html);
    } 
    html.to_string()
} 

#[macro_export]
macro_rules! escape_html {
    ($html:expr) => {{
        $html
        .replace("<", "&lt;")
        .replace(">", "&gt;")
        .replace("\"", "&quot;")
        .replace("'", "&apos;")
        
    }};
}

#[macro_export]
macro_rules! create_enums {
    ($($name:ident: [$($count:literal => $variants:ident),*]),+) => {
        $(
            #[derive(Debug, Clone, Copy, PartialEq)]
            pub enum $name {
                $(
                    $variants = $count
                ),*
                ,None = 127 
            }

            impl fmt::Display for $name {
                fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
                    match *self {
                        $(
                            $name::$variants => write!(f, stringify!($variants))
                        ),*
                        ,$name::None => write!(f, "None"),
                    }
                } 
            } 

            impl std::str::FromStr for $name {
                type Err = ();

                fn from_str(s: &str) -> Result<Self, Self::Err> {
                    if let Some(c) = s.chars().next() {
                        return Ok(Self::from(c));
                    }

                    Err(())
                }
            }

            impl From<char> for $name {
                fn from(value: char) -> Self {
                    match value as i8 - '0' as i8 {
                        $(
                            $count => Self::$variants,
                        )*
                        _ => Self::None
                    }
                }
            }

            impl $name {
                #[allow(dead_code)]
                pub fn from_int_unchecked(num: u8) -> Self {
                    unsafe { std::mem::transmute(num) }
                }
            }
        )+
    }
}

#[macro_export]
macro_rules! dotenv_get {
    ($var:expr) => {
        dotenv::var($var).expect(concat!("Missing ", $var, " environmental variable"))
    };
    ($var:expr, $parse_as:ty) => {
        dotenv::var($var)
            .expect(concat!("Missing ", $var, " environmental variable"))
            .parse::<$parse_as>()
            .expect(concat!($var, " must be valid ", stringify!($parse_as)))
    };
}

#[macro_export]
macro_rules! db_exists {
    (token: $token:expr, $db:expr) => {{
        let query = sqlx::query!(
            "SELECT COUNT(token) AS count FROM token WHERE token = ?;",
            $token
        )
        .fetch_one(&mut *$db)
        .await?;

        query.count > 0
    }};
    (id: $id:expr, $db:expr) => {{
        let query = sqlx::query!("SELECT COUNT(id) AS count FROM user WHERE id = ?;", $id)
            .fetch_one(&mut *$db)
            .await?;

        query.count > 0
    }};
    (username: $username:expr, $db:expr) => {{
        let query = sqlx::query!(
            "SELECT COUNT(username) AS count FROM user WHERE username = ?;",
            $username
        )
        .fetch_one(&mut *$db)
        .await?;

        query.count > 0
    }};
}

#[macro_export]
macro_rules! db_get {
    (token: $jar:expr) => {{
        let token = $jar.get_private("token");

        if token.is_none() {
            None
        } else {
            let token= token.unwrap();
            let token_value = token.value().to_string();
            Some(token_value)
        } 
    }};
    (id: $token:expr, $db:expr) => {{
        let query = sqlx::query!("SELECT user_id AS value FROM token WHERE token = ?;", $token)
            .fetch_one(&mut *$db)
            .await;

        if let Ok(id) = query {
            Some(id.value)
        } else {
            None
        } 
    }};
    (name: $token:expr, $db:expr) => {{
        let id = db_get!(id: $token, $db);
        let query = sqlx::query!("SELECT username AS value FROM user WHERE id = ?;", id)
            .fetch_one(&mut *$db)
            .await;

        if let Ok(name) = query {
            Some(name.value)
        } else {
            None
        } 
    }};
} 

// this macro simplifies the process of sending one page over another based on authorization
// status.
#[macro_export]
macro_rules! authed_page_changer {
    ($db:expr, $config:expr, $jar:expr, $authed_file:expr, $unauthed_file:expr) => {
        {
            // check if logged in
            let token = $jar.get_private("token");

            if let Some(token) = token {
                let token_value = token.value();

                if db_exists!(token: token_value, $db) {
                    return Ok(NamedFile::open(format!("{}/{}.html", $config.static_path, $authed_file)).await?);
                } else {
                    return Ok(NamedFile::open(format!("{}/{}.html", $config.static_path, $unauthed_file)).await?);
                }
            }

            Ok(NamedFile::open(format!("{}/{}.html", $config.static_path, $unauthed_file)).await?)
        }
    };
}

// this macro checks if someone is admin
#[macro_export]
macro_rules! is_admin {
    ($db:expr, $jar:expr) => {{
        // check if logged in
        let token = $jar.get_private("token");

        if let Some(token) = token {
            let token_value = token.value();

            // get the user id first
            let user_info = sqlx::query!("SELECT user_id FROM token WHERE token = ?;", token_value)
                .fetch_optional(&mut *$db)
                .await;

            if let Ok(Some(u)) = user_info {
                // are they admin
                let admin = sqlx::query!("SELECT status FROM user WHERE id = ?;", u.user_id)
                    .fetch_optional(&mut *$db)
                    .await;

                if let Ok(Some(status)) = admin {
                    // admin is any negative number
                    status.status <= 0
                } else {
                    false
                }
            } else {
                false
            }
        } else {
            false
        }
    }};
}

#[macro_export]
macro_rules! is_too_light {
    ($color:expr) => {{
        // per ITU-R BT.709
        let r = ($color >> 16) & 0xff;
        let g = ($color >> 8 ) & 0xff;
        let b = ($color      ) & 0xff;

        0.2126 * (r as f32) + 0.7152 * (g as f32) + 0.0722 * (b as f32) < 40.0
    }};
}

