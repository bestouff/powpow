use crate::models::{
    self, Cash, CashPaymentType, ContentBlock, ContentImage, Equipment, Membership, Need,
    PaymentHistoryEntry, Photo, PhotoMeta, Pole, Qualification, Role, Session, Staff, StaffQualif,
    User,
};
use anyhow::Result;
use futures_util::StreamExt;
use sqlx::PgPool;
use sqlx::Row;
use std::fmt::Write as _;
use tracing::info;

pub mod auto_import;
pub mod calendar_feed;
pub mod email_change;
pub mod mails;
pub mod manual_import;
pub mod meteo;
pub mod planning;
#[cfg(test)]
mod pole_migration_tests;
#[cfg(test)]
mod regression_tests;
pub mod season_passes;

/// Lifetime of a pending login link (magic link emailed to the staff member).
const LOGIN_TOKEN_LIFETIME: std::time::Duration = std::time::Duration::from_hours(24);
/// Lifetime of an authenticated session once established.
const SESSION_LIFETIME: std::time::Duration = std::time::Duration::from_hours(2160);
/// Maximum number of simultaneous sessions kept per staff member.
const MAX_SESSIONS_PER_STAFF: i64 = 10;

pub async fn setup_database(database_url: &str) -> Result<PgPool> {
    // Redact password from URL before logging (postgres://user:PASSWORD@host/db)
    let redacted = if let Some(at_pos) = database_url.find('@') {
        let prefix = &database_url[..at_pos];
        if let Some(colon_pos) = prefix.rfind(':') {
            format!(
                "{}:****{}",
                &database_url[..colon_pos],
                &database_url[at_pos..]
            )
        } else {
            database_url.to_string()
        }
    } else {
        database_url.to_string()
    };
    info!("Connecting to database: {}", redacted);
    let pool = PgPool::connect(database_url).await?;
    Ok(pool)
}

pub async fn run_migrations(pool: &PgPool) -> Result<i64> {
    info!("Running database migrations");

    // Count existing migrations before running
    let before: i64 =
        sqlx::query_scalar(r"SELECT COUNT(*) FROM _sqlx_migrations WHERE success = true")
            .fetch_one(pool)
            .await
            .unwrap_or(0);

    sqlx::migrate!("./migrations").run(pool).await?;

    // Count after
    let after: i64 =
        sqlx::query_scalar(r"SELECT COUNT(*) FROM _sqlx_migrations WHERE success = true")
            .fetch_one(pool)
            .await
            .unwrap_or(0);

    let applied = after - before;
    if applied > 0 {
        info!("Applied {applied} new migration(s) (total: {after})");
    } else {
        info!("Database already up to date ({after} migrations)");
    }

    Ok(applied)
}

pub async fn upsert_user(pool: &PgPool, user: &User) -> Result<User> {
    let result = sqlx::query_as::<_, User>(
        r"
        INSERT INTO users (
            email, first_name, last_name, phone,
            address, city, zip_code, country, birth_date, created_at, updated_at, last_sync_at
        )
        VALUES ($1.email, $1.first_name, $1.last_name, $1.phone, $1.address, $1.city, $1.zip_code, $1.country, $1.birth_date, $1.created_at, $1.updated_at, $1.last_sync_at)
        ON CONFLICT (email)
        DO UPDATE SET
            first_name = EXCLUDED.first_name,
            last_name = EXCLUDED.last_name,
            phone = EXCLUDED.phone,
            address = EXCLUDED.address,
            city = EXCLUDED.city,
            zip_code = EXCLUDED.zip_code,
            country = EXCLUDED.country,
            birth_date = EXCLUDED.birth_date,
            updated_at = EXCLUDED.updated_at,
            last_sync_at = EXCLUDED.last_sync_at
        RETURNING *
        ",
    )
    .bind(user)
    .fetch_one(pool)
    .await?;

    Ok(result)
}

pub async fn get_users_paginated(pool: &PgPool, limit: i64, offset: i64) -> Result<Vec<User>> {
    let users = sqlx::query_as::<_, User>(
        r"
        SELECT email, first_name, last_name, phone, address, city, zip_code, country,
               birth_date, created_at, updated_at, last_sync_at
        FROM users
        ORDER BY created_at DESC
        LIMIT $1 OFFSET $2
        ",
    )
    .bind(limit)
    .bind(offset)
    .fetch_all(pool)
    .await?;

    Ok(users)
}

pub async fn get_user_by_email(pool: &PgPool, email: String) -> Result<Option<User>> {
    let user = sqlx::query_as::<_, User>(
        r"
        SELECT email, first_name, last_name, phone, address, city, zip_code, country,
               birth_date, created_at, updated_at, last_sync_at
        FROM users
        WHERE email = $1
        ",
    )
    .bind(email)
    .fetch_optional(pool)
    .await?;

    Ok(user)
}

pub async fn count_users(pool: &PgPool) -> Result<i64> {
    let row = sqlx::query("SELECT COUNT(*) as count FROM users")
        .fetch_one(pool)
        .await?;

    let count: i64 = row.try_get("count")?;
    Ok(count)
}

#[allow(dead_code)]
pub async fn get_users_by_email(pool: &PgPool, email: &str) -> Result<Vec<User>> {
    let pattern = format!("%{email}%");
    let users = sqlx::query_as::<_, User>(
        r"
        SELECT email, first_name, last_name, phone, address, city, zip_code, country,
               birth_date, created_at, updated_at, last_sync_at
        FROM users
        WHERE email ILIKE $1
        ORDER BY created_at DESC
        ",
    )
    .bind(pattern)
    .fetch_all(pool)
    .await?;

    Ok(users)
}

#[allow(dead_code)]
pub async fn delete_user(pool: &PgPool, email: &str) -> Result<bool> {
    let result = sqlx::query("DELETE FROM users WHERE email = $1")
        .bind(email)
        .execute(pool)
        .await?;

    Ok(result.rows_affected() > 0)
}

#[allow(dead_code)]
pub async fn get_recent_synced_users(pool: &PgPool, limit: i64) -> Result<Vec<User>> {
    let users = sqlx::query_as::<_, User>(
        r"
        SELECT * FROM users
        WHERE last_sync_at IS NOT NULL
        ORDER BY last_sync_at DESC
        LIMIT $1
        ",
    )
    .bind(limit)
    .fetch_all(pool)
    .await?;

    Ok(users)
}

pub async fn get_recently_synced_users(pool: &PgPool, hours: i64) -> Result<i64> {
    let row = sqlx::query(
        r"
        SELECT COUNT(*) as count FROM users
        WHERE last_sync_at >= NOW() - ($1 * INTERVAL '1 hour')
        ",
    )
    .bind(hours)
    .fetch_one(pool)
    .await?;

    let count: i64 = row.try_get("count")?;
    Ok(count)
}

// Get users with their associated memberships
#[allow(dead_code)]
pub async fn get_users_with_memberships(
    pool: &PgPool,
    limit: i64,
    offset: i64,
) -> Result<Vec<(User, Vec<Membership>)>> {
    let users: Vec<User> = sqlx::query_as::<_, User>(
        r"
        SELECT email, first_name, last_name, phone, address, city, zip_code, country,
               birth_date, created_at, updated_at, last_sync_at
        FROM users
        ORDER BY created_at DESC
        LIMIT $1 OFFSET $2
        ",
    )
    .bind(limit)
    .bind(offset)
    .fetch_all(pool)
    .await?;

    // For each user, get their associated memberships
    let mut result = Vec::new();
    for user in users {
        let memberships = sqlx::query_as::<_, Membership>(
            r"
            SELECT * FROM memberships
            WHERE payer_email = $1 OR email = $1
            ORDER BY order_date DESC
            ",
        )
        .bind(&user.email)
        .fetch_all(pool)
        .await
        .unwrap_or_default();

        result.push((user, memberships));
    }

    Ok(result)
}

// Membership functions
pub async fn upsert_memberships(
    pool: &PgPool,
    memberships: &[(Membership, String)],
) -> Result<usize> {
    let mut tx = pool.begin().await?;
    auto_import::lock_import(&mut tx).await?;
    for (membership, state) in memberships {
        upsert_membership(&mut tx, membership).await?;
        sqlx::query("UPDATE memberships SET source_state = $1 WHERE helloasso_item_id = $2")
            .bind(state)
            .bind(membership.helloasso_item_id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(memberships.len())
}

async fn upsert_membership(
    connection: &mut sqlx::PgConnection,
    membership: &Membership,
) -> Result<Membership> {
    let result = sqlx::query_as::<_, Membership>(
        r"
        INSERT INTO memberships (
            helloasso_order_id, helloasso_item_id, payer_email,
            beneficiary_first_name, beneficiary_last_name, phone, email,
            item_name, item_type, tier_name, amount, order_date, comment,
            created_at, updated_at
        )
        VALUES ($1.helloasso_order_id, $1.helloasso_item_id, $1.payer_email, $1.beneficiary_first_name, $1.beneficiary_last_name, $1.phone, $1.email, $1.item_name, $1.item_type, $1.tier_name, $1.amount, $1.order_date, $1.comment, $1.created_at, $1.updated_at)
        ON CONFLICT (helloasso_item_id)
        DO UPDATE SET
            payer_email = EXCLUDED.payer_email,
            beneficiary_first_name = EXCLUDED.beneficiary_first_name,
            beneficiary_last_name = EXCLUDED.beneficiary_last_name,
            phone = EXCLUDED.phone,
            email = EXCLUDED.email,
            item_name = EXCLUDED.item_name,
            item_type = EXCLUDED.item_type,
            tier_name = EXCLUDED.tier_name,
            amount = EXCLUDED.amount,
            order_date = EXCLUDED.order_date,
            comment = EXCLUDED.comment,
            updated_at = EXCLUDED.updated_at
        RETURNING *
        ",
    )
    .bind(membership)
    .fetch_one(connection)
    .await?;

    Ok(result)
}

#[allow(dead_code)]
pub async fn get_memberships_paginated(
    pool: &PgPool,
    limit: i64,
    offset: i64,
) -> Result<Vec<Membership>> {
    let memberships = sqlx::query_as::<_, Membership>(
        r"
        SELECT * FROM memberships
        ORDER BY order_date DESC
        LIMIT $1 OFFSET $2
        ",
    )
    .bind(limit)
    .bind(offset)
    .fetch_all(pool)
    .await?;

    Ok(memberships)
}

#[allow(dead_code)]
pub async fn count_memberships(pool: &PgPool) -> Result<i64> {
    let row = sqlx::query("SELECT COUNT(*) as count FROM memberships")
        .fetch_one(pool)
        .await?;

    let count: i64 = row.try_get("count")?;
    Ok(count)
}

/// Returns a map from (`helloasso_item_id`, season) to the staff UUID from the payments table.
/// Used to batch-check which memberships have already been imported, avoiding N+1 queries.
pub async fn get_all_imported_item_ids(
    pool: &PgPool,
) -> Result<std::collections::HashMap<(i64, i16), uuid::Uuid>> {
    let rows = sqlx::query(
        r"
        SELECT helloasso_item_id, season, staff FROM payments
        WHERE helloasso_item_id IS NOT NULL
        ",
    )
    .fetch_all(pool)
    .await?;

    let map = rows
        .iter()
        .map(|row| {
            let item_id: i64 = row.get("helloasso_item_id");
            let season: i16 = row.get("season");
            let staff_id: uuid::Uuid = row.get("staff");
            ((item_id, season), staff_id)
        })
        .collect();

    Ok(map)
}

// Staff functions

/// Get a staff member by ID
pub async fn get_staff_by_id(pool: &PgPool, staff_id: uuid::Uuid) -> Result<Option<Staff>> {
    let staff = sqlx::query_as::<_, Staff>(
        r"
        SELECT * FROM staff WHERE id = $1
        ",
    )
    .bind(staff_id)
    .fetch_optional(pool)
    .await?;

    Ok(staff)
}

/// Check if a staff member is chief of any pôle
pub async fn is_chief(pool: &PgPool, staff_id: uuid::Uuid) -> Result<bool> {
    let row = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM roles WHERE staff = $1 AND chief = true)",
    )
    .bind(staff_id)
    .fetch_one(pool)
    .await?;
    Ok(row)
}

/// Get email addresses of all admin staff members
pub async fn get_admin_emails_for_import(pool: &PgPool) -> Result<Vec<String>> {
    let emails = sqlx::query_scalar::<_, String>(
        "SELECT email FROM staff WHERE is_admin = true AND email != '' AND no_import_emails = false",
    )
    .fetch_all(pool)
    .await?;
    Ok(emails)
}

/// Get email addresses of all admin staff members who want the Monday recap
pub async fn get_admin_emails_for_weekly(pool: &PgPool) -> Result<Vec<String>> {
    let emails = sqlx::query_scalar::<_, String>(
        "SELECT email FROM staff WHERE is_admin = true AND email != '' AND no_weekly_emails = false",
    )
    .fetch_all(pool)
    .await?;
    Ok(emails)
}

/// Get chiefs (staff + email) for a given pôle
pub async fn get_chiefs_for_pole(pool: &PgPool, pole_id: uuid::Uuid) -> Result<Vec<Staff>> {
    let chiefs = sqlx::query_as::<_, Staff>(
        r"
        SELECT s.* FROM staff s
        JOIN roles r ON r.staff = s.id
        WHERE r.pole = r.pole AND r.chief = true AND r.pole = $1 AND s.email != ''
        ",
    )
    .bind(pole_id)
    .fetch_all(pool)
    .await?;
    Ok(chiefs)
}

/// Get pôles where a staff member is chief
pub async fn get_chief_poles(pool: &PgPool, staff_id: uuid::Uuid) -> Result<Vec<Pole>> {
    let poles = sqlx::query_as::<_, Pole>(
        r"
        SELECT a.* FROM poles a
        JOIN roles r ON r.pole = a.id
        WHERE r.staff = $1 AND r.chief = true
        ORDER BY a.name
        ",
    )
    .bind(staff_id)
    .fetch_all(pool)
    .await?;
    Ok(poles)
}

/// Get all memberships with their associated user info, with optional search filter
pub async fn get_all_memberships_filtered(
    pool: &PgPool,
    search: Option<&str>,
) -> Result<Vec<(User, Membership)>> {
    let search_pattern = search.map(|s| format!("%{}%", s.to_lowercase()));

    // Use DISTINCT ON to avoid duplicates, then re-order by date (most recent first), donations last for same day
    let rows = if let Some(pattern) = &search_pattern {
        sqlx::query(
            r"
            SELECT * FROM (
                SELECT DISTINCT ON (m.helloasso_item_id)
                    u.email as user_email, u.first_name as user_first_name, u.last_name as user_last_name,
                    u.phone as user_phone, u.address as user_address, u.city as user_city,
                    u.zip_code as user_zip_code, u.country as user_country, u.birth_date as user_birth_date,
                    u.created_at as user_created_at, u.updated_at as user_updated_at, u.last_sync_at as user_last_sync_at,
                    m.*
                FROM memberships m
                LEFT JOIN users u ON m.payer_email = u.email OR m.email = u.email
                WHERE LOWER(COALESCE(m.email, '')) LIKE $1
                   OR LOWER(COALESCE(m.beneficiary_first_name, '')) LIKE $1
                   OR LOWER(COALESCE(m.beneficiary_last_name, '')) LIKE $1
                   OR LOWER(COALESCE(m.payer_email, '')) LIKE $1
                   OR LOWER(COALESCE(u.email, '')) LIKE $1
                   OR LOWER(COALESCE(u.first_name, '')) LIKE $1
                   OR LOWER(COALESCE(u.last_name, '')) LIKE $1
                ORDER BY m.helloasso_item_id, m.order_date DESC
            ) sub
            ORDER BY DATE(sub.order_date) DESC, (sub.item_type = 'Donation') ASC, sub.order_date DESC
            ",
        )
        .bind(pattern)
        .fetch_all(pool)
        .await?
    } else {
        sqlx::query(
            r"
            SELECT * FROM (
                SELECT DISTINCT ON (m.helloasso_item_id)
                    u.email as user_email, u.first_name as user_first_name, u.last_name as user_last_name,
                    u.phone as user_phone, u.address as user_address, u.city as user_city,
                    u.zip_code as user_zip_code, u.country as user_country, u.birth_date as user_birth_date,
                    u.created_at as user_created_at, u.updated_at as user_updated_at, u.last_sync_at as user_last_sync_at,
                    m.*
                FROM memberships m
                LEFT JOIN users u ON m.payer_email = u.email OR m.email = u.email
                ORDER BY m.helloasso_item_id, m.order_date DESC
            ) sub
            ORDER BY DATE(sub.order_date) DESC, (sub.item_type = 'Donation') ASC, sub.order_date DESC
            ",
        )
        .fetch_all(pool)
        .await?
    };

    let mut result = Vec::new();
    for row in rows {
        let user = User {
            email: row
                .try_get::<Option<String>, _>("user_email")?
                .unwrap_or_default(),
            first_name: row.try_get("user_first_name")?,
            last_name: row.try_get("user_last_name")?,
            phone: row.try_get("user_phone")?,
            address: row.try_get("user_address")?,
            city: row.try_get("user_city")?,
            zip_code: row.try_get("user_zip_code")?,
            country: row.try_get("user_country")?,
            birth_date: row.try_get("user_birth_date")?,
            created_at: row
                .try_get::<Option<chrono::DateTime<chrono::Utc>>, _>("user_created_at")?
                .unwrap_or_else(chrono::Utc::now),
            updated_at: row
                .try_get::<Option<chrono::DateTime<chrono::Utc>>, _>("user_updated_at")?
                .unwrap_or_else(chrono::Utc::now),
            last_sync_at: row.try_get("user_last_sync_at")?,
        };

        let membership = Membership {
            helloasso_order_id: row.try_get("helloasso_order_id")?,
            helloasso_item_id: row.try_get("helloasso_item_id")?,
            payer_email: row.try_get("payer_email")?,
            beneficiary_first_name: row.try_get("beneficiary_first_name")?,
            beneficiary_last_name: row.try_get("beneficiary_last_name")?,
            phone: row.try_get("phone")?,
            email: row.try_get("email")?,
            item_name: row.try_get("item_name")?,
            item_type: row.try_get("item_type")?,
            tier_name: row.try_get("tier_name")?,
            amount: row.try_get("amount")?,
            order_date: row.try_get("order_date")?,
            comment: row.try_get("comment")?,
            created_at: row.try_get("created_at")?,
            updated_at: row.try_get("updated_at")?,
        };

        result.push((user, membership));
    }

    Ok(result)
}

/// Members with a payment for this exact season, even if their latest payment
/// is for a later season as well.
pub async fn get_staff_ids_for_season(
    pool: &PgPool,
    season: i16,
) -> Result<std::collections::HashSet<uuid::Uuid>> {
    Ok(
        sqlx::query_scalar::<_, uuid::Uuid>(
            "SELECT DISTINCT staff FROM payments WHERE season = $1",
        )
        .bind(season)
        .fetch_all(pool)
        .await?
        .into_iter()
        .collect(),
    )
}

/// Get all staff members with their latest paid season.
/// Sorted by: chiefs first, then alphabetically by last name, first name.
pub async fn get_all_staff_with_season(pool: &PgPool) -> Result<Vec<(Staff, Option<i16>)>> {
    let rows = sqlx::query(
        r"
        SELECT s.*, MAX(p.season) as latest_season, BOOL_OR(r.chief) as is_chief
        FROM staff s
        LEFT JOIN payments p ON p.staff = s.id
        LEFT JOIN roles r ON r.staff = s.id
        GROUP BY s.id
        ORDER BY is_chief DESC NULLS LAST, s.last_name, s.first_name
        ",
    )
    .fetch_all(pool)
    .await?;

    let mut result = Vec::new();
    for row in rows {
        let staff = Staff {
            id: row.try_get("id")?,
            first_name: row.try_get("first_name")?,
            last_name: row.try_get("last_name")?,
            phone: row.try_get("phone")?,
            email: row.try_get("email")?,
            comment: row.try_get("comment")?,
            is_admin: row.try_get("is_admin")?,
            is_god: row.try_get("is_god")?,
            no_import_emails: row.try_get("no_import_emails")?,
            no_weekly_emails: row.try_get("no_weekly_emails")?,
            newsletter_status: row.try_get("newsletter_status")?,
            created_at: row.try_get("created_at")?,
            updated_at: row.try_get("updated_at")?,
        };
        let latest_season: Option<i16> = row.try_get("latest_season")?;
        result.push((staff, latest_season));
    }

    Ok(result)
}

/// Get all pôles
pub async fn get_all_poles(pool: &PgPool) -> Result<Vec<Pole>> {
    let poles = sqlx::query_as::<_, Pole>(r"SELECT * FROM poles ORDER BY name")
        .fetch_all(pool)
        .await?;

    Ok(poles)
}

/// Whether a validated pôle role grants opening and equipment status management.
pub async fn has_operations_role(pool: &PgPool, staff: uuid::Uuid) -> Result<bool> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (
            SELECT 1 FROM roles r JOIN poles p ON p.id = r.pole
            WHERE r.staff = $1 AND r.validated AND p.can_manage_operations
        )",
    )
    .bind(staff)
    .fetch_one(pool)
    .await?)
}

pub async fn has_cash_role(pool: &PgPool, staff: uuid::Uuid) -> Result<bool> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM roles r JOIN poles p ON p.id = r.pole
         WHERE r.staff = $1 AND r.validated AND p.can_handle_cash)",
    )
    .bind(staff)
    .fetch_one(pool)
    .await?)
}

/// Check whether a chief and a staff member share a pôle, optionally a specific one.
pub async fn chief_manages_staff(
    pool: &PgPool,
    chief: uuid::Uuid,
    staff: uuid::Uuid,
    pole: Option<uuid::Uuid>,
) -> Result<bool> {
    Ok(sqlx::query_scalar(
        r"SELECT EXISTS (
            SELECT 1 FROM roles c JOIN roles r ON r.pole = c.pole
            WHERE c.staff = $1 AND c.chief AND r.staff = $2
              AND ($3::uuid IS NULL OR c.pole = $3)
        )",
    )
    .bind(chief)
    .bind(staff)
    .bind(pole)
    .fetch_one(pool)
    .await?)
}

/// Get roles for a staff member
pub async fn get_staff_roles(pool: &PgPool, staff_id: uuid::Uuid) -> Result<Vec<Role>> {
    let roles = sqlx::query_as::<_, Role>(r"SELECT * FROM roles WHERE staff = $1")
        .bind(staff_id)
        .fetch_all(pool)
        .await?;

    Ok(roles)
}

pub async fn can_register_for_need(
    pool: impl sqlx::PgExecutor<'_>,
    staff: uuid::Uuid,
    need: uuid::Uuid,
) -> Result<bool> {
    Ok(sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM roles r JOIN needs n ON n.pole = r.pole WHERE r.staff = $1 AND n.id = $2 AND r.validated)")
        .bind(staff).bind(need).fetch_one(pool).await?)
}

pub async fn has_current_membership(pool: &PgPool, staff_id: uuid::Uuid) -> Result<bool> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM payments WHERE staff = $1 AND season >= $2)",
    )
    .bind(staff_id)
    .bind(crate::get_current_season())
    .fetch_one(pool)
    .await?)
}

/// Add a role for a staff member
pub async fn add_role(
    pool: &PgPool,
    staff_id: uuid::Uuid,
    pole_id: uuid::Uuid,
    validated: bool,
) -> Result<()> {
    sqlx::query(
        r"
        INSERT INTO roles (staff, pole, validated, chief)
        VALUES ($1, $2, $3, false)
        ON CONFLICT (staff, pole) DO NOTHING
        ",
    )
    .bind(staff_id)
    .bind(pole_id)
    .bind(validated)
    .execute(pool)
    .await?;

    Ok(())
}

/// Remove a role for a staff member
pub async fn remove_role(pool: &PgPool, staff_id: uuid::Uuid, pole_id: uuid::Uuid) -> Result<()> {
    sqlx::query(r"DELETE FROM roles WHERE staff = $1 AND pole = $2")
        .bind(staff_id)
        .bind(pole_id)
        .execute(pool)
        .await?;

    Ok(())
}

/// Remove non-chief roles from staff without a current or future membership.
pub async fn clear_expired_staff_roles(pool: &PgPool, season: i16) -> Result<u64> {
    let result = sqlx::query(
        r"
        DELETE FROM roles r
        WHERE NOT r.chief AND NOT EXISTS (
            SELECT 1 FROM payments p WHERE p.staff = r.staff AND p.season >= $1
        )
        ",
    )
    .bind(season)
    .execute(pool)
    .await?;

    Ok(result.rows_affected())
}

/// Update role properties (validated and/or chief)
/// Note: if chief is set to true, validated is automatically set to true as well
pub async fn update_role(
    pool: &PgPool,
    staff_id: uuid::Uuid,
    pole_id: uuid::Uuid,
    validated: Option<bool>,
    chief: Option<bool>,
) -> Result<()> {
    if let Some(v) = validated {
        sqlx::query(r"UPDATE roles SET validated = $3 WHERE staff = $1 AND pole = $2")
            .bind(staff_id)
            .bind(pole_id)
            .bind(v)
            .execute(pool)
            .await?;
    }

    if let Some(c) = chief {
        // If setting chief to true, also set validated to true
        if c {
            sqlx::query(
                r"UPDATE roles SET chief = $3, validated = true WHERE staff = $1 AND pole = $2",
            )
            .bind(staff_id)
            .bind(pole_id)
            .bind(c)
            .execute(pool)
            .await?;
        } else {
            sqlx::query(r"UPDATE roles SET chief = $3 WHERE staff = $1 AND pole = $2")
                .bind(staff_id)
                .bind(pole_id)
                .bind(c)
                .execute(pool)
                .await?;
        }
    }

    Ok(())
}

/// Get a pôle by ID
pub async fn get_pole_by_id(pool: &PgPool, pole_id: uuid::Uuid) -> Result<Option<Pole>> {
    let pole = sqlx::query_as::<_, Pole>(r"SELECT * FROM poles WHERE id = $1")
        .bind(pole_id)
        .fetch_optional(pool)
        .await?;

    Ok(pole)
}

/// Get all roles
pub async fn get_all_roles(pool: &PgPool) -> Result<Vec<Role>> {
    let roles = sqlx::query_as::<_, Role>(r"SELECT * FROM roles")
        .fetch_all(pool)
        .await?;

    Ok(roles)
}

/// Get all qualifications
pub async fn get_all_qualifications(pool: &PgPool) -> Result<Vec<Qualification>> {
    let qualifications =
        sqlx::query_as::<_, Qualification>(r"SELECT * FROM qualifications ORDER BY name")
            .fetch_all(pool)
            .await?;

    Ok(qualifications)
}

/// Get all staff qualification records
pub async fn get_all_staff_qualifications(pool: &PgPool) -> Result<Vec<StaffQualif>> {
    let staff_qualifs = sqlx::query_as::<_, StaffQualif>(
        r"SELECT id, staff, qualification, obtained_date, training_proof_mime
          FROM staff_qualif ORDER BY obtained_date DESC",
    )
    .fetch_all(pool)
    .await?;

    Ok(staff_qualifs)
}

/// Get qualifications for a specific staff member (joined with qualification name/duration)
pub async fn get_staff_qualifications_for_person(
    pool: &PgPool,
    staff_id: uuid::Uuid,
) -> Result<Vec<(StaffQualif, String, Option<i16>)>> {
    let rows = sqlx::query(
        r"SELECT sq.id, sq.staff, sq.qualification, sq.obtained_date,
                sq.training_proof_mime, q.name, q.duration
          FROM staff_qualif sq
          JOIN qualifications q ON q.id = sq.qualification
          WHERE sq.staff = $1
          ORDER BY q.name, sq.obtained_date DESC",
    )
    .bind(staff_id)
    .fetch_all(pool)
    .await?;

    let mut results = Vec::new();
    for row in &rows {
        use sqlx::Row;
        let proof_mime: Option<String> = row.try_get("training_proof_mime")?;
        let sq = StaffQualif {
            id: row.try_get("id")?,
            staff: row.try_get("staff")?,
            qualification: row.try_get("qualification")?,
            obtained_date: row.try_get("obtained_date")?,
            has_training_proof: proof_mime.is_some(),
        };
        let name: String = row.try_get("name")?;
        let duration: Option<i16> = row.try_get("duration")?;
        results.push((sq, name, duration));
    }

    Ok(results)
}

/// Create a new qualification type
pub async fn create_qualification(
    pool: &PgPool,
    name: &str,
    duration: Option<i16>,
) -> Result<Qualification> {
    let row = sqlx::query_as::<_, Qualification>(
        r"INSERT INTO qualifications (name, duration) VALUES ($1, $2) RETURNING *",
    )
    .bind(name)
    .bind(duration)
    .fetch_one(pool)
    .await?;

    Ok(row)
}

/// Delete a qualification type (cascades to `staff_qualif`)
pub async fn delete_qualification(pool: &PgPool, id: i32) -> Result<()> {
    sqlx::query(r"DELETE FROM qualifications WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;

    Ok(())
}

/// Add a staff qualification record
pub async fn add_staff_qualif(
    pool: &PgPool,
    staff_id: uuid::Uuid,
    qualification_id: i32,
    obtained_date: chrono::NaiveDate,
) -> Result<StaffQualif> {
    let row = sqlx::query_as::<_, StaffQualif>(
        r"INSERT INTO staff_qualif (staff, qualification, obtained_date) VALUES ($1, $2, $3) RETURNING *",
    )
    .bind(staff_id)
    .bind(qualification_id)
    .bind(obtained_date)
    .fetch_one(pool)
    .await?;

    Ok(row)
}

/// Remove a staff qualification record
pub async fn delete_staff_qualif(pool: &PgPool, id: i32) -> Result<()> {
    sqlx::query(r"DELETE FROM staff_qualif WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;

    Ok(())
}

/// Get all staff qualifications with staff and qualification details (for admin page)
pub async fn get_all_staff_qualifications_detailed(
    pool: &PgPool,
) -> Result<Vec<(StaffQualif, String, String, Option<i16>)>> {
    let rows = sqlx::query(
        r"SELECT sq.id, sq.staff, sq.qualification, sq.obtained_date,
                sq.training_proof_mime,
                s.first_name, s.last_name, q.name AS qual_name, q.duration
         FROM staff_qualif sq
         JOIN staff s ON s.id = sq.staff
         JOIN qualifications q ON q.id = sq.qualification
         ORDER BY s.last_name, s.first_name, q.name, sq.obtained_date DESC",
    )
    .fetch_all(pool)
    .await?;

    let mut results = Vec::new();
    for row in &rows {
        use sqlx::Row;
        let proof_mime: Option<String> = row.try_get("training_proof_mime")?;
        let sq = StaffQualif {
            id: row.try_get("id")?,
            staff: row.try_get("staff")?,
            qualification: row.try_get("qualification")?,
            obtained_date: row.try_get("obtained_date")?,
            has_training_proof: proof_mime.is_some(),
        };
        let first_name: String = row.try_get("first_name")?;
        let last_name: String = row.try_get("last_name")?;
        let staff_name = format!("{first_name} {last_name}");
        let qual_name: String = row.try_get("qual_name")?;
        let duration: Option<i16> = row.try_get("duration")?;
        results.push((sq, staff_name, qual_name, duration));
    }

    Ok(results)
}

/// Set training proof image for a staff qualification
pub async fn set_training_proof(
    pool: &PgPool,
    staff_qualif_id: i32,
    data: &[u8],
    mime: &str,
) -> Result<()> {
    sqlx::query(
        r"UPDATE staff_qualif SET training_proof_data = $1, training_proof_mime = $2 WHERE id = $3",
    )
    .bind(data)
    .bind(mime)
    .bind(staff_qualif_id)
    .execute(pool)
    .await?;

    Ok(())
}

/// Get training proof image for a staff qualification
pub async fn get_training_proof(
    pool: &PgPool,
    staff_qualif_id: i32,
) -> Result<Option<(Vec<u8>, String)>> {
    let row = sqlx::query(
        r"SELECT training_proof_data, training_proof_mime FROM staff_qualif WHERE id = $1",
    )
    .bind(staff_qualif_id)
    .fetch_optional(pool)
    .await?;

    if let Some(row) = row {
        use sqlx::Row;
        let data: Option<Vec<u8>> = row.try_get("training_proof_data")?;
        let mime: Option<String> = row.try_get("training_proof_mime")?;
        if let (Some(data), Some(mime)) = (data, mime) {
            return Ok(Some((data, mime)));
        }
    }

    Ok(None)
}

/// Clear training proof image for a staff qualification
pub async fn clear_training_proof(pool: &PgPool, staff_qualif_id: i32) -> Result<()> {
    sqlx::query(
        r"UPDATE staff_qualif SET training_proof_data = NULL, training_proof_mime = NULL WHERE id = $1",
    )
    .bind(staff_qualif_id)
    .execute(pool)
    .await?;

    Ok(())
}

/// Get the owner (staff UUID) of a staff qualification record
pub async fn get_staff_qualif_owner(
    pool: &PgPool,
    staff_qualif_id: i32,
) -> Result<Option<uuid::Uuid>> {
    let row = sqlx::query(r"SELECT staff FROM staff_qualif WHERE id = $1")
        .bind(staff_qualif_id)
        .fetch_optional(pool)
        .await?;

    if let Some(row) = row {
        use sqlx::Row;
        let staff: uuid::Uuid = row.try_get("staff")?;
        return Ok(Some(staff));
    }

    Ok(None)
}

/// Update a staff member's comment
pub async fn update_staff_comment(
    pool: &PgPool,
    staff_id: uuid::Uuid,
    comment: &str,
) -> Result<()> {
    sqlx::query(r"UPDATE staff SET comment = $2, updated_at = NOW() WHERE id = $1")
        .bind(staff_id)
        .bind(comment)
        .execute(pool)
        .await?;

    Ok(())
}

/// Resolve all names sharing notification addresses, including household members.
pub async fn get_notification_recipients(
    pool: &PgPool,
    emails: &[String],
) -> Result<Vec<crate::email_recipients::EmailRecipient>> {
    let emails: Vec<String> = emails
        .iter()
        .map(|email| email.trim().to_lowercase())
        .collect();
    let people = sqlx::query_as::<_, (String, String, String)>(
        "SELECT addresses.email, COALESCE(s.first_name, ''), COALESCE(s.last_name, '')
         FROM unnest($1::text[]) AS addresses(email)
         LEFT JOIN staff s ON LOWER(TRIM(s.email)) = addresses.email
         ORDER BY addresses.email, s.last_name, s.first_name, s.id",
    )
    .bind(&emails)
    .fetch_all(pool)
    .await?;
    Ok(crate::email_recipients::group_recipients(
        people
            .iter()
            .map(|(email, first, last)| (email.as_str(), first.as_str(), last.as_str())),
    ))
}

/// Update a staff member's email and phone
pub async fn update_staff_contact(
    pool: &PgPool,
    staff_id: uuid::Uuid,
    email: &str,
    phone: Option<&str>,
) -> Result<()> {
    sqlx::query(r"UPDATE staff SET email = $2, phone = $3, updated_at = NOW() WHERE id = $1")
        .bind(staff_id)
        .bind(email)
        .bind(phone)
        .execute(pool)
        .await?;

    Ok(())
}

/// Get payment history for a staff member (both `HelloAsso` and cash payments)
pub async fn get_staff_payment_history(
    pool: &PgPool,
    staff_id: uuid::Uuid,
) -> Result<Vec<PaymentHistoryEntry>> {
    let rows = sqlx::query(
        r"SELECT
            p.id AS payment_id,
            p.season,
            CASE WHEN p.helloasso_item_id IS NOT NULL THEN 'helloasso' ELSE c.payment_method END AS source,
            m.order_date AS ha_date,
            c.date AS cash_date,
            COALESCE(m.amount, c.amount) AS amount,
            m.item_type AS ha_item_type,
            c.payment_type AS cash_payment_type,
            m.beneficiary_first_name AS ha_first_name,
            m.beneficiary_last_name AS ha_last_name,
            c.first_name AS cash_first_name,
            c.last_name AS cash_last_name,
            COALESCE(m.email, c.email) AS email,
            COALESCE(m.phone, c.phone) AS phone,
            m.payer_email
        FROM payments p
        LEFT JOIN memberships m ON p.helloasso_item_id = m.helloasso_item_id
        LEFT JOIN cash c ON p.cash_id = c.id
        WHERE p.staff = $1
        ORDER BY COALESCE(m.order_date, c.date::timestamptz) DESC",
    )
    .bind(staff_id)
    .fetch_all(pool)
    .await?;

    let mut entries = Vec::new();
    for row in &rows {
        let source: String = row.get("source");
        let is_helloasso = source == "helloasso";

        let date = if is_helloasso {
            let d: Option<chrono::DateTime<chrono::Utc>> = row.get("ha_date");
            d.map(|d| d.format("%d/%m/%Y").to_string())
        } else {
            let d: Option<chrono::NaiveDate> = row.get("cash_date");
            d.map(|d| d.format("%d/%m/%Y").to_string())
        };

        let item_type = if is_helloasso {
            let t: Option<String> = row.get("ha_item_type");
            match t.as_deref() {
                Some("Donation") => "Don".to_string(),
                _ => "Adhésion".to_string(),
            }
        } else {
            let payment_type: CashPaymentType = row.get("cash_payment_type");
            payment_type.label().to_string()
        };

        let first_name = if is_helloasso {
            let n: Option<String> = row.get("ha_first_name");
            n.unwrap_or_default()
        } else {
            let n: Option<String> = row.get("cash_first_name");
            n.unwrap_or_default()
        };

        let last_name = if is_helloasso {
            let n: Option<String> = row.get("ha_last_name");
            n.unwrap_or_default()
        } else {
            let n: Option<String> = row.get("cash_last_name");
            n.unwrap_or_default()
        };

        entries.push(PaymentHistoryEntry {
            payment_id: row.get("payment_id"),
            season: row.get("season"),
            source,
            date,
            amount: row.get("amount"),
            item_type,
            first_name,
            last_name,
            email: row.get("email"),
            phone: row.get("phone"),
            payer_email: row.get("payer_email"),
        });
    }

    Ok(entries)
}

/// Get the season and source of a payment, verifying it belongs to the given staff member.
/// Returns `(season, is_helloasso)`.
pub async fn get_payment_season(
    pool: &PgPool,
    payment_id: uuid::Uuid,
    staff_id: uuid::Uuid,
) -> Result<Option<(i16, bool)>> {
    let row: Option<(i16, bool)> = sqlx::query_as(
        r"SELECT season, (helloasso_item_id IS NOT NULL) AS is_ha
          FROM payments WHERE id = $1 AND staff = $2",
    )
    .bind(payment_id)
    .bind(staff_id)
    .fetch_optional(pool)
    .await?;

    Ok(row)
}

/// Information about what would be affected by unimporting a payment.
pub struct UnimportConsequences {
    /// Number of presence slots the staff has in the season date range.
    pub presences: i64,
    /// Number of roles (pôle memberships) the staff has.
    pub roles: i64,
    /// Number of other payments this staff has (excluding the one being removed).
    pub other_payments: i64,
}

/// Count the consequences of unimporting a payment for a given staff member and season.
pub async fn get_unimport_consequences(
    pool: &PgPool,
    staff_id: uuid::Uuid,
    payment_id: uuid::Uuid,
    season: i16,
) -> Result<UnimportConsequences> {
    // Season N runs from June of N-1 through May of N.
    let season_start =
        chrono::NaiveDate::from_ymd_opt(i32::from(season) - 1, 6, 1).unwrap_or_default();
    let season_end = chrono::NaiveDate::from_ymd_opt(i32::from(season), 5, 31).unwrap_or_default();

    let presence_count: i64 = sqlx::query_scalar(
        r"SELECT COUNT(*) FROM presence pr
          JOIN needs n ON pr.needs = n.id
          WHERE pr.staff = $1 AND n.day >= $2 AND n.day <= $3",
    )
    .bind(staff_id)
    .bind(season_start)
    .bind(season_end)
    .fetch_one(pool)
    .await?;

    let role_count: i64 = sqlx::query_scalar(r"SELECT COUNT(*) FROM roles WHERE staff = $1")
        .bind(staff_id)
        .fetch_one(pool)
        .await?;

    let other_payment_count: i64 =
        sqlx::query_scalar(r"SELECT COUNT(*) FROM payments WHERE staff = $1 AND id != $2")
            .bind(staff_id)
            .bind(payment_id)
            .fetch_one(pool)
            .await?;

    Ok(UnimportConsequences {
        presences: presence_count,
        roles: role_count,
        other_payments: other_payment_count,
    })
}

/// Delete a payment record by its ID. Returns the staff UUID it was linked to.
pub async fn delete_payment(pool: &PgPool, payment_id: uuid::Uuid) -> Result<uuid::Uuid> {
    let mut tx = pool.begin().await?;
    auto_import::lock_import(&mut tx).await?;
    let row = sqlx::query(
        "DELETE FROM payments WHERE id = $1 RETURNING staff, helloasso_item_id, cash_id",
    )
    .bind(payment_id)
    .fetch_one(&mut *tx)
    .await?;
    let staff_id = row.get("staff");
    let source = row.get::<Option<i64>, _>("helloasso_item_id").map_or_else(
        || crate::auto_import::Source::Cash(row.get("cash_id")),
        crate::auto_import::Source::HelloAsso,
    );
    auto_import::mark_review(
        &mut tx,
        source,
        "Désimporté manuellement : décision administrateur requise",
    )
    .await?;
    tx.commit().await?;
    Ok(staff_id)
}

// Cash payment functions

pub struct NewCashPayment<'a> {
    pub first_name: &'a str,
    pub last_name: &'a str,
    pub email: Option<&'a str>,
    pub phone: Option<&'a str>,
    pub date: chrono::NaiveDate,
    pub amount: i32,
    pub payment_type: CashPaymentType,
    pub payment_method: &'a str,
}

/// Create a new cash/check payment record.
pub async fn create_cash_payment(pool: &PgPool, payment: &NewCashPayment<'_>) -> Result<Cash> {
    let first_name = crate::auto_import::capitalize_words(payment.first_name);
    let last_name = crate::auto_import::capitalize_words(payment.last_name);
    let cash = sqlx::query_as::<_, Cash>(
        r"
        INSERT INTO cash (first_name, last_name, email, phone, date, amount, payment_type, payment_method)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        RETURNING *
        ",
    )
    .bind(first_name)
    .bind(last_name)
    .bind(payment.email)
    .bind(payment.phone)
    .bind(payment.date)
    .bind(payment.amount)
    .bind(payment.payment_type)
    .bind(payment.payment_method)
    .fetch_one(pool)
    .await?;

    Ok(cash)
}

/// Link a cash payment to a staff member by creating a payment record
#[allow(dead_code)]
pub async fn link_cash_to_staff(
    pool: &PgPool,
    cash_id: uuid::Uuid,
    staff_id: uuid::Uuid,
    season: i16,
) -> Result<()> {
    sqlx::query(
        r"
        INSERT INTO payments (season, helloasso_item_id, cash_id, staff)
        VALUES ($1, NULL, $2, $3)
        ",
    )
    .bind(season)
    .bind(cash_id)
    .bind(staff_id)
    .execute(pool)
    .await?;

    Ok(())
}

/// Get all cash payments
pub async fn get_all_cash_payments(pool: &PgPool) -> Result<Vec<Cash>> {
    let payments = sqlx::query_as::<_, Cash>(r"SELECT * FROM cash ORDER BY date DESC")
        .fetch_all(pool)
        .await?;

    Ok(payments)
}

/// Check if a staff/payment exists for a given cash payment
pub async fn get_staff_for_cash(pool: &PgPool, cash_id: uuid::Uuid) -> Result<Option<uuid::Uuid>> {
    let row: Option<(uuid::Uuid,)> =
        sqlx::query_as(r"SELECT staff FROM payments WHERE cash_id = $1")
            .bind(cash_id)
            .fetch_optional(pool)
            .await?;

    Ok(row.map(|(id,)| id))
}

/// Count memberships not yet imported (no payment record for their season)
pub async fn count_unimported_memberships(pool: &PgPool, current_season: i16) -> Result<i64> {
    let row = sqlx::query(
        r"
        SELECT COUNT(*) as count FROM memberships m
        WHERE (m.item_type IS NULL OR m.item_type NOT IN ('Registration', 'SeasonPass', 'Donation'))
        AND NOT EXISTS (
            SELECT 1 FROM payments p
            WHERE p.helloasso_item_id = m.helloasso_item_id
            AND p.season = (
                CASE
                    WHEN m.order_date IS NULL THEN $1
                    WHEN EXTRACT(MONTH FROM m.order_date) >= 6
                    THEN EXTRACT(YEAR FROM m.order_date)::smallint + 1
                    ELSE EXTRACT(YEAR FROM m.order_date)::smallint
                END
            )
        )
        ",
    )
    .bind(current_season)
    .fetch_one(pool)
    .await?;

    let count: i64 = row.try_get("count")?;
    Ok(count)
}

/// Count cash memberships not yet linked to a staff member.
pub async fn count_unimported_cash(pool: &PgPool) -> Result<i64> {
    let row = sqlx::query(
        r"
        SELECT COUNT(*) as count FROM cash c
        WHERE c.payment_type = 'membership' AND NOT EXISTS (
            SELECT 1 FROM payments p WHERE p.cash_id = c.id
        )
        ",
    )
    .fetch_one(pool)
    .await?;

    let count: i64 = row.try_get("count")?;
    Ok(count)
}

// Calendar / presence functions

/// Get a pôle by slug
pub async fn get_pole_by_slug(pool: &PgPool, slug: &str) -> Result<Option<Pole>> {
    let pole = sqlx::query_as::<_, Pole>(r"SELECT * FROM poles WHERE slug = $1")
        .bind(slug)
        .fetch_optional(pool)
        .await?;

    Ok(pole)
}

/// Get all needs for a pôle, ordered by day
pub async fn get_needs_for_pole(pool: &PgPool, pole_id: uuid::Uuid) -> Result<Vec<Need>> {
    let needs = sqlx::query_as::<_, Need>(r"SELECT * FROM needs WHERE pole = $1 ORDER BY day")
        .bind(pole_id)
        .fetch_all(pool)
        .await?;

    Ok(needs)
}

/// Batch fetch presence records for a set of need IDs
/// Returns (`needs_id`, `staff_id`, `first_half`, `second_half`)
pub async fn get_presence_for_needs(
    pool: &PgPool,
    need_ids: &[uuid::Uuid],
) -> Result<Vec<(uuid::Uuid, uuid::Uuid, bool, bool)>> {
    let rows = sqlx::query(
        r"SELECT needs, staff, first_half, second_half FROM presence WHERE needs = ANY($1)",
    )
    .bind(need_ids)
    .fetch_all(pool)
    .await?;

    let mut result = Vec::new();
    for row in rows {
        result.push((
            row.try_get("needs")?,
            row.try_get("staff")?,
            row.try_get("first_half")?,
            row.try_get("second_half")?,
        ));
    }

    Ok(result)
}

/// Get staff with a role in this pôle
/// Sorted: chiefs first, then alphabetically by last name
pub async fn get_staff_for_pole(pool: &PgPool, pole_id: uuid::Uuid) -> Result<Vec<Staff>> {
    let staff = sqlx::query_as::<_, Staff>(
        r"
        SELECT s.* FROM staff s
        JOIN roles r ON r.staff = s.id AND r.pole = $1
        ORDER BY r.chief DESC, s.last_name, s.first_name
        ",
    )
    .bind(pole_id)
    .fetch_all(pool)
    .await?;

    Ok(staff)
}

/// Get upcoming needs with their deficit (quantity - filled) for the next N days.
/// Returns (day, `pole_name`, quantity, minimum half-day coverage) rows.
pub async fn get_upcoming_needs_deficit(
    pool: &PgPool,
    from: chrono::NaiveDate,
    to: chrono::NaiveDate,
) -> Result<Vec<(chrono::NaiveDate, String, i16, i64)>> {
    let rows = sqlx::query(
        r"
        SELECT n.day, a.name AS pole_name, n.quantity,
               LEAST(COUNT(DISTINCT p.staff) FILTER (WHERE p.first_half),
                     COUNT(DISTINCT p.staff) FILTER (WHERE p.second_half)) AS filled
        FROM needs n
        JOIN poles a ON a.id = n.pole
        LEFT JOIN presence p ON p.needs = n.id AND (p.first_half OR p.second_half)
        WHERE n.day >= $1 AND n.day <= $2
        GROUP BY n.id, a.name
        ORDER BY n.day, a.name
        ",
    )
    .bind(from)
    .bind(to)
    .fetch_all(pool)
    .await?;

    let mut result = Vec::new();
    for row in rows {
        result.push((
            row.try_get("day")?,
            row.try_get("pole_name")?,
            row.try_get("quantity")?,
            row.try_get("filled")?,
        ));
    }

    Ok(result)
}

/// Get all distinct days that have at least one need (for calendar highlighting)
pub async fn get_all_need_days(pool: &PgPool) -> Result<Vec<chrono::NaiveDate>> {
    let rows = sqlx::query(r"SELECT DISTINCT day FROM needs ORDER BY day")
        .fetch_all(pool)
        .await?;

    let mut result = Vec::new();
    for row in rows {
        result.push(row.try_get("day")?);
    }
    Ok(result)
}

/// Get all needs for a given day (across all pôles)
pub async fn get_needs_for_day(pool: &PgPool, day: chrono::NaiveDate) -> Result<Vec<Need>> {
    let needs = sqlx::query_as::<_, Need>(r"SELECT * FROM needs WHERE day = $1 ORDER BY pole")
        .bind(day)
        .fetch_all(pool)
        .await?;

    Ok(needs)
}

/// Fetch all future needs together with per-half presence counts.
/// Returns (Need, `first_half_count`, `second_half_count`).
pub async fn get_all_future_needs_with_counts(
    pool: &PgPool,
    from: chrono::NaiveDate,
) -> Result<Vec<(Need, i64, i64)>> {
    let rows = sqlx::query(
        r"
        SELECT n.id, n.day, n.pole, n.quantity, n.minimal_quantity, n.nightly,
               COUNT(DISTINCT CASE WHEN p.first_half  THEN p.staff END) AS h1,
               COUNT(DISTINCT CASE WHEN p.second_half THEN p.staff END) AS h2
        FROM needs n
        LEFT JOIN presence p ON p.needs = n.id
        WHERE n.day >= $1
        GROUP BY n.id
        ORDER BY n.day, n.pole
        ",
    )
    .bind(from)
    .fetch_all(pool)
    .await?;

    let mut result = Vec::new();
    for row in rows {
        let need = Need {
            id: row.try_get("id")?,
            day: row.try_get("day")?,
            pole: row.try_get("pole")?,
            quantity: row.try_get("quantity")?,
            minimal_quantity: row.try_get("minimal_quantity")?,
            nightly: row.try_get("nightly")?,
        };
        result.push((need, row.try_get("h1")?, row.try_get("h2")?));
    }
    Ok(result)
}

/// Upsert a need (INSERT or UPDATE on conflict day+pôle)
pub async fn upsert_need(
    pool: &PgPool,
    pole_id: uuid::Uuid,
    day: chrono::NaiveDate,
    quantity: i16,
    minimal_quantity: i16,
    nightly: bool,
) -> Result<Need> {
    let need = sqlx::query_as::<_, Need>(
        r"
        INSERT INTO needs (day, pole, quantity, minimal_quantity, nightly)
        VALUES ($1, $2, $3, $4, $5)
        ON CONFLICT (day, pole) DO UPDATE SET
            quantity = EXCLUDED.quantity,
            minimal_quantity = EXCLUDED.minimal_quantity,
            nightly = EXCLUDED.nightly
        RETURNING *
        ",
    )
    .bind(day)
    .bind(pole_id)
    .bind(quantity)
    .bind(minimal_quantity)
    .bind(nightly)
    .fetch_one(pool)
    .await?;

    Ok(need)
}

/// Delete a need by (pôle, day). Returns true if a row was deleted.
/// Associated presence rows are removed via ON DELETE CASCADE.
pub async fn delete_need(
    pool: &PgPool,
    pole_id: uuid::Uuid,
    day: chrono::NaiveDate,
) -> Result<bool> {
    let result = sqlx::query(r"DELETE FROM needs WHERE pole = $1 AND day = $2")
        .bind(pole_id)
        .bind(day)
        .execute(pool)
        .await?;

    Ok(result.rows_affected() > 0)
}

// ── Opening days ──────────────────────────────────────────────────────

/// Get all opening days (ordered by day).
#[allow(dead_code)]
pub async fn get_all_opening_days(pool: &PgPool) -> Result<Vec<models::OpeningDay>> {
    let rows = sqlx::query_as::<_, models::OpeningDay>(
        r"SELECT day, status FROM opening_days ORDER BY day",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

/// Get opening days for a set of dates (used when rendering calendar columns).
pub async fn get_opening_days_for_dates(
    pool: &PgPool,
    dates: &[chrono::NaiveDate],
) -> Result<Vec<models::OpeningDay>> {
    if dates.is_empty() {
        return Ok(Vec::new());
    }
    let rows = sqlx::query_as::<_, models::OpeningDay>(
        r"SELECT day, status FROM opening_days WHERE day = ANY($1) ORDER BY day",
    )
    .bind(dates)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

/// Create an inclusive range atomically, skipping existing opening days.
/// Returns the number of new days and default needs.
pub async fn create_opening_days(
    pool: &PgPool,
    start: chrono::NaiveDate,
    end: chrono::NaiveDate,
    needs: Option<&[models::OpeningDayNeed]>,
) -> Result<(u64, u64)> {
    let day_count = (end - start).num_days() + 1;
    anyhow::ensure!(
        (1..=366).contains(&day_count),
        "Sélectionnez entre 1 et 366 jours consécutifs"
    );
    let mut tx = pool.begin().await?;
    if let Some(needs) = needs {
        let mut seen = std::collections::HashSet::new();
        for need in needs {
            models::validate_staffing_thresholds(need.quantity, need.minimal_quantity)
                .map_err(anyhow::Error::msg)?;
            anyhow::ensure!(seen.insert(need.pole_id), "Rôle indiqué plusieurs fois");
            anyhow::ensure!(
                sqlx::query_scalar::<_, bool>("SELECT EXISTS (SELECT 1 FROM poles WHERE id = $1)")
                    .bind(need.pole_id)
                    .fetch_one(&mut *tx)
                    .await?,
                "Rôle inconnu"
            );
        }
        anyhow::ensure!(
            needs.iter().any(|need| need.quantity > 0),
            "Indiquez un besoin pour au moins un rôle"
        );
    }
    let mut days_created = 0;
    let mut needs_created = 0;
    for offset in 0..day_count {
        let day = start + chrono::Duration::days(offset);
        let row = sqlx::query_scalar::<_, chrono::NaiveDate>(
            r"
        INSERT INTO opening_days (day, status) VALUES ($1, 'reserved')
        ON CONFLICT (day) DO NOTHING
        RETURNING day
        ",
        )
        .bind(day)
        .fetch_optional(&mut *tx)
        .await?;

        if row.is_none() {
            continue;
        }
        let created = if let Some(needs) = needs {
            let mut created = 0;
            for need in needs.iter().filter(|need| need.quantity > 0) {
                created += sqlx::query(
                    "INSERT INTO needs (day, pole, quantity, minimal_quantity, nightly) VALUES ($1, $2, $3, $4, $5)
                     ON CONFLICT (day, pole) DO UPDATE SET quantity = EXCLUDED.quantity,
                         minimal_quantity = EXCLUDED.minimal_quantity, nightly = EXCLUDED.nightly",
                )
                .bind(day).bind(need.pole_id).bind(need.quantity).bind(need.minimal_quantity).bind(need.nightly)
                .execute(&mut *tx).await?.rows_affected();
            }
            created
        } else {
            sqlx::query(
                r"INSERT INTO needs (day, pole, quantity, minimal_quantity, nightly)
          SELECT $1, id, opening_day_typical_needed, opening_day_minimal_needed, default_nightly FROM poles
          WHERE opening_day_typical_needed > 0
          ON CONFLICT (day, pole) DO UPDATE SET
              quantity = EXCLUDED.quantity, minimal_quantity = EXCLUDED.minimal_quantity, nightly = EXCLUDED.nightly",
            )
            .bind(day)
            .execute(&mut *tx)
            .await?
            .rows_affected()
        };
        if created == 0
            && !sqlx::query_scalar::<_, bool>("SELECT EXISTS (SELECT 1 FROM needs WHERE day = $1)")
                .bind(day)
                .fetch_one(&mut *tx)
                .await?
        {
            anyhow::bail!(
                "Aucun pôle n'a de besoin par défaut pour un jour d'ouverture. Configurez les pôles avant de créer ce jour."
            );
        }
        days_created += 1;
        needs_created += created;
    }
    tx.commit().await?;
    Ok((days_created, needs_created))
}

/// Update the status of an opening day.
pub async fn update_opening_day_status(
    pool: &PgPool,
    day: chrono::NaiveDate,
    status: models::OpeningDayStatus,
) -> Result<bool> {
    let result = sqlx::query(r"UPDATE opening_days SET status = $2 WHERE day = $1")
        .bind(day)
        .bind(status)
        .execute(pool)
        .await?;
    Ok(result.rows_affected() > 0)
}

/// Delete all needs (and cascade presence) for a given day across all pôles.
#[allow(dead_code)]
pub async fn delete_needs_for_day(pool: &PgPool, day: chrono::NaiveDate) -> Result<u64> {
    let result = sqlx::query(r"DELETE FROM needs WHERE day = $1")
        .bind(day)
        .execute(pool)
        .await?;
    Ok(result.rows_affected())
}

/// Upsert presence; delete row if both halves are false
pub async fn upsert_presence(
    pool: impl sqlx::PgExecutor<'_>,
    needs_id: uuid::Uuid,
    staff_id: uuid::Uuid,
    first_half: bool,
    second_half: bool,
) -> Result<()> {
    if !first_half && !second_half {
        // Delete the row
        sqlx::query(r"DELETE FROM presence WHERE needs = $1 AND staff = $2")
            .bind(needs_id)
            .bind(staff_id)
            .execute(pool)
            .await?;
    } else {
        sqlx::query(
            r"
            INSERT INTO presence (needs, staff, first_half, second_half)
            VALUES ($1, $2, $3, $4)
            ON CONFLICT (needs, staff) DO UPDATE SET
                first_half = EXCLUDED.first_half,
                second_half = EXCLUDED.second_half
            ",
        )
        .bind(needs_id)
        .bind(staff_id)
        .bind(first_half)
        .bind(second_half)
        .execute(pool)
        .await?;
    }

    Ok(())
}

/// Get current presence for a specific need+staff
pub async fn get_presence(
    pool: impl sqlx::PgExecutor<'_>,
    needs_id: uuid::Uuid,
    staff_id: uuid::Uuid,
) -> Result<Option<(bool, bool)>> {
    let row = sqlx::query(
        r"SELECT first_half, second_half FROM presence WHERE needs = $1 AND staff = $2",
    )
    .bind(needs_id)
    .bind(staff_id)
    .fetch_optional(pool)
    .await?;

    match row {
        Some(r) => Ok(Some((r.try_get("first_half")?, r.try_get("second_half")?))),
        None => Ok(None),
    }
}

/// Get a single need by ID
pub async fn get_need_by_id(
    pool: impl sqlx::PgExecutor<'_>,
    need_id: uuid::Uuid,
) -> Result<Option<Need>> {
    let need = sqlx::query_as::<_, Need>(r"SELECT * FROM needs WHERE id = $1")
        .bind(need_id)
        .fetch_optional(pool)
        .await?;
    Ok(need)
}

/// Check whether a staff member already has presence on the same day for a different pôle,
/// on the specified half-day. Returns the conflicting pôle name if found.
pub async fn check_presence_conflict(
    pool: impl sqlx::PgExecutor<'_>,
    staff_id: uuid::Uuid,
    day: chrono::NaiveDate,
    exclude_need_id: uuid::Uuid,
    half: &str,
) -> Result<Option<String>> {
    let half_filter = match half {
        "first" => "p.first_half",
        "second" => "p.second_half",
        _ => return Ok(None),
    };
    // Cannot use a bind parameter inside a column reference, so we use two separate queries.
    let query = format!(
        r"
        SELECT a.name
        FROM presence p
        JOIN needs n ON n.id = p.needs
        JOIN poles a ON a.id = n.pole
        WHERE p.staff = $1
          AND n.day = $2
          AND n.id <> $3
          AND {half_filter}
        LIMIT 1
        "
    );
    let row = sqlx::query_scalar::<_, String>(sqlx::AssertSqlSafe(query))
        .bind(staff_id)
        .bind(day)
        .bind(exclude_need_id)
        .fetch_optional(pool)
        .await?;
    Ok(row)
}

/// Get all upcoming needs (today or later) where a staff member has a role in the pôle,
/// along with the opening status, their presence, and the total staffing for each half-day.
pub async fn get_person_calendar(
    pool: &PgPool,
    staff_id: uuid::Uuid,
) -> Result<Vec<models::PersonCalendarEntry>> {
    let today = chrono::Utc::now().date_naive();
    let rows = sqlx::query_as::<_, models::PersonCalendarEntry>(
        r"
        SELECT n.id, n.day, n.pole, n.quantity, n.minimal_quantity, n.nightly,
               a.name AS pole_name, a.slug AS pole_slug, a.icon AS pole_icon,
               opening.status AS opening_status,
               COALESCE(p.first_half, false) AS first_half,
               COALESCE(p.second_half, false) AS second_half,
               COUNT(all_presence.staff) FILTER (WHERE all_presence.first_half) AS filled_first,
               COUNT(all_presence.staff) FILTER (WHERE all_presence.second_half) AS filled_second
        FROM needs n
        JOIN poles a ON a.id = n.pole
        JOIN roles r ON r.staff = $1 AND r.pole = n.pole
        LEFT JOIN opening_days opening ON opening.day = n.day
        LEFT JOIN presence p ON p.needs = n.id AND p.staff = $1
        LEFT JOIN presence all_presence ON all_presence.needs = n.id
        WHERE n.day >= $2
        GROUP BY n.id, a.name, a.slug, a.icon, opening.status, p.first_half, p.second_half
        ORDER BY n.day, a.name
        ",
    )
    .bind(staff_id)
    .bind(today)
    .fetch_all(pool)
    .await?;

    Ok(rows)
}

/// Update admin flags for a staff member
/// Enforces: `is_god` implies `is_admin`
pub async fn update_staff_admin_flags(
    pool: &PgPool,
    staff_id: uuid::Uuid,
    is_admin: bool,
    is_god: bool,
) -> Result<Staff> {
    // Enforce constraint: is_god implies is_admin
    let is_admin = is_god || is_admin;

    let staff = sqlx::query_as::<_, Staff>(
        r"
        UPDATE staff SET is_admin = $2, is_god = $3, updated_at = NOW()
        WHERE id = $1
        RETURNING *
        ",
    )
    .bind(staff_id)
    .bind(is_admin)
    .bind(is_god)
    .fetch_one(pool)
    .await?;

    Ok(staff)
}

pub async fn update_staff_email_preferences(
    pool: &PgPool,
    staff_id: uuid::Uuid,
    no_import_emails: bool,
    no_weekly_emails: bool,
) -> Result<Staff> {
    let staff = sqlx::query_as::<_, Staff>(
        r"
        UPDATE staff SET no_import_emails = $2, no_weekly_emails = $3, updated_at = NOW()
        WHERE id = $1
        RETURNING *
        ",
    )
    .bind(staff_id)
    .bind(no_import_emails)
    .bind(no_weekly_emails)
    .fetch_one(pool)
    .await?;

    Ok(staff)
}

/// Search staff names for a literal, accent-insensitive substring.
pub async fn search_staff_by_name(pool: &PgPool, query: &str) -> Result<Vec<Staff>> {
    // Accent folding can remove characters, so recheck the effective length in SQL.
    let staff = sqlx::query_as::<_, Staff>(
        r"
        SELECT * FROM staff
        WHERE char_length(unaccent($1)) >= 4
          AND strpos(LOWER(unaccent(first_name || ' ' || last_name)), LOWER(unaccent($1))) > 0
        ORDER BY last_name, first_name
        LIMIT 10
        ",
    )
    .bind(query.trim().to_lowercase())
    .fetch_all(pool)
    .await?;

    Ok(staff)
}

/// Generate a login link token for a staff member. Multiple pending tokens
/// can coexist (one per client/device that needs to log in).
pub async fn create_login_token(
    pool: &PgPool,
    staff_id: uuid::Uuid,
    email: &str,
) -> Result<uuid::Uuid> {
    let mut tx = pool.begin().await?;
    let current: Option<String> =
        sqlx::query_scalar("SELECT email FROM staff WHERE id = $1 FOR UPDATE")
            .bind(staff_id)
            .fetch_optional(&mut *tx)
            .await?;
    anyhow::ensure!(
        current.as_deref() == Some(email),
        "Login address changed; request a new link"
    );
    let token = uuid::Uuid::new_v4();
    let expires_at = chrono::Utc::now() + LOGIN_TOKEN_LIFETIME;
    sqlx::query(
        r"
        INSERT INTO login_tokens (token, staff, expires_at)
        VALUES ($1, $2, $3)
        ",
    )
    .bind(token)
    .bind(staff_id)
    .bind(expires_at)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(token)
}

/// Validate a login link without consuming it or creating a session.
pub async fn login_token_staff(
    pool: &PgPool,
    staff_id: uuid::Uuid,
    token: uuid::Uuid,
) -> Result<Option<Staff>> {
    Ok(sqlx::query_as::<_, Staff>(
        "SELECT s.* FROM login_tokens t JOIN staff s ON s.id = t.staff
         WHERE t.token = $1 AND t.staff = $2 AND t.expires_at > now()",
    )
    .bind(token)
    .bind(staff_id)
    .fetch_optional(pool)
    .await?)
}

#[cfg(test)]
mod login_link_tests {
    #[tokio::test]
    #[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
    async fn login_link_reads_do_not_consume_tokens() -> anyhow::Result<()> {
        let pool = sqlx::postgres::PgPoolOptions::new()
            .max_connections(1)
            .connect(&std::env::var("DATABASE_URL")?)
            .await?;
        // Temporary tables shadow the real tables on this single connection.
        sqlx::raw_sql(
            "CREATE TEMP TABLE staff (id uuid PRIMARY KEY, first_name text, last_name text, email text, phone text, comment text, is_admin bool DEFAULT false, is_god bool DEFAULT false, no_import_emails bool DEFAULT false, no_weekly_emails bool DEFAULT false, newsletter_status text DEFAULT 'subscribed', created_at timestamptz DEFAULT now(), updated_at timestamptz DEFAULT now());
             CREATE TEMP TABLE login_tokens (token uuid PRIMARY KEY, staff uuid, expires_at timestamptz);
             CREATE TEMP TABLE sessions (id uuid);",
        ).execute(&pool).await?;
        let staff = uuid::Uuid::new_v4();
        sqlx::query("INSERT INTO staff (id,first_name,last_name,email,comment) VALUES ($1,'Login','Test','login@example.org','')").bind(staff).execute(&pool).await?;
        let token = super::create_login_token(&pool, staff, "login@example.org").await?;
        sqlx::query("SET default_transaction_read_only = on")
            .execute(&pool)
            .await?;
        for _ in 0..3 {
            assert_eq!(
                super::login_token_staff(&pool, staff, token)
                    .await?
                    .unwrap()
                    .id,
                staff
            );
        }
        assert!(
            super::login_token_staff(&pool, uuid::Uuid::new_v4(), token)
                .await?
                .is_none()
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM login_tokens")
                .fetch_one(&pool)
                .await?,
            1
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM sessions")
                .fetch_one(&pool)
                .await?,
            0
        );
        sqlx::query("SET default_transaction_read_only = off")
            .execute(&pool)
            .await?;
        assert_eq!(
            super::consume_login_token(&pool, staff, token).await?,
            Some(staff)
        );
        assert_eq!(super::consume_login_token(&pool, staff, token).await?, None);
        assert!(
            super::login_token_staff(&pool, staff, token)
                .await?
                .is_none()
        );
        let expired = super::create_login_token(&pool, staff, "login@example.org").await?;
        sqlx::query("UPDATE login_tokens SET expires_at = now() - interval '1 minute'")
            .execute(&pool)
            .await?;
        assert!(
            super::login_token_staff(&pool, staff, expired)
                .await?
                .is_none()
        );
        assert_eq!(
            super::consume_login_token(&pool, staff, expired).await?,
            None
        );
        pool.close().await;
        Ok(())
    }
}

/// Atomically consume a login link token. Succeeds only if it matches the
/// staff, is unused (row is deleted) and not expired. Returns `Some(staff_id)`
/// on success, None if the token is unknown, already used or expired.
pub async fn consume_login_token(
    pool: &PgPool,
    staff_id: uuid::Uuid,
    token: uuid::Uuid,
) -> Result<Option<uuid::Uuid>> {
    let row = sqlx::query_scalar::<_, uuid::Uuid>(
        r"
        DELETE FROM login_tokens
        WHERE token = $1 AND staff = $2 AND expires_at > now()
        RETURNING staff
        ",
    )
    .bind(token)
    .bind(staff_id)
    .fetch_optional(pool)
    .await?;

    Ok(row)
}

/// Create an authenticated session for a staff member, returning the session id.
/// Enforces a soft cap: if the staff member already has `MAX_SESSIONS_PER_STAFF`
/// sessions, the oldest (by `last_seen`) is evicted first.
pub async fn create_session(
    pool: &PgPool,
    staff_id: uuid::Uuid,
    user_agent: Option<&str>,
    ip: Option<&str>,
) -> Result<uuid::Uuid> {
    let mut tx = pool.begin().await?;
    sqlx::query("SELECT id FROM staff WHERE id = $1 FOR UPDATE")
        .bind(staff_id)
        .fetch_one(&mut *tx)
        .await?;
    // Evict the oldest sessions so that the cap is at most `MAX_SESSIONS_PER_STAFF`
    // after the new one is inserted (keep the newest MAX_SESSIONS_PER_STAFF - 1).
    sqlx::query(
        r"
        DELETE FROM sessions
        WHERE staff = $1
          AND id IN (
            SELECT id FROM sessions WHERE staff = $1
            ORDER BY last_seen DESC, created_at DESC, id
            OFFSET $2
          )
        ",
    )
    .bind(staff_id)
    .bind(MAX_SESSIONS_PER_STAFF - 1)
    .execute(&mut *tx)
    .await?;

    let session_id = uuid::Uuid::new_v4();
    let expires_at = chrono::Utc::now() + SESSION_LIFETIME;
    sqlx::query(
        r"
        INSERT INTO sessions (id, staff, expires_at, user_agent, ip)
        VALUES ($1, $2, $3, $4, $5)
        ",
    )
    .bind(session_id)
    .bind(staff_id)
    .bind(expires_at)
    .bind(user_agent)
    .bind(ip)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(session_id)
}

/// Resolve an authenticated session to its staff member. Returns None if the
/// session is unknown or expired. Touches `last_seen` on use.
pub async fn get_session_staff(pool: &PgPool, session_id: uuid::Uuid) -> Result<Option<Staff>> {
    // Only touch last_seen for still-valid sessions, then read the staff row.
    let ready = sqlx::query_as::<_, Staff>(
        r"
        WITH valid AS (
            UPDATE sessions SET last_seen = now()
            WHERE id = $1 AND expires_at > now()
            RETURNING staff
        )
        SELECT s.* FROM staff s
        JOIN valid v ON v.staff = s.id
        ",
    )
    .bind(session_id)
    .fetch_optional(pool)
    .await?;

    Ok(ready)
}

/// Delete a session (logout). Returns true if a session was actually deleted.
pub async fn delete_session(pool: &PgPool, session_id: uuid::Uuid) -> Result<bool> {
    let res = sqlx::query(r"DELETE FROM sessions WHERE id = $1")
        .bind(session_id)
        .execute(pool)
        .await?;

    Ok(res.rows_affected() > 0)
}

/// List the connected sessions for a staff member, most recently seen first.
pub async fn list_sessions(pool: &PgPool, staff_id: uuid::Uuid) -> Result<Vec<Session>> {
    let rows = sqlx::query_as::<_, Session>(
        r"
        SELECT id, staff, created_at, last_seen, expires_at, user_agent, ip
        FROM sessions
        WHERE staff = $1
        ORDER BY last_seen DESC
        ",
    )
    .bind(staff_id)
    .fetch_all(pool)
    .await?;

    Ok(rows)
}

/// Delete one of a staff member's sessions (scoped so callers can only remove
/// sessions belonging to the targeted staff). Returns true if one was deleted.
pub async fn delete_staff_session(
    pool: &PgPool,
    staff_id: uuid::Uuid,
    session_id: uuid::Uuid,
) -> Result<bool> {
    let res = sqlx::query(r"DELETE FROM sessions WHERE id = $1 AND staff = $2")
        .bind(session_id)
        .bind(staff_id)
        .execute(pool)
        .await?;

    Ok(res.rows_affected() > 0)
}

/// Store the Mailchimp status of every staff member (from the pulled member list).
///
/// `statuses` is a list of `(email, status)` where `status` is one of Mailchimp's
/// member statuses (`subscribed`, `unsubscribed`, `non-subscribed`, `cleaned`,
/// `pending`). Only staff whose email appears in the list are updated.
///
/// When `progress` is provided, the `stored` counter is increased after each
/// row so the newsletter page can show a running tally.
pub async fn set_mailchimp_statuses(
    pool: &PgPool,
    statuses: &[(String, String)],
    progress: Option<&crate::mailchimp::SyncProgressHandle>,
) -> Result<usize> {
    let mut updated = 0usize;
    let mut tx = pool.begin().await?;
    for (email, status) in statuses {
        let result = sqlx::query(
            r"
            UPDATE staff SET newsletter_status = $2
            WHERE LOWER(TRIM(email)) = $1
            ",
        )
        .bind(email.trim().to_lowercase())
        .bind(status)
        .execute(&mut *tx)
        .await?;
        updated += usize::try_from(result.rows_affected())?;
        if let Some(progress) = progress {
            let mut p = progress.lock().await;
            p.stored = updated;
        }
    }
    tx.commit().await?;
    Ok(updated)
}

/// Get staff members who are subscribed to the newsletter.
/// Used to push recipients to Mailchimp.
pub async fn get_newsletter_recipients(pool: &PgPool) -> Result<Vec<Staff>> {
    let staff = sqlx::query_as::<_, Staff>(
        r"
        SELECT * FROM staff
        WHERE newsletter_status = 'subscribed' AND TRIM(email) <> ''
        ORDER BY last_name, first_name
        ",
    )
    .fetch_all(pool)
    .await?;

    Ok(staff)
}

/// Get all staff ordered by last name, first name.
/// Used to display the newsletter subscriptions page.
pub async fn get_all_staff_ordered(pool: &PgPool) -> Result<Vec<Staff>> {
    let staff = sqlx::query_as::<_, Staff>(
        r"
        SELECT * FROM staff
        ORDER BY last_name, first_name
        ",
    )
    .fetch_all(pool)
    .await?;

    Ok(staff)
}

/// List names of unimported memberships + cash payments (for daily summary email).
/// Returns (`first_name`, `last_name`, source) where source is "`HelloAsso`" or "Espèces/Chèque".
pub async fn list_unimported_names(
    pool: &PgPool,
    current_season: i16,
) -> Result<Vec<(String, String, String)>> {
    let rows = sqlx::query(
        r"
        SELECT COALESCE(beneficiary_first_name, '') AS first_name, COALESCE(beneficiary_last_name, '') AS last_name, 'HelloAsso' AS source
        FROM memberships m
        WHERE (m.item_type IS NULL OR m.item_type NOT IN ('Registration', 'SeasonPass', 'Donation'))
        AND NOT EXISTS (
            SELECT 1 FROM payments p
            WHERE p.helloasso_item_id = m.helloasso_item_id
            AND p.season = (
                CASE
                    WHEN m.order_date IS NULL THEN $1
                    WHEN EXTRACT(MONTH FROM m.order_date) >= 6
                    THEN EXTRACT(YEAR FROM m.order_date)::smallint + 1
                    ELSE EXTRACT(YEAR FROM m.order_date)::smallint
                END
            )
        )
        UNION ALL
        SELECT first_name, last_name, 'Espèces/Chèque' AS source
        FROM cash c
        WHERE c.payment_type = 'membership' AND NOT EXISTS (
            SELECT 1 FROM payments p WHERE p.cash_id = c.id
        )
        ORDER BY last_name, first_name
        ",
    )
    .bind(current_season)
    .fetch_all(pool)
    .await?;

    let mut result = Vec::new();
    for row in rows {
        result.push((
            row.try_get("first_name")?,
            row.try_get("last_name")?,
            row.try_get("source")?,
        ));
    }

    Ok(result)
}

/// Insert an audit log entry
pub async fn insert_audit(
    pool: &PgPool,
    staff_id: Option<uuid::Uuid>,
    staff_name: &str,
    operation: &str,
    detail: &str,
) -> Result<()> {
    sqlx::query(
        r"INSERT INTO audit (staff_id, staff_name, operation, detail) VALUES ($1, $2, $3, $4)",
    )
    .bind(staff_id)
    .bind(staff_name)
    .bind(operation)
    .bind(detail)
    .execute(pool)
    .await?;

    Ok(())
}

/// Audit log entry returned by queries
pub struct AuditEntry {
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub staff_name: String,
    pub operation: String,
    pub detail: String,
}

/// Get audit log entries, most recent first, with pagination
pub async fn get_audit_log_paginated(
    pool: &PgPool,
    limit: i64,
    offset: i64,
) -> Result<Vec<AuditEntry>> {
    let rows = sqlx::query(
        r"SELECT created_at, staff_name, operation, detail FROM audit ORDER BY created_at DESC LIMIT $1 OFFSET $2",
    )
    .bind(limit)
    .bind(offset)
    .fetch_all(pool)
    .await?;

    let mut result = Vec::new();
    for row in rows {
        result.push(AuditEntry {
            created_at: row.try_get("created_at")?,
            staff_name: row.try_get("staff_name")?,
            operation: row.try_get("operation")?,
            detail: row.try_get("detail")?,
        });
    }

    Ok(result)
}

/// Look up staff names by a list of UUIDs, returning a map from UUID to "first last".
pub async fn get_staff_names_by_ids(
    pool: &PgPool,
    ids: &[uuid::Uuid],
) -> Result<std::collections::HashMap<uuid::Uuid, String>> {
    use sqlx::Row;
    let rows = sqlx::query(r"SELECT id, first_name, last_name FROM staff WHERE id = ANY($1)")
        .bind(ids)
        .fetch_all(pool)
        .await?;

    let mut map = std::collections::HashMap::new();
    for row in rows {
        let id: uuid::Uuid = row.try_get("id")?;
        let first: String = row.try_get("first_name")?;
        let last: String = row.try_get("last_name")?;
        map.insert(id, format!("{first} {last}"));
    }
    Ok(map)
}

/// Count total audit log entries
pub async fn count_audit(pool: &PgPool) -> Result<i64> {
    let row = sqlx::query("SELECT COUNT(*) as count FROM audit")
        .fetch_one(pool)
        .await?;
    let count: i64 = row.try_get("count")?;
    Ok(count)
}

/// Count pending (unvalidated) role requests for pôles where a given staff is chief.
/// Returns `Vec<(pole_name, count)>`.
pub async fn count_pending_validations_for_chief(
    pool: &PgPool,
    staff_id: uuid::Uuid,
) -> Result<Vec<(String, i64)>> {
    let rows = sqlx::query(
        r"
        SELECT a.name, COUNT(*) as cnt
        FROM roles r
        JOIN poles a ON a.id = r.pole
        WHERE r.validated = false
        AND r.pole IN (SELECT pole FROM roles WHERE staff = $1 AND chief = true)
        GROUP BY a.name
        ORDER BY a.name
        ",
    )
    .bind(staff_id)
    .fetch_all(pool)
    .await?;

    let mut result = Vec::new();
    for row in rows {
        result.push((row.try_get("name")?, row.try_get("cnt")?));
    }
    Ok(result)
}

/// Count total pending (unvalidated) role requests.
/// If `staff_id` is Some, count only for pôles where that staff is chief.
/// If None, count all pending validations (for admins).
pub async fn count_pending_validations(pool: &PgPool, staff_id: Option<uuid::Uuid>) -> Result<i64> {
    let row = if let Some(sid) = staff_id {
        sqlx::query(
            r"
            SELECT COUNT(*) as cnt
            FROM roles r
            WHERE r.validated = false
            AND r.pole IN (SELECT pole FROM roles WHERE staff = $1 AND chief = true)
            ",
        )
        .bind(sid)
        .fetch_one(pool)
        .await?
    } else {
        sqlx::query("SELECT COUNT(*) as cnt FROM roles WHERE validated = false")
            .fetch_one(pool)
            .await?
    };
    Ok(row.try_get("cnt")?)
}

/// Get pending (unvalidated) role requests with staff and pôle details.
/// If `chief_of_poles` is Some, filter to those pôles only (for chiefs).
/// If None, return all pending validations (for admins).
pub async fn get_pending_validations(
    pool: &PgPool,
    chief_of_poles: Option<&[uuid::Uuid]>,
) -> Result<Vec<(Staff, Pole)>> {
    let rows = if let Some(pole_ids) = chief_of_poles {
        sqlx::query(
            r"
            SELECT s.*, a.id AS a_id, a.name AS a_name, a.slug AS a_slug, a.icon AS a_icon, a.needs_validation AS a_needs_validation, a.default_nightly AS a_default_nightly, a.opening_day_typical_needed AS a_opening_day_typical_needed, a.opening_day_minimal_needed AS a_opening_day_minimal_needed, a.whatsapp_group_url AS a_whatsapp_group_url, a.can_manage_operations AS a_can_manage_operations, a.can_handle_cash AS a_can_handle_cash
            FROM roles r
            JOIN staff s ON s.id = r.staff
            JOIN poles a ON a.id = r.pole
            WHERE r.validated = false AND r.pole = ANY($1)
            ORDER BY a.name, s.last_name, s.first_name
            ",
        )
        .bind(pole_ids)
        .fetch_all(pool)
        .await?
    } else {
        sqlx::query(
            r"
            SELECT s.*, a.id AS a_id, a.name AS a_name, a.slug AS a_slug, a.icon AS a_icon, a.needs_validation AS a_needs_validation, a.default_nightly AS a_default_nightly, a.opening_day_typical_needed AS a_opening_day_typical_needed, a.opening_day_minimal_needed AS a_opening_day_minimal_needed, a.whatsapp_group_url AS a_whatsapp_group_url, a.can_manage_operations AS a_can_manage_operations, a.can_handle_cash AS a_can_handle_cash
            FROM roles r
            JOIN staff s ON s.id = r.staff
            JOIN poles a ON a.id = r.pole
            WHERE r.validated = false
            ORDER BY a.name, s.last_name, s.first_name
            ",
        )
        .fetch_all(pool)
        .await?
    };

    let mut result = Vec::new();
    for row in rows {
        let staff = Staff {
            id: row.try_get("id")?,
            first_name: row.try_get("first_name")?,
            last_name: row.try_get("last_name")?,
            phone: row.try_get("phone")?,
            email: row.try_get("email")?,
            comment: row.try_get("comment")?,
            is_admin: row.try_get("is_admin")?,
            is_god: row.try_get("is_god")?,
            no_import_emails: row.try_get("no_import_emails")?,
            no_weekly_emails: row.try_get("no_weekly_emails")?,
            newsletter_status: row.try_get("newsletter_status")?,
            created_at: row.try_get("created_at")?,
            updated_at: row.try_get("updated_at")?,
        };
        let pole = Pole {
            id: row.try_get("a_id")?,
            name: row.try_get("a_name")?,
            slug: row.try_get("a_slug")?,
            needs_validation: row.try_get("a_needs_validation")?,
            default_nightly: row.try_get("a_default_nightly")?,
            permissions: models::PolePermissions {
                can_manage_operations: row.try_get("a_can_manage_operations")?,
                can_handle_cash: row.try_get("a_can_handle_cash")?,
            },
            icon: row.try_get("a_icon")?,
            opening_day_typical_needed: row.try_get("a_opening_day_typical_needed")?,
            opening_day_minimal_needed: row.try_get("a_opening_day_minimal_needed")?,
            whatsapp_group_url: row.try_get("a_whatsapp_group_url")?,
        };
        result.push((staff, pole));
    }

    Ok(result)
}

/// Check whether a staff member has any presence records for upcoming needs (today or later).
pub async fn has_upcoming_presence(pool: &PgPool, staff_id: uuid::Uuid) -> Result<bool> {
    let today = chrono::Utc::now().date_naive();
    let exists: bool = sqlx::query_scalar(
        r"
        SELECT EXISTS(
            SELECT 1 FROM presence p
            JOIN needs n ON n.id = p.needs
            WHERE p.staff = $1 AND n.day >= $2 AND (p.first_half OR p.second_half)
        )
        ",
    )
    .bind(staff_id)
    .bind(today)
    .fetch_one(pool)
    .await?;
    Ok(exists)
}

/// Tables in dependency order (parents first). Used for COPY data output.
const TABLES_PARENT_FIRST: &[&str] = &[
    "mail_templates",
    "membership_mail_deliveries",
    "users",
    "staff",
    "mail_resends",
    "mail_resend_deliveries",
    "season_pass_campaigns",
    "season_passes",
    "calendar_subscriptions",
    "cash",
    "poles",
    "equipments",
    "opening_days",
    "memberships",
    "auto_import_reviews",
    "payments",
    "roles",
    "needs",
    "presence",
    "photos",
    "audit",
    "content_images",
    "contents",
    "qualifications",
    "staff_qualif",
    "news",
    "mailchimp_retired_emails",
    "meteo",
];

/// Tables in reverse dependency order (children first). Used for TRUNCATE.
const TABLES_CHILD_FIRST: &[&str] = &[
    "mail_resend_deliveries",
    "mail_resends",
    "membership_mail_deliveries",
    "mail_templates",
    "season_passes",
    "season_pass_campaigns",
    "meteo",
    "calendar_subscriptions",
    "mailchimp_retired_emails",
    "news",
    "auto_import_reviews",
    "staff_qualif",
    "qualifications",
    "contents",
    "content_images",
    "presence",
    "audit",
    "photos",
    "roles",
    "needs",
    "payments",
    "memberships",
    "opening_days",
    "equipments",
    "cash",
    "poles",
    "staff",
    "users",
];

/// Produce a full database backup as a SQL string using COPY protocol.
/// Output format: TRUNCATE statements (children first) + COPY FROM stdin blocks (parents first).
pub async fn backup_all_tables(pool: &PgPool) -> Result<String> {
    let mut conn = pool.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
        .execute(&mut *conn)
        .await?;
    let mut sql = String::new();

    // Header
    sql.push_str("-- PowPow database backup\n");
    writeln!(sql, "-- Generated at {}\n", chrono::Utc::now().to_rfc3339())?;

    // TRUNCATE statements (children first to respect FK constraints)
    for table in TABLES_CHILD_FIRST {
        writeln!(sql, "TRUNCATE {table} CASCADE;")?;
    }
    sql.push('\n');

    // COPY data blocks (parents first so FKs are satisfied on restore)
    for table in TABLES_PARENT_FIRST {
        // Get column names for this table
        let columns: Vec<String> = sqlx::query_scalar::<_, String>(
            "SELECT column_name FROM information_schema.columns WHERE table_schema = current_schema() AND table_name = $1 ORDER BY ordinal_position",
        )
        .bind(table)
        .fetch_all(&mut *conn)
        .await?;

        if columns.is_empty() {
            continue;
        }

        let col_list = columns
            .iter()
            .map(|c| format!("\"{}\"", c.replace('"', "\"\"")))
            .collect::<Vec<_>>()
            .join(", ");
        let copy_query = format!("COPY {table} ({col_list}) TO STDOUT");

        let mut stream = conn.copy_out_raw(&copy_query).await?;

        // Collect all data from the COPY stream
        let mut data = Vec::new();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk?;
            data.extend_from_slice(&chunk);
        }
        drop(stream);

        // Only emit the COPY block if there is data
        if !data.is_empty() {
            writeln!(sql, "COPY {table} ({col_list}) FROM stdin;")?;
            // The data from COPY TO STDOUT is already tab-separated with newlines
            sql.push_str(&String::from_utf8_lossy(&data));
            // Ensure we end with a newline before the terminator
            if !sql.ends_with('\n') {
                sql.push('\n');
            }
            sql.push_str("\\.\n\n");
        }
        // Sequence state is not part of COPY. Reading it can run ahead of the
        // row snapshot, which only leaves harmless gaps after a restore.
        for column in columns {
            let sequence: Option<String> =
                sqlx::query_scalar("SELECT pg_get_serial_sequence($1, $2)")
                    .bind(table)
                    .bind(&column)
                    .fetch_one(&mut *conn)
                    .await?;
            if let Some(sequence) = sequence {
                let (last, called): (i64, bool) = sqlx::query_as(sqlx::AssertSqlSafe(format!(
                    "SELECT last_value, is_called FROM {sequence}"
                )))
                .fetch_one(&mut *conn)
                .await?;
                writeln!(
                    sql,
                    "SELECT setval(pg_get_serial_sequence('{table}', '{column}'), {last}, {called});"
                )?;
            }
        }
    }
    conn.commit().await?;
    Ok(sql)
}

/// Restore database from a SQL backup string produced by `backup_all_tables`.
/// Parses TRUNCATE statements and COPY FROM stdin blocks, executes in a transaction.
pub async fn restore_from_sql(pool: &PgPool, sql: &str) -> Result<()> {
    let mut tx = pool.begin().await?;
    restore_inner(&mut tx, sql).await?;
    tx.commit().await?;
    Ok(())
}

async fn restore_inner(conn: &mut sqlx::PgConnection, sql: &str) -> Result<()> {
    let lines: Vec<&str> = sql.lines().collect();
    let mut i = 0;

    while i < lines.len() {
        let line = lines[i].trim();

        // Skip empty lines and comments
        if line.is_empty() || line.starts_with("--") {
            i += 1;
            continue;
        }

        // Handle COPY ... FROM stdin blocks
        if line.to_uppercase().starts_with("COPY") && line.to_lowercase().ends_with("from stdin;") {
            // Extract the COPY header (without the trailing semicolon for copy_in_raw)
            let original_header = line.trim_end_matches(';');
            let copy_header = restore_copy_header(original_header);

            // Collect data lines until we hit the \. terminator
            let mut data_lines = Vec::new();
            i += 1;
            while i < lines.len() {
                if lines[i] == "\\." {
                    i += 1;
                    break;
                }
                data_lines.push(lines[i]);
                i += 1;
            }

            // Build all data into a single buffer
            let buf = restore_copy_data(original_header, &data_lines)?;

            // Stream the data into the COPY command
            let mut copy_in = conn.copy_in_raw(&copy_header).await?;
            copy_in.read_from(&mut &buf[..]).await?;
            copy_in.finish().await?;
            // Backups made before the split have one staffing target. Restore
            // the same value into both thresholds, just as migration 050 does.
            if copy_header.starts_with("COPY poles (")
                && !copy_header.contains("\"opening_day_minimal_needed\"")
            {
                sqlx::query(
                    "UPDATE poles SET opening_day_minimal_needed = opening_day_typical_needed",
                )
                .execute(&mut *conn)
                .await?;
            }
            if copy_header.starts_with("COPY needs (")
                && !copy_header.contains("\"minimal_quantity\"")
            {
                sqlx::query("UPDATE needs SET minimal_quantity = quantity")
                    .execute(&mut *conn)
                    .await?;
            }
            continue;
        }

        // TRUNCATE and other SQL statements — execute directly
        let line = match line {
            "TRUNCATE ateliers CASCADE;" => "TRUNCATE poles CASCADE;",
            "TRUNCATE ateliers;" => "TRUNCATE poles;",
            _ => line,
        };
        sqlx::query(sqlx::AssertSqlSafe(line))
            .execute(&mut *conn)
            .await?;
        i += 1;
    }

    Ok(())
}

/// Translate schema identifiers from older backups.
fn restore_copy_header(header: &str) -> String {
    if let Some(columns) = header.strip_prefix("COPY ateliers (") {
        format!("COPY poles ({columns}")
    } else if header.starts_with("COPY roles (") || header.starts_with("COPY needs (") {
        header.replace("\"atelier\"", "\"pole\"")
    } else if header.starts_with("COPY cash (") {
        header.replace("\"is_membership\"", "\"payment_type\"")
    } else {
        header.to_string()
    }
}

fn restore_copy_data(header: &str, rows: &[&str]) -> Result<Vec<u8>> {
    let cash_type_column = header.strip_prefix("COPY cash (").and_then(|columns| {
        columns
            .split(')')
            .next()?
            .split(',')
            .enumerate()
            .find_map(|(index, column)| match column.trim() {
                "\"is_membership\"" => Some((index, true)),
                "\"payment_type\"" => Some((index, false)),
                _ => None,
            })
    });
    let mut buf = Vec::new();
    for row in rows {
        if let Some((index, is_legacy_flag)) = cash_type_column {
            let mut fields: Vec<_> = row.split('\t').collect();
            let field = fields
                .get_mut(index)
                .ok_or_else(|| anyhow::anyhow!("Missing cash payment type in backup"))?;
            *field = match (is_legacy_flag, *field) {
                (true, "t") => "membership",
                (true, "f") | (false, "other") => "gift",
                (true, value) => anyhow::bail!("Invalid cash membership flag in backup: {value}"),
                (false, value) => value,
            };
            buf.extend_from_slice(fields.join("\t").as_bytes());
        } else {
            buf.extend_from_slice(row.as_bytes());
        }
        buf.push(b'\n');
    }
    Ok(buf)
}

// Photo functions
pub async fn create_photo(
    pool: &PgPool,
    photo_data: Vec<u8>,
    mime_type: String,
    photographer_id: uuid::Uuid,
) -> Result<Photo> {
    let result = sqlx::query_as::<_, Photo>(
        r"
        INSERT INTO photos (photo_data, mime_type, photographer_id)
        VALUES ($1, $2, $3)
        RETURNING *
        ",
    )
    .bind(photo_data)
    .bind(mime_type)
    .bind(photographer_id)
    .fetch_one(pool)
    .await?;

    Ok(result)
}

pub async fn get_photo_by_id(pool: &PgPool, id: uuid::Uuid) -> Result<Option<Photo>> {
    let result = sqlx::query_as::<_, Photo>(
        r"
        SELECT * FROM photos WHERE id = $1
        ",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;

    Ok(result)
}

pub async fn get_all_photos(pool: &PgPool) -> Result<Vec<(PhotoMeta, String)>> {
    let rows = sqlx::query(
        r"
        SELECT p.id, p.mime_type, p.photographer_id, p.is_frontpage, p.is_staff, p.created_at, p.updated_at,
               s.first_name AS staff_first_name, s.last_name AS staff_last_name
        FROM photos p
        JOIN staff s ON p.photographer_id = s.id
        ORDER BY p.created_at DESC
        ",
    )
    .fetch_all(pool)
    .await?;

    let mut result = Vec::new();
    for row in rows {
        use sqlx::FromRow;
        use sqlx::Row;
        let photo = PhotoMeta::from_row(&row)?;
        let first: String = row.try_get("staff_first_name")?;
        let last: String = row.try_get("staff_last_name")?;
        result.push((photo, format!("{first} {last}")));
    }

    Ok(result)
}

pub async fn delete_photo(pool: &PgPool, id: uuid::Uuid) -> Result<bool> {
    let result = sqlx::query(
        r"
        DELETE FROM photos WHERE id = $1
        ",
    )
    .bind(id)
    .execute(pool)
    .await?;

    Ok(result.rows_affected() > 0)
}

/// Toggle the `is_frontpage` flag on a photo.
pub async fn toggle_photo_frontpage(pool: &PgPool, id: uuid::Uuid) -> Result<bool> {
    let row = sqlx::query_scalar::<_, bool>(
        r"UPDATE photos SET is_frontpage = NOT is_frontpage WHERE id = $1 RETURNING is_frontpage",
    )
    .bind(id)
    .fetch_one(pool)
    .await?;

    Ok(row)
}

/// Toggle the `is_staff` flag on a photo.
pub async fn toggle_photo_staff(pool: &PgPool, id: uuid::Uuid) -> Result<bool> {
    let row = sqlx::query_scalar::<_, bool>(
        r"UPDATE photos SET is_staff = NOT is_staff WHERE id = $1 RETURNING is_staff",
    )
    .bind(id)
    .fetch_one(pool)
    .await?;

    Ok(row)
}

pub async fn create_staff_minimal(
    pool: &PgPool,
    first_name: &str,
    last_name: &str,
    email: &str,
    phone: Option<&str>,
) -> Result<Staff> {
    let mut tx = pool.begin().await?;
    auto_import::lock_import(&mut tx).await?;
    let names = sqlx::query("SELECT first_name, last_name FROM staff")
        .fetch_all(&mut *tx)
        .await?;
    let first = crate::auto_import::normalize_name(first_name);
    let last = crate::auto_import::normalize_name(last_name);
    if names.iter().any(|row| {
        crate::auto_import::normalize_name(row.get("first_name")) == first
            && crate::auto_import::normalize_name(row.get("last_name")) == last
    }) {
        return Err(anyhow::anyhow!("DUPLICATE_NAME"));
    }

    let staff = sqlx::query_as::<_, Staff>(
        r"INSERT INTO staff (first_name, last_name, email, phone, comment) VALUES ($1, $2, $3, $4, '') RETURNING *"
    )
    .bind(crate::auto_import::capitalize_words(first_name))
    .bind(crate::auto_import::capitalize_words(last_name))
    .bind(email)
    .bind(phone)
    .fetch_one(&mut *tx).await?;

    tx.commit().await?;
    Ok(staff)
}

// ── Equipment functions ──────────────────────────────────────────────

/// List all equipments, ordered by type then name.
pub async fn get_all_equipments(pool: &PgPool) -> Result<Vec<Equipment>> {
    let rows = sqlx::query_as::<_, Equipment>(
        "SELECT id, name, equipment_type, status, difficulty FROM equipments ORDER BY equipment_type, name",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

/// Set the `status` for a single equipment, returning the new value.
pub async fn set_equipment_status(
    pool: &PgPool,
    equipment_id: uuid::Uuid,
    status: models::EquipmentStatus,
) -> Result<models::EquipmentStatus> {
    let row = sqlx::query("UPDATE equipments SET status = $1 WHERE id = $2 RETURNING status")
        .bind(status)
        .bind(equipment_id)
        .fetch_optional(pool)
        .await?;
    match row {
        Some(r) => Ok(r.try_get("status")?),
        None => Err(anyhow::anyhow!("Equipment not found")),
    }
}

/// Check whether the station is open today (has a validated opening day).
pub async fn is_station_open_today(pool: &PgPool) -> Result<bool> {
    let today = chrono::Local::now().date_naive();
    let row = sqlx::query("SELECT 1 FROM opening_days WHERE day = $1 AND status = 'validated'")
        .bind(today)
        .fetch_optional(pool)
        .await?;
    Ok(row.is_some())
}

/// Get photo IDs and photographer names for the hero slideshow (`is_frontpage` only).
pub async fn get_all_photo_ids(pool: &PgPool) -> Result<Vec<(uuid::Uuid, String)>> {
    let rows = sqlx::query_as::<_, (uuid::Uuid, String, String)>(
        "SELECT p.id, s.first_name, s.last_name
         FROM photos p
         JOIN staff s ON p.photographer_id = s.id
         WHERE p.is_frontpage = TRUE
         ORDER BY p.created_at",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, first, last)| (id, format!("{first} {last}")))
        .collect())
}

/// Get photo IDs and photographer names tagged as staff photos (`is_staff` only).
pub async fn get_staff_photo_ids(pool: &PgPool) -> Result<Vec<(uuid::Uuid, String)>> {
    let rows = sqlx::query_as::<_, (uuid::Uuid, String, String)>(
        "SELECT p.id, s.first_name, s.last_name
         FROM photos p
         JOIN staff s ON p.photographer_id = s.id
         WHERE p.is_staff = TRUE
         ORDER BY p.created_at",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, first, last)| (id, format!("{first} {last}")))
        .collect())
}

// ── CMS content functions ────────────────────────────────────────────

/// Fetch all content blocks, keyed by slug.
pub async fn get_all_contents(
    pool: &PgPool,
) -> Result<std::collections::HashMap<String, ContentBlock>> {
    let rows = sqlx::query_as::<_, ContentBlock>("SELECT * FROM contents ORDER BY slug")
        .fetch_all(pool)
        .await?;
    Ok(rows.into_iter().map(|c| (c.slug.clone(), c)).collect())
}

/// Fetch content blocks for a set of slugs, keyed by slug.
pub async fn get_contents_by_slugs(
    pool: &PgPool,
    slugs: &[&str],
) -> Result<std::collections::HashMap<String, ContentBlock>> {
    let rows = sqlx::query_as::<_, ContentBlock>("SELECT * FROM contents WHERE slug = ANY($1)")
        .bind(slugs)
        .fetch_all(pool)
        .await?;
    Ok(rows.into_iter().map(|c| (c.slug.clone(), c)).collect())
}

/// Fetch a single content block by slug.
pub async fn get_content(pool: &PgPool, slug: &str) -> Result<Option<ContentBlock>> {
    let row = sqlx::query_as::<_, ContentBlock>("SELECT * FROM contents WHERE slug = $1")
        .bind(slug)
        .fetch_optional(pool)
        .await?;
    Ok(row)
}

/// Update a content block (upsert on slug).
pub async fn update_content(
    pool: &PgPool,
    slug: &str,
    title: &str,
    body: &str,
    image_id: Option<uuid::Uuid>,
    link_url: Option<&str>,
    link_label: Option<&str>,
) -> Result<()> {
    sqlx::query(
        r"
        INSERT INTO contents (slug, title, body, image_id, link_url, link_label, updated_at)
        VALUES ($1, $2, $3, $4, $5, $6, NOW())
        ON CONFLICT (slug) DO UPDATE SET
            title = EXCLUDED.title,
            body = EXCLUDED.body,
            image_id = EXCLUDED.image_id,
            link_url = EXCLUDED.link_url,
            link_label = EXCLUDED.link_label,
            updated_at = NOW()
        ",
    )
    .bind(slug)
    .bind(title)
    .bind(body)
    .bind(image_id)
    .bind(link_url)
    .bind(link_label)
    .execute(pool)
    .await?;
    Ok(())
}

/// Page through gallery metadata for the Markdown editor without loading images.
pub async fn get_editor_photos(
    pool: &PgPool,
    offset: u32,
    limit: i64,
) -> Result<Vec<(uuid::Uuid, String, chrono::DateTime<chrono::Utc>, i32)>> {
    Ok(sqlx::query_as(
        "SELECT p.id, s.first_name || ' ' || s.last_name, p.created_at, octet_length(p.photo_data)
         FROM photos p JOIN staff s ON s.id = p.photographer_id
         WHERE p.mime_type IN ('image/jpeg', 'image/png', 'image/gif', 'image/webp', 'image/avif')
         ORDER BY p.created_at DESC, p.id DESC LIMIT $1 OFFSET $2",
    )
    .bind(limit)
    .bind(i64::from(offset))
    .fetch_all(pool)
    .await?)
}

/// Create a new CMS image, returning its UUID.
pub async fn create_content_image(
    pool: &PgPool,
    data: Vec<u8>,
    content_type: &str,
    filename: &str,
) -> Result<uuid::Uuid> {
    let id = sqlx::query_scalar::<_, uuid::Uuid>(
        "INSERT INTO content_images (data, content_type, filename) VALUES ($1, $2, $3) RETURNING id",
    )
    .bind(data)
    .bind(content_type)
    .bind(filename)
    .fetch_one(pool)
    .await?;
    Ok(id)
}

/// Fetch a CMS image by ID (binary data included).
pub async fn get_content_image(pool: &PgPool, id: uuid::Uuid) -> Result<Option<ContentImage>> {
    let row = sqlx::query_as::<_, ContentImage>("SELECT * FROM content_images WHERE id = $1")
        .bind(id)
        .fetch_optional(pool)
        .await?;
    Ok(row)
}

/// Delete a CMS image by ID.
pub async fn delete_content_image(pool: &PgPool, id: uuid::Uuid) -> Result<bool> {
    let result = sqlx::query("DELETE FROM content_images WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(result.rows_affected() > 0)
}

/// Get the filename of a content image (without loading binary data).
pub async fn get_content_image_filename(pool: &PgPool, id: uuid::Uuid) -> Result<Option<String>> {
    let row = sqlx::query_scalar::<_, String>("SELECT filename FROM content_images WHERE id = $1")
        .bind(id)
        .fetch_optional(pool)
        .await?;
    Ok(row)
}

// ── News (RSS feed items) ───────────────────────────────────────────

/// Return the set of RSS `guid`s that already have image data stored.
pub async fn news_guids_with_images(pool: &PgPool) -> Result<std::collections::HashSet<String>> {
    let rows = sqlx::query_scalar::<_, String>(
        "SELECT guid FROM news WHERE image_data IS NOT NULL AND guid <> ''",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().collect())
}

/// Upsert a news item by its RSS `guid`.
///
/// If a row with the same `guid` already exists, its text, link, and
/// `pub_date` are always updated.  Image columns use `COALESCE` so that
/// a NULL from a failed or skipped download never overwrites a previously
/// stored image.
pub async fn upsert_news_item(
    pool: &PgPool,
    guid: &str,
    text: &str,
    link: &str,
    pub_date: Option<chrono::DateTime<chrono::Utc>>,
    image_data: Option<&[u8]>,
    image_mime: Option<&str>,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO news (guid, text, link, pub_date, image_data, image_mime)
         VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT (guid) DO UPDATE
         SET text = EXCLUDED.text,
             link = EXCLUDED.link,
             pub_date = EXCLUDED.pub_date,
             image_data = COALESCE(EXCLUDED.image_data, news.image_data),
             image_mime = COALESCE(EXCLUDED.image_mime, news.image_mime)",
    )
    .bind(guid)
    .bind(text)
    .bind(link)
    .bind(pub_date)
    .bind(image_data)
    .bind(image_mime)
    .execute(pool)
    .await?;
    Ok(())
}

/// Fetch the N most recent news items for display (no image binary).
/// The first news item is fake and contains the metadata
pub async fn get_recent_news(pool: &PgPool, limit: i64) -> Result<Vec<crate::models::NewsRow>> {
    let rows = sqlx::query_as::<
        _,
        (
            uuid::Uuid,
            String,
            String,
            String,
            Option<chrono::DateTime<chrono::Utc>>,
            bool,
        ),
    >(
        "SELECT id, guid, text, link, pub_date, (image_data IS NOT NULL) AS has_image
         FROM news
         ORDER BY pub_date DESC NULLS FIRST
         LIMIT $1",
    )
    .bind(limit)
    .fetch_all(pool)
    .await?;

    let mut items: Vec<crate::models::NewsRow> = rows
        .into_iter()
        .map(
            |(id, guid, text, link, pub_date, has_image)| crate::models::NewsRow {
                id,
                guid,
                text,
                link,
                pub_date,
                has_image,
            },
        )
        .collect();

    if !items.is_empty() {
        let mut fake_news_position = 0;
        items.iter().enumerate().for_each(|(i, item)| {
            if item.guid.is_empty() {
                fake_news_position = i;
            }
        });
        items.swap(fake_news_position, 0);

        items[1..].sort_unstable_by(|a, b| {
            b.pub_date
                .unwrap_or_default()
                .cmp(&a.pub_date.unwrap_or_default())
        });
    }
    Ok(items)
}

/// Fetch news-image binary data and MIME type by news row ID.
pub async fn get_news_image(pool: &PgPool, id: uuid::Uuid) -> Result<Option<(Vec<u8>, String)>> {
    let row = sqlx::query_as::<_, (Vec<u8>, String)>(
        "SELECT image_data, image_mime FROM news WHERE id = $1 AND image_data IS NOT NULL",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(row)
}

pub struct PoleSettings<'a> {
    pub name: &'a str,
    pub slug: &'a str,
    pub icon: &'a str,
    pub needs_validation: bool,
    pub default_nightly: bool,
    pub permissions: models::PolePermissions,
    pub opening_day_typical_needed: i16,
    pub opening_day_minimal_needed: i16,
    pub whatsapp_group_url: Option<&'a str>,
}

/// Create a new pôle.
pub async fn create_pole(pool: &PgPool, settings: &PoleSettings<'_>) -> Result<Pole> {
    let pole = sqlx::query_as::<_, Pole>(
        r"INSERT INTO poles (id, name, slug, icon, needs_validation, default_nightly, opening_day_typical_needed, opening_day_minimal_needed, whatsapp_group_url, can_manage_operations, can_handle_cash)
          VALUES (gen_random_uuid(), $1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
          RETURNING *",
    )
    .bind(settings.name)
    .bind(settings.slug)
    .bind(settings.icon)
    .bind(settings.needs_validation)
    .bind(settings.default_nightly)
    .bind(settings.opening_day_typical_needed)
    .bind(settings.opening_day_minimal_needed)
    .bind(settings.whatsapp_group_url)
    .bind(settings.permissions.can_manage_operations)
    .bind(settings.permissions.can_handle_cash)
    .fetch_one(pool)
    .await?;

    Ok(pole)
}

/// Update an existing pôle.
pub async fn update_pole(
    pool: &PgPool,
    id: uuid::Uuid,
    settings: &PoleSettings<'_>,
) -> Result<Pole> {
    let pole = sqlx::query_as::<_, Pole>(
        r"UPDATE poles
          SET name = $2, slug = $3, icon = $4, needs_validation = $5,
              default_nightly = $6, opening_day_typical_needed = $7, opening_day_minimal_needed = $8, whatsapp_group_url = $9, can_manage_operations = $10, can_handle_cash = $11
          WHERE id = $1
          RETURNING *",
    )
    .bind(id)
    .bind(settings.name)
    .bind(settings.slug)
    .bind(settings.icon)
    .bind(settings.needs_validation)
    .bind(settings.default_nightly)
    .bind(settings.opening_day_typical_needed)
    .bind(settings.opening_day_minimal_needed)
    .bind(settings.whatsapp_group_url)
    .bind(settings.permissions.can_manage_operations)
    .bind(settings.permissions.can_handle_cash)
    .fetch_one(pool)
    .await?;

    Ok(pole)
}

/// Delete a pôle by ID.
pub async fn delete_pole(pool: &PgPool, id: uuid::Uuid) -> Result<()> {
    sqlx::query(r"DELETE FROM poles WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;

    Ok(())
}

/// Keep only the `keep` most recent news items, deleting the rest.
pub async fn prune_old_news(pool: &PgPool, keep: i64) -> Result<u64> {
    let result = sqlx::query(
        "DELETE FROM news
        WHERE id NOT IN (
            SELECT id FROM news
            WHERE guid <> ''
            ORDER BY pub_date DESC NULLS LAST LIMIT $1
        )
        AND guid <> ''",
    )
    .bind(keep)
    .execute(pool)
    .await?;
    Ok(result.rows_affected())
}

pub async fn staff_delete_blockers(pool: &PgPool, id: uuid::Uuid) -> Result<Vec<String>> {
    let mut reasons = Vec::new();

    let has_payments: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM payments WHERE staff = $1)")
            .bind(id)
            .fetch_one(pool)
            .await?;
    if has_payments {
        reasons.push("a des adhésions actives (paiements)".into());
    }

    let has_roles: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM roles WHERE staff = $1)")
        .bind(id)
        .fetch_one(pool)
        .await?;
    if has_roles {
        reasons.push("est inscrit à un ou plusieurs pôles".into());
    }

    let has_presence: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM presence WHERE staff = $1)")
            .bind(id)
            .fetch_one(pool)
            .await?;
    if has_presence {
        reasons.push("a des inscriptions au planning".into());
    }

    let has_photos: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM photos WHERE photographer_id = $1)")
            .bind(id)
            .fetch_one(pool)
            .await?;
    if has_photos {
        reasons.push("est photographe de photos".into());
    }

    Ok(reasons)
}

pub async fn delete_staff(pool: &PgPool, id: uuid::Uuid) -> Result<bool> {
    let res = sqlx::query("DELETE FROM staff WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}

#[cfg(test)]
mod chief_permissions_tests {
    use super::chief_manages_staff;

    #[tokio::test]
    #[ignore = "requires DATABASE_URL pointing to a PostgreSQL database"]
    async fn chief_permissions_are_scoped_to_shared_poles() -> anyhow::Result<()> {
        let pool = sqlx::postgres::PgPoolOptions::new()
            .max_connections(1)
            .connect(&std::env::var("DATABASE_URL")?)
            .await?;
        // A temporary table shadows the real roles table on this single connection.
        sqlx::query("CREATE TEMP TABLE roles (staff uuid, pole uuid, chief bool)")
            .execute(&pool)
            .await?;
        let chief = uuid::Uuid::new_v4();
        let member = uuid::Uuid::new_v4();
        let outsider = uuid::Uuid::new_v4();
        let managed = uuid::Uuid::new_v4();
        let other = uuid::Uuid::new_v4();
        sqlx::query(
            "INSERT INTO roles VALUES ($1, $4, true), ($1, $5, false),
             ($2, $4, false), ($2, $5, false), ($3, $5, false)",
        )
        .bind(chief)
        .bind(member)
        .bind(outsider)
        .bind(managed)
        .bind(other)
        .execute(&pool)
        .await?;
        assert!(chief_manages_staff(&pool, chief, member, None).await?);
        assert!(chief_manages_staff(&pool, chief, member, Some(managed)).await?);
        assert!(!chief_manages_staff(&pool, chief, member, Some(other)).await?);
        assert!(!chief_manages_staff(&pool, chief, outsider, None).await?);
        assert!(!chief_manages_staff(&pool, member, chief, None).await?);
        assert!(!chief_manages_staff(&pool, chief, uuid::Uuid::new_v4(), None).await?);
        pool.close().await;
        Ok(())
    }

    #[tokio::test]
    #[ignore = "requires DATABASE_URL pointing to a PostgreSQL database"]
    async fn current_membership_requires_current_or_future_payment() -> anyhow::Result<()> {
        let pool = sqlx::postgres::PgPoolOptions::new()
            .max_connections(1)
            .connect(&std::env::var("DATABASE_URL")?)
            .await?;
        sqlx::query("CREATE TEMP TABLE payments (staff uuid, season smallint)")
            .execute(&pool)
            .await?;
        let staff = uuid::Uuid::new_v4();
        let season = crate::get_current_season();
        assert!(!super::has_current_membership(&pool, staff).await?);
        sqlx::query("INSERT INTO payments VALUES ($1, $2)")
            .bind(staff)
            .bind(season - 1)
            .execute(&pool)
            .await?;
        assert!(!super::has_current_membership(&pool, staff).await?);
        assert!(
            !super::get_staff_ids_for_season(&pool, season)
                .await?
                .contains(&staff)
        );
        sqlx::query("INSERT INTO payments VALUES ($1, $2)")
            .bind(staff)
            .bind(season)
            .execute(&pool)
            .await?;
        assert!(super::has_current_membership(&pool, staff).await?);
        assert!(
            super::get_staff_ids_for_season(&pool, season)
                .await?
                .contains(&staff)
        );
        sqlx::query("UPDATE payments SET season = $1")
            .bind(season + 1)
            .execute(&pool)
            .await?;
        assert!(super::has_current_membership(&pool, staff).await?);
        assert!(
            !super::get_staff_ids_for_season(&pool, season)
                .await?
                .contains(&staff)
        );
        sqlx::query("INSERT INTO payments VALUES ($1, $2)")
            .bind(staff)
            .bind(season)
            .execute(&pool)
            .await?;
        assert!(
            super::get_staff_ids_for_season(&pool, season)
                .await?
                .contains(&staff)
        );
        pool.close().await;
        Ok(())
    }
}

#[cfg(test)]
mod opening_day_tests {
    #[sqlx::test(migrations = false)]
    #[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
    async fn staffing_migration_duplicates_targets_and_enforces_order(
        pool: sqlx::PgPool,
    ) -> anyhow::Result<()> {
        sqlx::raw_sql(
            "CREATE TABLE ateliers (opening_day_typical_needed smallint NOT NULL DEFAULT 0);
             CREATE TABLE needs (quantity smallint NOT NULL);
             INSERT INTO ateliers VALUES (0), (5), (32767);
             INSERT INTO needs VALUES (0), (3), (32767);",
        )
        .execute(&pool)
        .await?;
        sqlx::raw_sql(include_str!("../migrations/050_minimal_staffing_needs.sql"))
            .execute(&pool)
            .await?;
        assert_eq!(sqlx::query_as::<_, (i16, i16)>("SELECT opening_day_typical_needed, opening_day_minimal_needed FROM ateliers ORDER BY 1")
            .fetch_all(&pool).await?, vec![(0, 0), (5, 5), (32767, 32767)]);
        assert_eq!(
            sqlx::query_as::<_, (i16, i16)>(
                "SELECT quantity, minimal_quantity FROM needs ORDER BY 1"
            )
            .fetch_all(&pool)
            .await?,
            vec![(0, 0), (3, 3), (32767, 32767)]
        );
        for statement in [
            "UPDATE ateliers SET opening_day_minimal_needed = -1",
            "UPDATE ateliers SET opening_day_typical_needed = 2, opening_day_minimal_needed = 3",
            "UPDATE needs SET minimal_quantity = -1",
            "UPDATE needs SET quantity = 2, minimal_quantity = 3",
        ] {
            assert!(
                sqlx::query(sqlx::AssertSqlSafe(statement))
                    .execute(&pool)
                    .await
                    .is_err()
            );
        }
        sqlx::query("UPDATE ateliers SET opening_day_minimal_needed = 0")
            .execute(&pool)
            .await?;
        sqlx::query("UPDATE needs SET minimal_quantity = 0")
            .execute(&pool)
            .await?;
        // Restore into the current table name after checking migration 050.
        sqlx::query("ALTER TABLE ateliers RENAME TO poles")
            .execute(&pool)
            .await?;
        // Legacy backups still restore with both thresholds equal.
        super::restore_from_sql(&pool,
            "TRUNCATE ateliers;\nTRUNCATE needs;\nCOPY ateliers (\"opening_day_typical_needed\") FROM stdin;\n4\n\\.\nCOPY needs (\"quantity\") FROM stdin;\n7\n\\.\n"
        ).await?;
        assert_eq!(
            sqlx::query_scalar::<_, i16>("SELECT opening_day_minimal_needed FROM poles")
                .fetch_one(&pool)
                .await?,
            4
        );
        assert_eq!(
            sqlx::query_scalar::<_, i16>("SELECT minimal_quantity FROM needs")
                .fetch_one(&pool)
                .await?,
            7
        );
        Ok(())
    }

    #[tokio::test]
    #[ignore = "requires DATABASE_URL pointing to a PostgreSQL database"]
    async fn empty_opening_days_are_removed_and_rejected_by_schema() -> anyhow::Result<()> {
        let pool = sqlx::postgres::PgPoolOptions::new()
            .max_connections(1)
            .connect(&std::env::var("DATABASE_URL")?)
            .await?;
        let schema = format!("opening_day_test_{}", uuid::Uuid::new_v4().simple());
        // The identifier contains only a fixed prefix and generated hexadecimal digits.
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
            "CREATE SCHEMA {schema}; SET search_path TO {schema};"
        )))
        .execute(&pool)
        .await?;
        let result = async {
            sqlx::raw_sql(
                "CREATE TABLE opening_days (day date PRIMARY KEY, status text DEFAULT 'reserved');
                 CREATE TABLE poles (id uuid PRIMARY KEY, opening_day_typical_needed smallint, default_nightly bool,
                    opening_day_minimal_needed smallint DEFAULT 0);
                 CREATE TABLE needs (id uuid PRIMARY KEY DEFAULT gen_random_uuid(), day date NOT NULL,
                    pole uuid NOT NULL, quantity smallint, nightly bool, minimal_quantity smallint DEFAULT 0, UNIQUE(day, pole));
                 INSERT INTO opening_days VALUES ('2030-01-01', 'reserved');",
            ).execute(&pool).await?;
            sqlx::raw_sql(include_str!("../migrations/042_remove_empty_opening_days.sql"))
                .execute(&pool).await?;
            assert_eq!(sqlx::query_scalar::<_, i64>("SELECT count(*) FROM opening_days").fetch_one(&pool).await?, 0);
            assert!(sqlx::query("INSERT INTO opening_days VALUES ('2030-01-01', 'reserved')").execute(&pool).await.is_err());
            let day = chrono::NaiveDate::from_ymd_opt(2030, 1, 1).unwrap();
            assert!(super::create_opening_days(&pool, day, day + chrono::Duration::days(2), None).await.is_err());
            assert_eq!(sqlx::query_scalar::<_, i64>("SELECT count(*) FROM opening_days").fetch_one(&pool).await?, 0);
            let first = uuid::Uuid::new_v4();
            let second = uuid::Uuid::new_v4();
            sqlx::query("INSERT INTO poles VALUES ($1, 2, false, 1), ($2, 1, true, 1)")
                .bind(first).bind(second).execute(&pool).await?;
            assert_eq!(super::create_opening_days(&pool, day, day, None).await?, (1, 2));
            assert_eq!(super::create_opening_days(&pool, day, day, None).await?, (0, 0));
            super::delete_need(&pool, first, day).await?;
            assert_eq!(sqlx::query_scalar::<_, i64>("SELECT count(*) FROM opening_days").fetch_one(&pool).await?, 1);
            // Direct SQL deletion must enforce the invariant too.
            sqlx::query("DELETE FROM needs WHERE day = $1").bind(day).execute(&pool).await?;
            assert_eq!(sqlx::query_scalar::<_, i64>("SELECT count(*) FROM opening_days").fetch_one(&pool).await?, 0);
            assert_eq!(super::create_opening_days(&pool, day, day, None).await?, (1, 2));
            // Moving the last needs to another date removes the old metadata.
            sqlx::query("UPDATE needs SET day = day + 1").execute(&pool).await?;
            assert_eq!(sqlx::query_scalar::<_, i64>("SELECT count(*) FROM opening_days").fetch_one(&pool).await?, 0);
            assert_eq!(super::create_opening_days(&pool, day, day, None).await?, (1, 2));
            sqlx::query("TRUNCATE needs").execute(&pool).await?;
            assert_eq!(sqlx::query_scalar::<_, i64>("SELECT count(*) FROM opening_days").fetch_one(&pool).await?, 0);
            let end = day + chrono::Duration::days(2);
            assert_eq!(super::create_opening_days(&pool, day, end, None).await?, (3, 6));
            sqlx::query("UPDATE opening_days SET status = 'validated' WHERE day = $1")
                .bind(end).execute(&pool).await?;
            sqlx::query("UPDATE needs SET quantity = 7 WHERE day = $1")
                .bind(end).execute(&pool).await?;
            assert_eq!(super::create_opening_days(&pool, day, end + chrono::Duration::days(2), None).await?, (2, 4));
            assert_eq!(sqlx::query_scalar::<_, String>("SELECT status FROM opening_days WHERE day = $1").bind(end).fetch_one(&pool).await?, "validated");
            assert_eq!(sqlx::query_scalar::<_, i64>("SELECT sum(quantity)::bigint FROM needs WHERE day = $1").bind(end).fetch_one(&pool).await?, 14);
            assert!(super::create_opening_days(&pool, end, day, None).await.is_err());
            assert!(super::create_opening_days(&pool, day, day + chrono::Duration::days(366), None).await.is_err());
            sqlx::query("UPDATE poles SET opening_day_typical_needed = 0").execute(&pool).await?;
            assert!(super::create_opening_days(&pool, end, end + chrono::Duration::days(4), None).await.is_err());
            assert_eq!(sqlx::query_scalar::<_, i64>("SELECT count(*) FROM opening_days").fetch_one(&pool).await?, 5);
            let custom = [
                crate::models::OpeningDayNeed { pole_id: first, quantity: 4, minimal_quantity: 2, nightly: true },
                crate::models::OpeningDayNeed { pole_id: second, quantity: 0, minimal_quantity: 0, nightly: false },
            ];
            // Custom needs work without defaults and do not modify overlapping days.
            assert_eq!(super::create_opening_days(&pool, end, end + chrono::Duration::days(4), Some(&custom)).await?, (2, 2));
            assert_eq!(sqlx::query_scalar::<_, i64>("SELECT count(*) FROM needs WHERE day > $1 AND quantity = 4 AND minimal_quantity = 2 AND nightly AND pole = $2")
                .bind(end + chrono::Duration::days(2)).bind(first).fetch_one(&pool).await?, 2);
            assert_eq!(sqlx::query_scalar::<_, i64>("SELECT sum(quantity)::bigint FROM needs WHERE day = $1").bind(end).fetch_one(&pool).await?, 14);
            let invalid = [crate::models::OpeningDayNeed { pole_id: uuid::Uuid::new_v4(), quantity: 1, minimal_quantity: 1, nightly: false }];
            assert!(super::create_opening_days(&pool, end, end + chrono::Duration::days(5), Some(&invalid)).await.is_err());
            assert!(super::create_opening_days(&pool, end, end, Some(&[])).await.is_err());
            assert_eq!(sqlx::query_scalar::<_, i64>("SELECT count(*) FROM opening_days").fetch_one(&pool).await?, 7);
            Ok::<_, anyhow::Error>(())
        }.await;
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!("DROP SCHEMA {schema} CASCADE")))
            .execute(&pool)
            .await?;
        pool.close().await;
        result
    }
}
