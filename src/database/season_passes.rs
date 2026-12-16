use anyhow::{Context, Result};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use crate::{
    models::{HelloAssoOrder, HelloAssoOrderItem, SeasonPass, SeasonPassCampaign, Staff},
    season_passes::{self, CampaignSource},
};

pub mod review;

#[derive(Debug, thiserror::Error)]
#[error("Cette campagne contient des forfaits : seule sa saison peut être modifiée.")]
pub struct CampaignInUse;

pub async fn campaigns(pool: &PgPool) -> Result<Vec<SeasonPassCampaign>> {
    Ok(
        sqlx::query_as("SELECT * FROM season_pass_campaigns ORDER BY season DESC, form_slug")
            .fetch_all(pool)
            .await?,
    )
}

pub async fn save_campaign(
    pool: &PgPool,
    id: Option<Uuid>,
    season: i16,
    source: &CampaignSource,
    actor: &Staff,
) -> Result<Uuid> {
    let mut tx = pool.begin().await?;
    super::auto_import::lock_import(&mut tx).await?;
    let id = if let Some(id) = id {
        let current: SeasonPassCampaign =
            sqlx::query_as("SELECT * FROM season_pass_campaigns WHERE id = $1")
                .bind(id)
                .fetch_one(&mut *tx)
                .await?;
        let used: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM season_passes WHERE campaign_id = $1)",
        )
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
        if used && (current.form_type != source.form_type || current.form_slug != source.form_slug)
        {
            return Err(CampaignInUse.into());
        }
        sqlx::query_scalar("UPDATE season_pass_campaigns SET season = $2, url = $3, form_type = $4, form_slug = $5 WHERE id = $1 RETURNING id")
            .bind(id).bind(season).bind(&source.url).bind(source.form_type).bind(&source.form_slug).fetch_one(&mut *tx).await?
    } else {
        sqlx::query_scalar("INSERT INTO season_pass_campaigns (season, url, form_type, form_slug) VALUES ($1, $2, $3, $4) RETURNING id")
            .bind(season).bind(&source.url).bind(source.form_type).bind(&source.form_slug).fetch_one(&mut *tx).await?
    };
    sqlx::query("UPDATE season_passes SET season = $2 WHERE campaign_id = $1 AND season <> $2")
        .bind(id)
        .bind(season)
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO audit (staff_id, staff_name, operation, detail) VALUES ($1, $2, 'Configuration campagne forfaits', $3)")
        .bind(actor.id).bind(format!("{} {}", actor.first_name, actor.last_name))
        .bind(format!("id={id} season={season} url={}", source.url)).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(id)
}

pub async fn delete_campaign(pool: &PgPool, id: Uuid, actor: &Staff) -> Result<bool> {
    let mut tx = pool.begin().await?;
    super::auto_import::lock_import(&mut tx).await?;
    let deleted = sqlx::query("DELETE FROM season_pass_campaigns WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?
        .rows_affected()
        > 0;
    if deleted {
        sqlx::query("INSERT INTO audit (staff_id, staff_name, operation, detail) VALUES ($1, $2, 'Suppression campagne forfaits', $3)")
            .bind(actor.id).bind(format!("{} {}", actor.first_name, actor.last_name)).bind(id.to_string()).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(deleted)
}

/// Retry-safe: `HelloAsso` item IDs identify purchases; synchronization never changes `printed`.
pub async fn sync_order(pool: &PgPool, campaign_id: Uuid, order: &HelloAssoOrder) -> Result<usize> {
    let mut tx = pool.begin().await?;
    super::auto_import::lock_import(&mut tx).await?;
    let campaign: SeasonPassCampaign =
        sqlx::query_as("SELECT * FROM season_pass_campaigns WHERE id = $1")
            .bind(campaign_id)
            .fetch_one(&mut *tx)
            .await?;
    anyhow::ensure!(
        order.form_slug.as_deref() == Some(&campaign.form_slug)
            && order.form_type.as_deref() == Some(&campaign.form_type),
        "The pass campaign changed during synchronization"
    );
    let people = sqlx::query_as("SELECT id, first_name, last_name FROM staff")
        .fetch_all(&mut *tx)
        .await?;
    let mut imported = 0;
    for item in order
        .items
        .iter()
        .filter(|item| season_passes::is_pass(item))
    {
        imported += usize::from(sync_item(&mut tx, &campaign, order, item, &people).await?);
    }
    tx.commit().await?;
    Ok(imported)
}

async fn sync_item(
    connection: &mut PgConnection,
    campaign: &SeasonPassCampaign,
    order: &HelloAssoOrder,
    item: &HelloAssoOrderItem,
    people: &[(Uuid, String, String)],
) -> Result<bool> {
    if !season_passes::is_active(item) {
        sqlx::query("UPDATE season_passes SET active = false WHERE helloasso_item_id = $1")
            .bind(item.id)
            .execute(connection)
            .await?;
        return Ok(false);
    }
    let existing: Option<Option<Uuid>> =
        sqlx::query_scalar("SELECT userid FROM season_passes WHERE helloasso_item_id = $1")
            .bind(item.id)
            .fetch_optional(&mut *connection)
            .await?;
    let holder = season_passes::holder(item);
    let matched = existing
        .flatten()
        .map_or_else(|| season_passes::match_holder(&holder, people), Ok);
    let tariff = item
        .name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .context("A season pass has no tariff name")?;
    let promo = item
        .discount
        .as_ref()
        .and_then(|d| d.code.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty());
    sqlx::query("INSERT INTO season_passes (userid, campaign_id, helloasso_item_id, season, tariff, promo,
            helloasso_order_id, recipient_first_name, recipient_last_name, recipient_email,
            payer_first_name, payer_last_name, payer_email, review_reason, purchased_at)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)
        ON CONFLICT (helloasso_item_id) DO UPDATE SET season = EXCLUDED.season,
            tariff = EXCLUDED.tariff, promo = EXCLUDED.promo, active = true,
            userid = EXCLUDED.userid, review_reason = EXCLUDED.review_reason,
            helloasso_order_id = EXCLUDED.helloasso_order_id,
            purchased_at = EXCLUDED.purchased_at,
            recipient_first_name = EXCLUDED.recipient_first_name,
            recipient_last_name = EXCLUDED.recipient_last_name, recipient_email = EXCLUDED.recipient_email,
            payer_first_name = EXCLUDED.payer_first_name, payer_last_name = EXCLUDED.payer_last_name,
            payer_email = EXCLUDED.payer_email,
            recipient_version = season_passes.recipient_version + CASE WHEN
                (season_passes.userid, season_passes.recipient_first_name, season_passes.recipient_last_name,
                 season_passes.recipient_email, season_passes.payer_first_name, season_passes.payer_last_name, season_passes.payer_email)
                IS DISTINCT FROM (EXCLUDED.userid, EXCLUDED.recipient_first_name, EXCLUDED.recipient_last_name,
                 EXCLUDED.recipient_email, EXCLUDED.payer_first_name, EXCLUDED.payer_last_name, EXCLUDED.payer_email)
                THEN 1 ELSE 0 END")
        .bind(matched.ok()).bind(campaign.id).bind(item.id).bind(campaign.season).bind(tariff).bind(promo)
        .bind(order.id).bind(holder.first_name).bind(holder.last_name).bind(holder.email)
        .bind(order.payer.first_name.as_deref().unwrap_or_default().trim())
        .bind(order.payer.last_name.as_deref().unwrap_or_default().trim())
        .bind(order.payer.email.as_deref().unwrap_or_default().trim()).bind(matched.err()).bind(order.date)
        .execute(connection).await?;
    Ok(true)
}

pub async fn for_season(pool: &PgPool, season: i16) -> Result<Vec<SeasonPass>> {
    Ok(sqlx::query_as("SELECT p.id, p.userid, p.season, p.purchased_at, p.tariff, p.promo, p.printed, p.review_reason,
        COALESCE(s.first_name, p.recipient_first_name) AS first_name,
        COALESCE(s.last_name, p.recipient_last_name) AS last_name,
        COALESCE(s.email, p.recipient_email) AS email,
        (SELECT MAX(pay.season) FROM payments pay WHERE pay.staff = p.userid) AS latest_membership_season,
        EXISTS (SELECT 1 FROM presence pr JOIN needs n ON n.id = pr.needs
            WHERE pr.staff = p.userid AND (pr.first_half OR pr.second_half)
            AND n.day >= make_date($1::smallint::int - 1, 6, 1) AND n.day < make_date($1::smallint::int, 6, 1)) AS registered_this_season
        FROM season_passes p LEFT JOIN staff s ON s.id = p.userid
        WHERE p.season = $1 AND p.active
        ORDER BY p.printed, p.purchased_at DESC NULLS LAST, lower(COALESCE(s.last_name, p.recipient_last_name)),
            lower(COALESCE(s.first_name, p.recipient_first_name)), p.id")
        .bind(season).fetch_all(pool).await?)
}

pub async fn set_printed(
    pool: &PgPool,
    id: Uuid,
    season: i16,
    printed: bool,
    actor: &Staff,
) -> Result<bool> {
    let mut tx = pool.begin().await?;
    let updated = sqlx::query(
        "UPDATE season_passes SET printed = $2 WHERE id = $1 AND season = $3 AND active",
    )
    .bind(id)
    .bind(printed)
    .bind(season)
    .execute(&mut *tx)
    .await?
    .rows_affected()
        > 0;
    if updated {
        sqlx::query("INSERT INTO audit (staff_id, staff_name, operation, detail) VALUES ($1, $2, 'Impression forfait', $3)")
            .bind(actor.id).bind(format!("{} {}", actor.first_name, actor.last_name))
            .bind(format!("pass={id} printed={printed}")).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(updated)
}
