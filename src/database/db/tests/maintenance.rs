// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! `db::maintenance` against a real PostgreSQL (DATABASE_URL, a superuser in
//! development and CI).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use db::maintenance::{self, Dropped, MaintenanceError};
use sqlx::{
    AssertSqlSafe, Connection, PgConnection, PgPool,
    postgres::{PgConnectOptions, PgPoolOptions},
};

fn admin_options() -> PgConnectOptions {
    std::env::var("DATABASE_URL")
        .expect("DATABASE_URL")
        .parse()
        .unwrap()
}

fn unique(prefix: &str) -> String {
    format!("{prefix}_{}", uuid::Uuid::now_v7().simple())
}

async fn admin() -> PgConnection {
    PgConnection::connect_with(&admin_options()).await.unwrap()
}

/// Runs test-built SQL (names come from `unique`).
async fn run_sql(conn: &mut PgConnection, sql: String) {
    sqlx::raw_sql(AssertSqlSafe(sql))
        .execute(conn)
        .await
        .unwrap();
}

async fn database_exists(name: &str) -> bool {
    sqlx::query_scalar::<_, bool>("select exists (select 1 from pg_database where datname = $1)")
        .bind(name)
        .fetch_one(&mut admin().await)
        .await
        .unwrap()
}

/// Objects left in `public` that are not part of an extension.
async fn public_objects(pool: &PgPool) -> i64 {
    sqlx::query_scalar(
        "select (select count(*) from pg_class c join pg_namespace n on n.oid = c.relnamespace
                 where n.nspname = 'public'
                   and not exists (select 1 from pg_depend d where d.classid = 'pg_class'::regclass
                                   and d.objid = c.oid and d.deptype = 'e'))
              + (select count(*) from pg_proc p join pg_namespace n on n.oid = p.pronamespace
                 where n.nspname = 'public'
                   and not exists (select 1 from pg_depend d where d.classid = 'pg_proc'::regclass
                                   and d.objid = p.oid and d.deptype = 'e'))
              + (select count(*) from pg_type t join pg_namespace n on n.oid = t.typnamespace
                 where n.nspname = 'public' and t.typtype in ('e', 'd', 'r'))",
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

#[sqlx::test(migrations = false)]
async fn wipe_empties_the_schema_and_migrations_run_again(
    _: PgPoolOptions,
    options: PgConnectOptions,
) {
    let pool = PgPool::connect_with(options.clone()).await.unwrap();
    db::migrate::run(&pool).await.unwrap();
    sqlx::query("create type test_enum as enum ('a')")
        .execute(&pool)
        .await
        .unwrap();
    assert!(public_objects(&pool).await > 0);
    pool.close().await;

    let dropped = maintenance::wipe(&options).await.unwrap();
    // Five tables (with the bookkeeping table), two functions, one type.
    assert!(dropped >= 8, "dropped {dropped}");

    let pool = PgPool::connect_with(options).await.unwrap();
    assert_eq!(public_objects(&pool).await, 0);
    assert!(matches!(
        db::migrate::status(&pool).await.unwrap(),
        db::SchemaStatus::Pending { current: None, .. }
    ));
    db::migrate::run(&pool).await.unwrap();
    assert!(db::migrate::status(&pool).await.unwrap().is_up_to_date());
}

#[tokio::test]
async fn drop_removes_a_migrated_database() {
    let name = unique("papyrus_drop_test");
    run_sql(&mut admin().await, format!("create database {name}")).await;
    let options = admin_options().database(&name);
    let pool = PgPool::connect_with(options.clone()).await.unwrap();
    db::migrate::run(&pool).await.unwrap();
    // An open connection does not stop it (WITH (FORCE)).
    let held = pool.acquire().await.unwrap();

    assert_eq!(
        maintenance::drop_database(&options).await.unwrap(),
        Dropped::Dropped
    );
    assert!(!database_exists(&name).await);
    assert_eq!(
        maintenance::drop_database(&options).await.unwrap(),
        Dropped::DidNotExist
    );
    drop(held);
}

#[tokio::test]
async fn drop_by_a_role_that_does_not_own_the_database_is_denied() {
    let name = unique("papyrus_denied_test");
    let role = unique("papyrus_role");
    let password = "role-test-password";
    let mut admin = admin().await;
    run_sql(
        &mut admin,
        format!("create role {role} login password '{password}'"),
    )
    .await;
    run_sql(&mut admin, format!("create database {name}")).await;
    run_sql(
        &mut admin,
        format!("grant all on database {name} to {role}"),
    )
    .await;

    let as_role = admin_options()
        .database(&name)
        .username(&role)
        .password(password);
    let dropped = maintenance::drop_database(&as_role).await;
    let still_there = database_exists(&name).await;

    run_sql(&mut admin, format!("drop database {name} with (force)")).await;
    run_sql(&mut admin, format!("drop role {role}")).await;

    assert!(
        matches!(dropped, Err(MaintenanceError::PermissionDenied(_))),
        "{dropped:?}"
    );
    assert!(still_there);
}

#[sqlx::test(migrations = false)]
async fn wipe_by_a_role_that_owns_nothing_is_denied_and_changes_nothing(
    _: PgPoolOptions,
    options: PgConnectOptions,
) {
    let pool = PgPool::connect_with(options.clone()).await.unwrap();
    db::migrate::run(&pool).await.unwrap();
    let before = public_objects(&pool).await;

    let role = unique("papyrus_role");
    let password = "role-test-password";
    let mut admin = admin().await;
    run_sql(
        &mut admin,
        format!("create role {role} login password '{password}'"),
    )
    .await;
    let as_role = options.clone().username(&role).password(password);
    let wiped = maintenance::wipe(&as_role).await;
    run_sql(&mut admin, format!("drop role {role}")).await;

    assert!(
        matches!(wiped, Err(MaintenanceError::PermissionDenied(_))),
        "{wiped:?}"
    );
    assert_eq!(public_objects(&pool).await, before);
}

#[tokio::test]
async fn an_unreachable_server_is_reported_as_such() {
    let options: PgConnectOptions = "postgres://papyrus:papyrus@127.0.0.1:1/papyrus"
        .parse()
        .unwrap();
    assert!(matches!(
        maintenance::drop_database(&options).await,
        Err(MaintenanceError::Unreachable(_))
    ));
    assert!(matches!(
        maintenance::wipe(&options).await,
        Err(MaintenanceError::Unreachable(_))
    ));
}

#[tokio::test]
async fn protected_databases_are_never_touched() {
    for name in ["postgres", "template1"] {
        let options = admin_options().database(name);
        assert!(matches!(
            maintenance::drop_database(&options).await,
            Err(MaintenanceError::Refused(_))
        ));
        assert!(matches!(
            maintenance::wipe(&options).await,
            Err(MaintenanceError::Refused(_))
        ));
    }
}
