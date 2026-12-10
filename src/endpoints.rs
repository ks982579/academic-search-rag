//! Where the two services listen; shared by `index` and `search`.

pub struct Endpoints<'a> {
    pub database: &'a str,
    pub ollama: &'a str,
}
