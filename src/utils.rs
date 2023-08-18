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
                    match value as u8 {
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