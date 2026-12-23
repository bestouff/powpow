//! Durable membership confirmations, including payments attached by manual import.
use crate::{
    AppState,
    mails::{self, Values},
};
use anyhow::Result;
use sqlx::PgPool;

pub async fn enqueue(pool: &PgPool) -> Result<()> {
    // The activation timestamp excludes historical synchronization/backfills.
    // Cash records have day precision; online orders have timestamp precision.
    sqlx::query(
        "INSERT INTO membership_mail_deliveries (source, payment_id)
         SELECT CASE WHEN p.helloasso_item_id IS NOT NULL THEN 'online:' || p.helloasso_item_id::text ELSE 'cash:' || p.cash_id::text END, p.id
         FROM payments p
         LEFT JOIN memberships m ON m.helloasso_item_id = p.helloasso_item_id
         LEFT JOIN cash c ON c.id = p.cash_id
         CROSS JOIN mail_templates t
         WHERE t.hook = 'membership_paid' AND (
           ((m.item_type = 'Membership' OR m.item_type IS NULL) AND m.amount > 0
            AND (m.source_state IS NULL OR m.source_state = 'Processed') AND COALESCE(m.payment_confirmed_at, m.order_date) >= t.created_at)
           OR (c.payment_type = 'membership' AND c.amount > 0 AND c.date >= (t.created_at AT TIME ZONE 'Europe/Paris')::date))
         ON CONFLICT (source) DO UPDATE SET payment_id = EXCLUDED.payment_id
         WHERE membership_mail_deliveries.sent_at IS NULL AND NOT membership_mail_deliveries.suppressed AND membership_mail_deliveries.payment_id <> EXCLUDED.payment_id"
    ).execute(pool).await?;
    Ok(())
}

#[derive(sqlx::FromRow)]
struct Delivery {
    source: String,
    staff: uuid::Uuid,
    first_name: String,
    last_name: String,
    email: String,
    season: i16,
    cents: i64,
    method: String,
    date: chrono::NaiveDate,
}

/// Row locks serialize workers; failed sends remain pending with bounded backoff.
/// SMTP cannot atomically commit with PostgreSQL: a crash after acceptance can retry.
pub async fn deliver_one(state: &AppState) -> Result<bool> {
    let mut tx = state.db.begin().await?;
    let delivery: Option<Delivery> = sqlx::query_as(
        "SELECT d.source, p.staff, s.first_name, s.last_name, s.email, p.season,
                COALESCE(m.amount::bigint, c.amount::bigint * 100) AS cents,
                CASE WHEN m.helloasso_item_id IS NOT NULL THEN 'HelloAsso' WHEN c.payment_method = 'check' THEN 'chèque' ELSE 'espèces' END AS method,
                COALESCE((COALESCE(m.payment_confirmed_at, m.order_date) AT TIME ZONE 'Europe/Paris')::date, c.date) AS date
         FROM membership_mail_deliveries d JOIN payments p ON p.id = d.payment_id JOIN staff s ON s.id = p.staff
         LEFT JOIN memberships m ON m.helloasso_item_id = p.helloasso_item_id LEFT JOIN cash c ON c.id = p.cash_id
         WHERE d.sent_at IS NULL AND NOT d.suppressed AND d.next_attempt_at <= now()
           AND ((m.amount > 0 AND (m.source_state IS NULL OR m.source_state = 'Processed')) OR (c.payment_type = 'membership' AND c.amount > 0))
         ORDER BY d.next_attempt_at, d.source LIMIT 1 FOR UPDATE OF d SKIP LOCKED"
    ).fetch_optional(&mut *tx).await?;
    let Some(delivery) = delivery else {
        return Ok(false);
    };
    let name = format!("{} {}", delivery.first_name, delivery.last_name);
    let values = Values::new(state, &name)
        .recipient(&delivery.first_name, &delivery.last_name)
        .with(
            "amount",
            format!("{},{:02} €", delivery.cents / 100, delivery.cents % 100),
        )
        .with("payment_method", delivery.method)
        .with("payment_date", delivery.date.format("%d/%m/%Y").to_string())
        .with("season", delivery.season.to_string())
        .with(
            "profile_url",
            state
                .config
                .public_base_url
                .join(&format!("person/{}", delivery.staff))?
                .to_string(),
        );
    let result = mails::send(state, "membership_paid", &delivery.email, &name, &values).await;
    if let Err(error) = &result {
        tracing::warn!(source = %delivery.source, "Membership email failed: {error}");
    }
    sqlx::query("UPDATE membership_mail_deliveries SET attempts = attempts + 1, sent_at = CASE WHEN $2 THEN now() ELSE NULL END, next_attempt_at = now() + make_interval(secs => LEAST(3600, 60 * power(2, LEAST(attempts, 6)))::double precision) WHERE source = $1")
        .bind(delivery.source).bind(result.is_ok()).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(true)
}

pub async fn run(state: AppState) {
    loop {
        let result = async {
            enqueue(&state.db).await?;
            for _ in 0..100 {
                if !deliver_one(&state).await? {
                    break;
                }
            }
            Ok::<_, anyhow::Error>(())
        }
        .await;
        if let Err(error) = result {
            tracing::error!("Membership email worker: {error}");
        }
        tokio::time::sleep(std::time::Duration::from_secs(30)).await;
    }
}
