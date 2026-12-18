// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Profile pictures, one per user at most.

use model::{Avatar, ImageFormat, OffsetDateTime, UserId};
use sqlx::PgExecutor;

use crate::Error;

/// A stored profile picture.
#[derive(Debug, Clone)]
pub struct StoredAvatar {
    pub format: ImageFormat,
    pub data: Vec<u8>,
    pub updated_at: OffsetDateTime,
}

/// The user's profile picture, or `None` for the default one.
pub async fn get<'e>(ex: impl PgExecutor<'e>, user: UserId) -> Result<Option<StoredAvatar>, Error> {
    let row = sqlx::query!(
        "select content_type, data, updated_at from user_avatars where user_id = $1",
        user.as_uuid(),
    )
    .fetch_optional(ex)
    .await?;
    row.map(|r| {
        Ok(StoredAvatar {
            format: ImageFormat::from_content_type(&r.content_type)
                .ok_or_else(|| Error::Corrupt(format!("avatar type {}", r.content_type)))?,
            data: r.data,
            updated_at: r.updated_at,
        })
    })
    .transpose()
}

/// Sets or replaces the user's profile picture and returns when it was set.
pub async fn set<'e>(
    ex: impl PgExecutor<'e>,
    user: UserId,
    avatar: &Avatar,
) -> Result<OffsetDateTime, Error> {
    let row = sqlx::query!(
        r#"insert into user_avatars (user_id, content_type, data)
           values ($1, $2, $3)
           on conflict (user_id) do update
               set content_type = excluded.content_type,
                   data = excluded.data,
                   updated_at = greatest(now(), user_avatars.updated_at + interval '1 millisecond')
           returning updated_at"#,
        user.as_uuid(),
        avatar.format().content_type(),
        avatar.data(),
    )
    .fetch_one(ex)
    .await?;
    Ok(row.updated_at)
}

/// Removes the user's profile picture. Returns whether there was one.
pub async fn remove<'e>(ex: impl PgExecutor<'e>, user: UserId) -> Result<bool, Error> {
    let done = sqlx::query!(
        "delete from user_avatars where user_id = $1",
        user.as_uuid()
    )
    .execute(ex)
    .await?;
    Ok(done.rows_affected() > 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use model::{NewUser, Role};
    use sqlx::PgPool;

    fn png(fill: u8) -> Avatar {
        let mut data = b"\x89PNG\r\n\x1a\n".to_vec();
        data.extend([fill; 16]);
        Avatar::new(data).unwrap()
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn set_replace_and_remove(pool: PgPool) {
        let new = NewUser::new("ada@example.com", "Ada", "Lovelace", Role::ReadOnly).unwrap();
        let user = crate::users::create(&mut pool.acquire().await.unwrap(), &new, "hash")
            .await
            .unwrap();
        assert!(get(&pool, user.id).await.unwrap().is_none());
        assert_eq!(
            crate::users::get(&pool, user.id)
                .await
                .unwrap()
                .avatar_updated_at,
            None
        );

        let first = set(&pool, user.id, &png(1)).await.unwrap();
        let stored = get(&pool, user.id).await.unwrap().unwrap();
        assert_eq!(stored.format, ImageFormat::Png);
        assert_eq!(stored.data, png(1).data());
        assert_eq!(
            crate::users::get(&pool, user.id)
                .await
                .unwrap()
                .avatar_updated_at,
            Some(first)
        );

        // Replacing always moves the timestamp on, so clients refetch it.
        let second = set(&pool, user.id, &png(2)).await.unwrap();
        assert!(second > first);
        assert_eq!(
            get(&pool, user.id).await.unwrap().unwrap().data,
            png(2).data()
        );

        assert!(remove(&pool, user.id).await.unwrap());
        assert!(!remove(&pool, user.id).await.unwrap());
        assert!(get(&pool, user.id).await.unwrap().is_none());
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn the_database_refuses_other_types(pool: PgPool) {
        let new = NewUser::new("ada@example.com", "Ada", "Lovelace", Role::ReadOnly).unwrap();
        let user = crate::users::create(&mut pool.acquire().await.unwrap(), &new, "hash")
            .await
            .unwrap();
        let res = sqlx::query("insert into user_avatars (user_id, content_type, data) values ($1, 'image/svg+xml', '\\x3c')")
            .bind(user.id.as_uuid())
            .execute(&pool)
            .await;
        assert!(res.is_err());
    }
}
