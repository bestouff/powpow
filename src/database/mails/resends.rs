use anyhow::{Result, ensure};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use crate::{
    mails::{Template, newsletter::Audience, resend::Message},
    models::Staff,
};

#[derive(sqlx::FromRow)]
pub struct Person {
    pub id: Uuid,
    pub first_name: String,
    pub last_name: String,
    pub email: String,
}

#[derive(sqlx::FromRow)]
pub struct PaidMember {
    #[sqlx(flatten)]
    pub person: Person,
    pub season: i16,
    pub cents: i64,
    pub method: String,
    pub date: Option<chrono::NaiveDate>,
}

/// One confirmation per person, including payments predating email activation.
pub async fn paid_members(pool: &PgPool, season: i16) -> Result<Vec<PaidMember>> {
    Ok(sqlx::query_as(
        "SELECT DISTINCT ON (s.id) s.id, s.first_name, s.last_name, s.email, p.season,
                COALESCE(m.amount::bigint, c.amount::bigint * 100) AS cents,
                CASE WHEN m.helloasso_item_id IS NOT NULL THEN 'HelloAsso' WHEN c.payment_method = 'check' THEN 'chèque' ELSE 'espèces' END AS method,
                COALESCE((COALESCE(m.payment_confirmed_at, m.order_date) AT TIME ZONE 'Europe/Paris')::date, c.date) AS date
         FROM payments p JOIN staff s ON s.id = p.staff
         LEFT JOIN memberships m ON m.helloasso_item_id = p.helloasso_item_id LEFT JOIN cash c ON c.id = p.cash_id
         WHERE p.season = $1 AND (
             ((m.item_type = 'Membership' OR m.item_type IS NULL) AND m.amount > 0 AND (m.source_state IS NULL OR m.source_state = 'Processed'))
             OR (c.payment_type = 'membership' AND c.amount > 0))
         ORDER BY s.id, date DESC NULLS LAST, p.id"
    ).bind(season).fetch_all(pool).await?)
}

pub async fn privileged(pool: &PgPool, god: bool) -> Result<Vec<Person>> {
    Ok(sqlx::query_as("SELECT id, first_name, last_name, email FROM staff WHERE is_god OR (NOT $1 AND is_admin) ORDER BY id")
        .bind(god).fetch_all(pool).await?)
}

#[derive(sqlx::FromRow)]
pub struct Role {
    #[sqlx(flatten)]
    pub person: Person,
    pub pole: Uuid,
    pub pole_name: String,
}

pub async fn roles(pool: &PgPool, hook: &str) -> Result<Vec<Role>> {
    Ok(sqlx::query_as(
        "SELECT s.id, s.first_name, s.last_name, s.email, r.pole, a.name AS pole_name
         FROM roles r JOIN staff s ON s.id = r.staff JOIN poles a ON a.id = r.pole
         WHERE ($1 = 'pole_validated' AND r.validated) OR ($1 = 'chief_granted' AND r.chief)
            OR ($1 = 'pole_request' AND NOT r.validated)
         ORDER BY r.pole, s.id",
    )
    .bind(hook)
    .fetch_all(pool)
    .await?)
}

pub async fn reviews(pool: &PgPool) -> Result<Vec<(crate::auto_import::Source, String)>> {
    let rows: Vec<(Option<i64>, Option<Uuid>, String)> = sqlx::query_as(
        "SELECT r.helloasso_item_id, r.cash_id, r.reason FROM auto_import_reviews r
         WHERE NOT EXISTS (SELECT 1 FROM payments p WHERE p.helloasso_item_id = r.helloasso_item_id OR p.cash_id = r.cash_id)
         ORDER BY r.created_at, r.helloasso_item_id, r.cash_id"
    ).fetch_all(pool).await?;
    Ok(rows
        .into_iter()
        .map(|(online, cash, reason)| {
            let source = online.map_or_else(
                || crate::auto_import::Source::Cash(cash.expect("one source")),
                crate::auto_import::Source::HelloAsso,
            );
            (source, reason)
        })
        .collect())
}

#[derive(sqlx::FromRow)]
pub struct Status {
    pub id: Uuid,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub skipped: i32,
    pub total: i64,
    pub sent: i64,
    pub retrying: i64,
    pub audience: Option<Audience>,
}

pub async fn status(pool: &PgPool, hook: &str, id: Uuid) -> Result<Option<Status>> {
    Ok(sqlx::query_as(
        "SELECT r.id, r.created_at, r.skipped, r.audience, COUNT(d.id) AS total,
                COUNT(d.id) FILTER (WHERE d.sent_at IS NOT NULL) AS sent,
                COUNT(d.id) FILTER (WHERE d.sent_at IS NULL AND d.attempts > 0) AS retrying
         FROM mail_resends r LEFT JOIN mail_resend_deliveries d ON d.resend_id = r.id
         WHERE r.id = $1 AND r.hook = $2 GROUP BY r.id",
    )
    .bind(id)
    .bind(hook)
    .fetch_optional(pool)
    .await?)
}

/// Save and enqueue atomically. Reposting the same form never queues a second batch
/// or overwrites a newer edit with the old form's content.
pub async fn save_and_queue(
    pool: &PgPool,
    template: &Template,
    staff: &Staff,
    id: Uuid,
    messages: &[Message],
    skipped: i32,
    audience: Option<Audience>,
) -> Result<()> {
    let mut tx = pool.begin().await?;
    let inserted = sqlx::query("INSERT INTO mail_resends (id, hook, requested_by, skipped, audience) VALUES ($1, $2, $3, $4, $5) ON CONFLICT (id) DO NOTHING")
        .bind(id).bind(&template.hook).bind(staff.id).bind(skipped).bind(audience).execute(&mut *tx).await?.rows_affected();
    if inserted == 0 {
        let matches: bool = sqlx::query_scalar("SELECT COALESCE(hook = $2 AND requested_by = $3, false) FROM mail_resends WHERE id = $1")
            .bind(id).bind(&template.hook).bind(staff.id).fetch_one(&mut *tx).await?;
        ensure!(matches, "Ce réenvoi appartient à un autre formulaire.");
        return Ok(());
    }
    super::save_in(&mut tx, template, staff).await?;
    for message in messages {
        sqlx::query("INSERT INTO mail_resend_deliveries (resend_id, recipient_key, address, name, subject, body) VALUES ($1, $2, $3, $4, $5, $6)")
            .bind(id).bind(&message.key).bind(&message.address).bind(&message.name).bind(&message.rendered.subject).bind(&message.rendered.html).execute(&mut *tx).await?;
        if let Some((person, season)) = message.membership_staff {
            // This queued confirmation also covers any automatic confirmation
            // still pending for this person's membership in the selected season.
            sqlx::query(
                "INSERT INTO membership_mail_deliveries (source, payment_id, suppressed)
                 SELECT CASE WHEN p.helloasso_item_id IS NOT NULL THEN 'online:' || p.helloasso_item_id::text ELSE 'cash:' || p.cash_id::text END, p.id, true
                 FROM payments p
                 LEFT JOIN memberships m ON m.helloasso_item_id = p.helloasso_item_id
                 LEFT JOIN cash c ON c.id = p.cash_id
                 WHERE p.staff = $1 AND p.season = $2 AND (
                     ((m.item_type = 'Membership' OR m.item_type IS NULL) AND m.amount > 0 AND (m.source_state IS NULL OR m.source_state = 'Processed'))
                     OR (c.payment_type = 'membership' AND c.amount > 0))
                 ON CONFLICT (source) DO UPDATE SET suppressed = true WHERE membership_mail_deliveries.sent_at IS NULL"
            ).bind(person).bind(season).execute(&mut *tx).await?;
        }
    }
    let operation = if audience.is_some() {
        "Envoi newsletter"
    } else {
        "Réenvoi emails"
    };
    sqlx::query(
        "INSERT INTO audit (staff_id, staff_name, operation, detail) VALUES ($1, $2, $4, $3)",
    )
    .bind(staff.id)
    .bind(format!("{} {}", staff.first_name, staff.last_name))
    .bind(format!(
        "hook={} batch={id} emails={} ignorés={skipped} audience={}",
        template.hook,
        messages.len(),
        audience.map_or("", Audience::label)
    ))
    .bind(operation)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

#[derive(sqlx::FromRow)]
pub struct Delivery {
    pub id: Uuid,
    pub address: String,
    pub name: String,
    pub subject: String,
    pub body: String,
}

pub async fn next(connection: &mut PgConnection) -> Result<Option<Delivery>> {
    Ok(sqlx::query_as("SELECT id, address, name, subject, body FROM mail_resend_deliveries WHERE sent_at IS NULL AND next_attempt_at <= now() ORDER BY next_attempt_at, id LIMIT 1 FOR UPDATE SKIP LOCKED")
        .fetch_optional(connection).await?)
}

pub async fn finish(connection: &mut PgConnection, id: Uuid, success: bool) -> Result<()> {
    sqlx::query("UPDATE mail_resend_deliveries SET attempts = attempts + 1, sent_at = CASE WHEN $2 THEN now() ELSE NULL END, next_attempt_at = now() + make_interval(secs => LEAST(3600, 60 * power(2, LEAST(attempts, 6)))::double precision) WHERE id = $1")
        .bind(id).bind(success).execute(connection).await?;
    Ok(())
}
