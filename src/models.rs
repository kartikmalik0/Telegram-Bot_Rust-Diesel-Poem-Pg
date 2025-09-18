use chrono::{ NaiveDateTime };
use diesel::prelude::{ Insertable, Queryable };
use serde::Serialize;

use crate::schema::users;

#[derive(Queryable, Serialize)]
pub struct User {
    pub id: i64,
    pub username: Option<String>,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub language_code: Option<String>,
    pub created_at: NaiveDateTime,
}

#[derive(Insertable, Clone, Serialize)]
#[diesel(table_name = users)]
pub struct NewUser {
    pub id: i64,
    pub username: Option<String>,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub language_code: Option<String>,
}
