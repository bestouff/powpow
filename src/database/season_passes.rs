use anyhow::{Context, Result};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use crate::{
    auto_import::{capitalize_words, normalize_name},
    models::{HelloAssoOrder, SeasonPass, SeasonPassCampaign, Staff},
    season_passes::{self, CampaignSource, PassHolder},
};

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

async fn find_or_create_holder(
    connection: &mut PgConnection,
    holder: &PassHolder<'_>,
) -> Result<Uuid> {
    // Names distinguish children and parents sharing the payer's email.
    let first = normalize_name(holder.first_name);
    let last = normalize_name(holder.last_name);
    let email = holder.email.trim().to_lowercase();
    let people: Vec<(Uuid, String, String, String)> =
        sqlx::query_as("SELECT id, first_name, last_name, email FROM staff")
            .fetch_all(&mut *connection)
            .await?;
    let matches: Vec<_> = people
        .iter()
        .filter(|(_, f, l, e)| {
            normalize_name(f) == first
                && normalize_name(l) == last
                && e.trim().to_lowercase() == email
        })
        .collect();
    match matches.as_slice() {
        [(id, _, _, _)] => return Ok(*id),
        [] => (),
        _ => anyhow::bail!("Several staff records match this pass holder's name and email"),
    }
    Ok(sqlx::query_scalar("INSERT INTO staff (first_name, last_name, email, comment) VALUES ($1, $2, $3, '') RETURNING id")
        .bind(capitalize_words(holder.first_name)).bind(capitalize_words(holder.last_name)).bind(email)
        .fetch_one(connection).await?)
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
    let mut imported = 0;
    for item in order
        .items
        .iter()
        .filter(|item| season_passes::is_pass(item))
    {
        let active = season_passes::is_active(item);
        let existing: Option<Uuid> =
            sqlx::query_scalar("SELECT userid FROM season_passes WHERE helloasso_item_id = $1")
                .bind(item.id)
                .fetch_optional(&mut *tx)
                .await?;
        if !active {
            sqlx::query("UPDATE season_passes SET active = false WHERE helloasso_item_id = $1")
                .bind(item.id)
                .execute(&mut *tx)
                .await?;
            continue;
        }
        let tariff = item
            .name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .context("A season pass has no tariff name")?;
        let userid = if let Some(userid) = existing {
            userid
        } else {
            find_or_create_holder(&mut tx, &season_passes::holder(order, item)?).await?
        };
        let promo = item
            .discount
            .as_ref()
            .and_then(|d| d.code.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty());
        sqlx::query("INSERT INTO season_passes (userid, campaign_id, helloasso_item_id, season, tariff, promo)
            VALUES ($1, $2, $3, $4, $5, $6)
            ON CONFLICT (helloasso_item_id) DO UPDATE SET season = EXCLUDED.season,
                tariff = EXCLUDED.tariff, promo = EXCLUDED.promo, active = true")
            .bind(userid).bind(campaign.id).bind(item.id).bind(campaign.season).bind(tariff).bind(promo)
            .execute(&mut *tx).await?;
        imported += 1;
    }
    tx.commit().await?;
    Ok(imported)
}

pub async fn for_season(pool: &PgPool, season: i16) -> Result<Vec<SeasonPass>> {
    Ok(sqlx::query_as("SELECT p.id, p.userid, p.season, p.tariff, p.promo, p.printed, s.first_name, s.last_name, s.email,
        (SELECT MAX(pay.season) FROM payments pay WHERE pay.staff = p.userid) AS latest_membership_season,
        EXISTS (SELECT 1 FROM presence pr JOIN needs n ON n.id = pr.needs
            WHERE pr.staff = p.userid AND (pr.first_half OR pr.second_half)
            AND n.day >= make_date($1::smallint::int - 1, 6, 1) AND n.day < make_date($1::smallint::int, 6, 1)) AS registered_this_season
        FROM season_passes p JOIN staff s ON s.id = p.userid
        WHERE p.season = $1 AND p.active ORDER BY p.printed, lower(s.last_name), lower(s.first_name), p.id")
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
