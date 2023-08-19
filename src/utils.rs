use rand::{distributions::Alphanumeric, Rng};
use crate::*;

pub async fn generate_token() -> String {
    rand::thread_rng()
        .sample_iter(&Alphanumeric)
        .take(TOKEN_LEN)
        .map(char::from)
        .collect()
}

pub async fn generate_id() -> u32 {
    rand::thread_rng()
        .gen_range(ID_MIN_VALUE..ID_MAX_VALUE)
}

pub fn nibble_to_hexchar(b: &u8) -> char  {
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
        _ => '0' // this should never happen
    }
}

pub fn u8_to_hex_string(b: &u8) -> [char; 2] {
    let upper = nibble_to_hexchar(&((b & 0xf0) >> 4));
    let lower = nibble_to_hexchar(&(b & 0x0f));
    [upper, lower]
}

#[macro_export]
macro_rules! create_enums {
    ($($name:ident: [$($count:literal => $variants:ident),*]),+) => {
        $(
            #[derive(Debug, Clone, PartialEq)]
            pub enum $name {
                $(
                    $variants
                ),*
                ,None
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
                    match value {
                        $(
                            $count => Self::$variants,
                        )*
                        _ => Self::None
                    }
                }
            }  
        )+
    }
}

macro_rules! _check_token_exists {
    ($token:expr, $db:item) => {

    }
}