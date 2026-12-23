use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, Row};

#[derive(Debug, FromRow)]
pub struct MeteoReading {
    pub station_id: String,
    pub observed_at: DateTime<Utc>,
    pub fetched_at: DateTime<Utc>,
    pub temperature_c: Option<f64>,
    pub dew_point_c: Option<f64>,
    pub humidity_percent: Option<i32>,
    pub wind_direction_deg: Option<i32>,
    pub wind_speed_m_s: Option<f64>,
    pub gust_direction_deg: Option<i32>,
    pub gust_speed_m_s: Option<f64>,
    pub rainfall_last_hour_mm: Option<f64>,
    pub snow_depth_m: Option<f64>,
    pub pressure_pa: Option<f64>,
    pub sea_level_pressure_pa: Option<f64>,
}

impl MeteoReading {
    /// Changes when an observation or any reading in its rainfall total is updated.
    pub fn revision(&self) -> String {
        format!(
            "{}:{}:{}",
            self.station_id,
            self.observed_at.to_rfc3339(),
            self.fetched_at.to_rfc3339()
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Photo {
    pub id: uuid::Uuid,
    #[serde(rename = "photo_data")]
    pub data: Vec<u8>,
    pub mime_type: String,
    pub photographer_id: uuid::Uuid,
    pub is_frontpage: bool,
    pub is_staff: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl FromRow<'_, sqlx::postgres::PgRow> for Photo {
    fn from_row(row: &sqlx::postgres::PgRow) -> Result<Self, sqlx::Error> {
        Ok(Photo {
            id: row.try_get("id")?,
            data: row.try_get("photo_data")?,
            mime_type: row.try_get("mime_type")?,
            photographer_id: row.try_get("photographer_id")?,
            is_frontpage: row.try_get("is_frontpage")?,
            is_staff: row.try_get("is_staff")?,
            created_at: row.try_get("created_at")?,
            updated_at: row.try_get("updated_at")?,
        })
    }
}

/// Photo metadata without the binary blob — used for listings.
#[derive(Debug, Clone, Serialize)]
pub struct PhotoMeta {
    pub id: uuid::Uuid,
    pub mime_type: String,
    pub photographer_id: uuid::Uuid,
    pub is_frontpage: bool,
    pub is_staff: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl FromRow<'_, sqlx::postgres::PgRow> for PhotoMeta {
    fn from_row(row: &sqlx::postgres::PgRow) -> Result<Self, sqlx::Error> {
        Ok(PhotoMeta {
            id: row.try_get("id")?,
            mime_type: row.try_get("mime_type")?,
            photographer_id: row.try_get("photographer_id")?,
            is_frontpage: row.try_get("is_frontpage")?,
            is_staff: row.try_get("is_staff")?,
            created_at: row.try_get("created_at")?,
            updated_at: row.try_get("updated_at")?,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "user_type")]
pub struct User {
    pub email: String,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub phone: Option<String>,
    pub address: Option<String>,
    pub city: Option<String>,
    pub zip_code: Option<String>,
    pub country: Option<String>,
    pub birth_date: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub last_sync_at: Option<DateTime<Utc>>,
}

impl FromRow<'_, sqlx::postgres::PgRow> for User {
    fn from_row(row: &sqlx::postgres::PgRow) -> Result<Self, sqlx::Error> {
        Ok(User {
            email: row.try_get("email")?,
            first_name: row.try_get("first_name")?,
            last_name: row.try_get("last_name")?,
            phone: row.try_get("phone")?,
            address: row.try_get("address")?,
            city: row.try_get("city")?,
            zip_code: row.try_get("zip_code")?,
            country: row.try_get("country")?,
            birth_date: row.try_get("birth_date")?,
            created_at: row.try_get("created_at")?,
            updated_at: row.try_get("updated_at")?,
            last_sync_at: row.try_get("last_sync_at")?,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "membership_type")]
pub struct Membership {
    pub helloasso_order_id: i64,
    pub helloasso_item_id: i64,
    pub payer_email: Option<String>,

    pub beneficiary_first_name: Option<String>,
    pub beneficiary_last_name: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,

    pub item_name: Option<String>,
    pub item_type: Option<String>,
    pub tier_name: Option<String>,
    pub amount: Option<i32>,
    pub order_date: Option<DateTime<Utc>>,
    pub comment: Option<String>,

    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl FromRow<'_, sqlx::postgres::PgRow> for Membership {
    fn from_row(row: &sqlx::postgres::PgRow) -> Result<Self, sqlx::Error> {
        Ok(Membership {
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
        })
    }
}

// Membership with staff import status
#[derive(Debug, Clone, Serialize)]
pub struct MembershipWithStatus {
    pub membership: Membership,
    pub season: i16,
    pub staff_id: Option<uuid::Uuid>,
    pub is_double_subscription: bool,
}

// Staff model
#[derive(Debug, Clone, Serialize, Deserialize)]
#[allow(clippy::struct_excessive_bools)]
pub struct Staff {
    pub id: uuid::Uuid,
    pub first_name: String,
    pub last_name: String,
    pub phone: Option<String>,
    pub email: String,
    pub comment: String,
    pub is_admin: bool,
    pub is_god: bool,
    pub no_import_emails: bool,
    pub no_weekly_emails: bool,
    pub newsletter_status: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Staff {
    /// Changing a login identity must not bypass the target's privilege level.
    pub fn can_edit_contact(&self, target: &Self) -> bool {
        self.is_god
            || self.id == target.id
            || (!target.is_god && (self.is_admin || self.can_manage_profile(target)))
    }

    /// Self-service profile rights also cover household members sharing the
    /// effective email address. Pending addresses grant no rights, and blank
    /// addresses must never make unrelated members a household. This does not
    /// grant the target's admin/chief privileges or access to their sessions.
    pub fn can_manage_profile(&self, target: &Self) -> bool {
        let email = self.email.trim().to_lowercase();
        self.id == target.id || (!email.is_empty() && email == target.email.trim().to_lowercase())
    }
}

#[cfg(test)]
mod staff_permissions_tests {
    use super::*;

    #[test]
    fn household_permissions_use_nonempty_effective_emails_not_target_privileges() {
        let viewer = Staff {
            id: uuid::Uuid::new_v4(),
            first_name: "Parent".into(),
            last_name: "Test".into(),
            phone: None,
            email: " Family@Example.org ".into(),
            comment: String::new(),
            is_admin: false,
            is_god: false,
            no_import_emails: false,
            no_weekly_emails: false,
            newsletter_status: "subscribed".into(),
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };
        let mut target = viewer.clone();
        target.id = uuid::Uuid::new_v4();
        target.email = "family@example.org".into();
        target.is_admin = true;
        target.is_god = true;
        assert!(viewer.can_manage_profile(&target));
        assert!(!viewer.can_edit_contact(&target));
        let mut admin = viewer.clone();
        admin.is_admin = true;
        assert!(!admin.can_edit_contact(&target));
        admin.is_god = true;
        assert!(admin.can_edit_contact(&target));
        assert!(target.can_edit_contact(&target));
        target.email = "unrelated@example.org".into();
        assert!(!viewer.can_manage_profile(&target));
        let mut blank = viewer.clone();
        blank.email.clear();
        target.email = "  ".into();
        assert!(!blank.can_manage_profile(&target));
        assert!(blank.can_manage_profile(&blank));
    }
}

impl FromRow<'_, sqlx::postgres::PgRow> for Staff {
    fn from_row(row: &sqlx::postgres::PgRow) -> Result<Self, sqlx::Error> {
        Ok(Staff {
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
        })
    }
}

/// An authenticated web session (connected device) for a staff member.
#[derive(Debug, Clone, Serialize)]
pub struct Session {
    pub id: uuid::Uuid,
    pub staff: uuid::Uuid,
    pub created_at: DateTime<Utc>,
    pub last_seen: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub user_agent: Option<String>,
    pub ip: Option<String>,
}

impl FromRow<'_, sqlx::postgres::PgRow> for Session {
    fn from_row(row: &sqlx::postgres::PgRow) -> Result<Self, sqlx::Error> {
        Ok(Session {
            id: row.try_get("id")?,
            staff: row.try_get("staff")?,
            created_at: row.try_get("created_at")?,
            last_seen: row.try_get("last_seen")?,
            expires_at: row.try_get("expires_at")?,
            user_agent: row.try_get("user_agent")?,
            ip: row.try_get("ip")?,
        })
    }
}

// Pôle model
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct PolePermissions {
    #[serde(default)]
    pub can_manage_operations: bool,
    #[serde(default)]
    pub can_handle_cash: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pole {
    pub id: uuid::Uuid,
    pub name: String,
    pub slug: String,
    pub needs_validation: bool,
    pub default_nightly: bool,
    #[serde(flatten)]
    pub permissions: PolePermissions,
    pub icon: String,
    /// Comfortable daily staffing target.
    pub opening_day_typical_needed: i16,
    pub opening_day_minimal_needed: i16,
    pub whatsapp_group_url: Option<String>,
}

impl FromRow<'_, sqlx::postgres::PgRow> for Pole {
    fn from_row(row: &sqlx::postgres::PgRow) -> Result<Self, sqlx::Error> {
        Ok(Pole {
            id: row.try_get("id")?,
            name: row.try_get("name")?,
            slug: row.try_get("slug")?,
            needs_validation: row.try_get("needs_validation")?,
            default_nightly: row.try_get("default_nightly")?,
            permissions: PolePermissions {
                can_manage_operations: row.try_get("can_manage_operations")?,
                can_handle_cash: row.try_get("can_handle_cash")?,
            },
            icon: row.try_get("icon")?,
            opening_day_typical_needed: row.try_get("opening_day_typical_needed")?,
            opening_day_minimal_needed: row.try_get("opening_day_minimal_needed")?,
            whatsapp_group_url: row.try_get("whatsapp_group_url")?,
        })
    }
}

// Role model (staff assignment to a pôle)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Role {
    pub staff: uuid::Uuid,
    pub pole: uuid::Uuid,
    pub validated: bool,
    pub chief: bool,
}

impl FromRow<'_, sqlx::postgres::PgRow> for Role {
    fn from_row(row: &sqlx::postgres::PgRow) -> Result<Self, sqlx::Error> {
        Ok(Role {
            staff: row.try_get("staff")?,
            pole: row.try_get("pole")?,
            validated: row.try_get("validated")?,
            chief: row.try_get("chief")?,
        })
    }
}

// Qualification model (type of training/certification)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Qualification {
    pub id: i32,
    pub name: String,
    pub duration: Option<i16>, // years valid, None = lifelong
}

impl FromRow<'_, sqlx::postgres::PgRow> for Qualification {
    fn from_row(row: &sqlx::postgres::PgRow) -> Result<Self, sqlx::Error> {
        Ok(Qualification {
            id: row.try_get("id")?,
            name: row.try_get("name")?,
            duration: row.try_get("duration")?,
        })
    }
}

// Staff qualification record (staff member obtained a qualification)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StaffQualif {
    pub id: i32,
    pub staff: uuid::Uuid,
    pub qualification: i32,
    pub obtained_date: chrono::NaiveDate,
    pub has_training_proof: bool,
}

impl FromRow<'_, sqlx::postgres::PgRow> for StaffQualif {
    fn from_row(row: &sqlx::postgres::PgRow) -> Result<Self, sqlx::Error> {
        Ok(StaffQualif {
            id: row.try_get("id")?,
            staff: row.try_get("staff")?,
            qualification: row.try_get("qualification")?,
            obtained_date: row.try_get("obtained_date")?,
            has_training_proof: row
                .try_get::<Option<String>, _>("training_proof_mime")
                .unwrap_or(None)
                .is_some(),
        })
    }
}

// Need model (day when staff are needed for a pôle)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Need {
    pub id: uuid::Uuid,
    pub day: chrono::NaiveDate,
    pub pole: uuid::Uuid,
    /// Comfortable staffing target for each half-day.
    pub quantity: i16,
    pub minimal_quantity: i16,
    pub nightly: bool,
}

#[derive(sqlx::FromRow)]
pub struct PersonCalendarEntry {
    #[sqlx(flatten)]
    pub need: Need,
    pub pole_name: String,
    pub pole_slug: String,
    pub pole_icon: String,
    pub opening_status: Option<OpeningDayStatus>,
    pub first_half: bool,
    pub second_half: bool,
    pub filled_first: i64,
    pub filled_second: i64,
}

pub struct PlannedStaff {
    pub id: uuid::Uuid,
    pub first_name: String,
    pub last_name: String,
    pub first_half: bool,
    pub second_half: bool,
}

pub struct PoleDayPlanning {
    pub pole_id: uuid::Uuid,
    pub pole_name: String,
    pub pole_slug: String,
    pub pole_icon: String,
    pub nightly: bool,
    pub staff: Vec<PlannedStaff>,
}

/// Staffing needs shared by every new day in an opening-day range.
#[derive(Debug, Deserialize)]
pub struct OpeningDayNeed {
    pub pole_id: uuid::Uuid,
    pub quantity: i16,
    pub minimal_quantity: i16,
    pub nightly: bool,
}

impl FromRow<'_, sqlx::postgres::PgRow> for Need {
    fn from_row(row: &sqlx::postgres::PgRow) -> Result<Self, sqlx::Error> {
        Ok(Need {
            id: row.try_get("id")?,
            day: row.try_get("day")?,
            pole: row.try_get("pole")?,
            quantity: row.try_get("quantity")?,
            minimal_quantity: row.try_get("minimal_quantity")?,
            nightly: row.try_get("nightly")?,
        })
    }
}

pub fn validate_staffing_thresholds(comfortable: i16, minimal: i16) -> Result<(), &'static str> {
    if minimal < 0 || comfortable < 0 {
        return Err("Les besoins en bénévoles doivent être positifs ou nuls.");
    }
    if comfortable < minimal {
        return Err("Le besoin confortable doit être supérieur ou égal au besoin minimal.");
    }
    Ok(())
}

// Opening day status
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "opening_day_status", rename_all = "lowercase")]
pub enum OpeningDayStatus {
    Reserved,
    Validated,
    Canceled,
}

impl std::fmt::Display for OpeningDayStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Reserved => write!(f, "reserved"),
            Self::Validated => write!(f, "validated"),
            Self::Canceled => write!(f, "canceled"),
        }
    }
}

// Opening day model (days when the ski station is open)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpeningDay {
    pub day: chrono::NaiveDate,
    pub status: OpeningDayStatus,
}

impl FromRow<'_, sqlx::postgres::PgRow> for OpeningDay {
    fn from_row(row: &sqlx::postgres::PgRow) -> Result<Self, sqlx::Error> {
        Ok(OpeningDay {
            day: row.try_get("day")?,
            status: row.try_get("status")?,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum CashPaymentType {
    Membership,
    Gift,
    SeasonPass,
    /// Historical non-membership payment with no recorded purpose.
    #[serde(skip_deserializing)]
    Other,
}

impl CashPaymentType {
    pub fn label(self) -> &'static str {
        match self {
            Self::Membership => "Adhésion",
            Self::Gift => "Don",
            Self::SeasonPass => "Forfait saison",
            Self::Other => "Autre",
        }
    }
}

// Cash/check payment model
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Cash {
    pub id: uuid::Uuid,
    pub first_name: String,
    pub last_name: String,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub date: chrono::NaiveDate,
    pub amount: i32,
    pub payment_type: CashPaymentType,
    pub payment_method: String,
}

impl FromRow<'_, sqlx::postgres::PgRow> for Cash {
    fn from_row(row: &sqlx::postgres::PgRow) -> Result<Self, sqlx::Error> {
        Ok(Cash {
            id: row.try_get("id")?,
            first_name: row.try_get("first_name")?,
            last_name: row.try_get("last_name")?,
            email: row.try_get("email")?,
            phone: row.try_get("phone")?,
            date: row.try_get("date")?,
            amount: row.try_get("amount")?,
            payment_type: row.try_get("payment_type")?,
            payment_method: row.try_get("payment_method")?,
        })
    }
}

// Payment history (unified view of HelloAsso + cash payments for a staff member)
#[derive(Debug, Clone, Serialize)]
pub struct PaymentHistoryEntry {
    pub payment_id: uuid::Uuid,
    pub season: i16,
    pub source: String,       // "helloasso", "cash", "check"
    pub date: Option<String>, // formatted DD/MM/YYYY
    pub amount: Option<i32>,  // in euros
    pub item_type: String,    // "Don", "Adhésion"
    pub first_name: String,
    pub last_name: String,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub payer_email: Option<String>,
}

// HelloAsso API Models
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HelloAssoTokenResponse {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub token_type: String,
    pub expires_in: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HelloAssoOrder {
    pub id: i64,
    #[serde(rename = "formSlug")]
    pub form_slug: Option<String>,
    #[serde(rename = "formType")]
    pub form_type: Option<String>,
    pub date: DateTime<Utc>,
    pub amount: HelloAssoAmount,
    pub payer: HelloAssoUser,
    pub items: Vec<HelloAssoOrderItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HelloAssoOrderItem {
    pub id: i64,
    pub name: Option<String>,
    pub state: String,
    pub amount: i64,
    #[serde(rename = "type")]
    pub type_: String,
    #[serde(rename = "priceCategory")]
    pub price_category: Option<String>,
    #[serde(rename = "tierId")]
    pub tier_id: Option<i64>,
    #[serde(rename = "tierDescription")]
    pub tier_description: Option<String>,
    pub discount: Option<HelloAssoDiscount>,
    pub user: Option<HelloAssoUser>,
    #[serde(rename = "customFields", default)]
    pub custom_fields: Vec<HelloAssoCustomField>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HelloAssoCustomField {
    pub id: i64,
    pub name: Option<String>,
    #[serde(rename = "type")]
    pub type_: String,
    pub answer: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HelloAssoDiscount {
    pub code: Option<String>,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct SeasonPassCampaign {
    pub id: uuid::Uuid,
    pub season: i16,
    pub url: String,
    pub form_type: String,
    pub form_slug: String,
}

#[derive(Debug, sqlx::FromRow)]
pub struct SeasonPass {
    pub id: uuid::Uuid,
    pub userid: Option<uuid::Uuid>,
    pub season: i16,
    pub purchased_at: Option<DateTime<Utc>>,
    pub tariff: String,
    pub promo: Option<String>,
    pub printed: bool,
    pub first_name: String,
    pub last_name: String,
    pub email: String,
    pub latest_membership_season: Option<i16>,
    pub registered_this_season: bool,
    pub review_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HelloAssoUser {
    pub id: Option<String>,
    #[serde(rename = "firstName")]
    pub first_name: Option<String>,
    #[serde(rename = "lastName")]
    pub last_name: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub address: Option<String>,
    pub city: Option<String>,
    #[serde(rename = "zipCode")]
    pub zip_code: Option<String>,
    pub country: Option<String>,
    #[serde(rename = "birthDate")]
    pub birth_date: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HelloAssoAmount {
    pub total: i64,
    pub vat: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HelloAssoOrdersResponse {
    pub data: Vec<HelloAssoOrder>,
    pub pagination: HelloAssoPagination,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HelloAssoPagination {
    #[serde(rename = "pageIndex")]
    pub page_index: i32,
    #[serde(rename = "pageSize")]
    pub page_size: i32,
    #[serde(rename = "totalCount")]
    pub total_count: i32,
    #[serde(rename = "totalPages")]
    pub total_pages: i32,
    #[serde(rename = "continuationToken")]
    pub continuation_token: Option<String>,
}

// Equipment type enum
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "equipment_type", rename_all = "kebab-case")]
pub enum EquipmentType {
    SkiSlope,
    SkiTow,
}

impl std::fmt::Display for EquipmentType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SkiSlope => write!(f, "ski-slope"),
            Self::SkiTow => write!(f, "ski-tow"),
        }
    }
}

// Piste difficulty enum
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "piste_difficulty", rename_all = "lowercase")]
pub enum PisteDifficulty {
    Verte,
    Bleue,
    Rouge,
    Noire,
}

impl PisteDifficulty {
    /// CSS color for this difficulty level.
    #[must_use]
    pub const fn css_color(self) -> &'static str {
        match self {
            Self::Verte => "#4caf50",
            Self::Bleue => "#2196f3",
            Self::Rouge => "#f44336",
            Self::Noire => "#212121",
        }
    }
}

// Equipment status enum (3-state: open / closed / partial)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "equipment_status", rename_all = "lowercase")]
pub enum EquipmentStatus {
    Open,
    Closed,
    Partial,
}

impl EquipmentStatus {
    /// CSS class suffix for progress bars.
    #[must_use]
    pub const fn css_class(self) -> &'static str {
        match self {
            Self::Open => "is-open",
            Self::Closed => "is-closed",
            Self::Partial => "is-partial",
        }
    }

    /// French label for the status.
    #[must_use]
    pub const fn label_piste(self) -> &'static str {
        match self {
            Self::Open => "Ouverte",
            Self::Closed => "Fermée",
            Self::Partial => "Partielle",
        }
    }

    /// French label for téléskis (masculine).
    #[must_use]
    pub const fn label_tow(self) -> &'static str {
        match self {
            Self::Open => "Ouvert",
            Self::Closed => "Fermé",
            Self::Partial => "Partiel",
        }
    }

    /// Cycle to the next status: closed → partial → open → closed.
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Closed => Self::Partial,
            Self::Partial => Self::Open,
            Self::Open => Self::Closed,
        }
    }
}

impl std::fmt::Display for EquipmentStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Open => write!(f, "open"),
            Self::Closed => write!(f, "closed"),
            Self::Partial => write!(f, "partial"),
        }
    }
}

// Equipment model
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Equipment {
    pub id: uuid::Uuid,
    pub name: String,
    #[serde(rename = "equipment_type")]
    pub kind: EquipmentType,
    pub status: EquipmentStatus,
    pub difficulty: Option<PisteDifficulty>,
}

impl FromRow<'_, sqlx::postgres::PgRow> for Equipment {
    fn from_row(row: &sqlx::postgres::PgRow) -> Result<Self, sqlx::Error> {
        Ok(Equipment {
            id: row.try_get("id")?,
            name: row.try_get("name")?,
            kind: row.try_get("equipment_type")?,
            status: row.try_get("status")?,
            difficulty: row.try_get("difficulty")?,
        })
    }
}

#[allow(dead_code)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HelloAssoErrorResponse {
    pub error: String,
    pub error_description: Option<String>,
}

// ── CMS content blocks ──────────────────────────────────────────────

/// An editable content block for the frontpage CMS.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContentBlock {
    pub slug: String,
    pub title: String,
    pub body: String,
    pub image_id: Option<uuid::Uuid>,
    pub link_url: Option<String>,
    pub link_label: Option<String>,
    pub updated_at: DateTime<Utc>,
}

impl FromRow<'_, sqlx::postgres::PgRow> for ContentBlock {
    fn from_row(row: &sqlx::postgres::PgRow) -> Result<Self, sqlx::Error> {
        Ok(ContentBlock {
            slug: row.try_get("slug")?,
            title: row.try_get("title")?,
            body: row.try_get("body")?,
            image_id: row.try_get("image_id")?,
            link_url: row.try_get("link_url")?,
            link_label: row.try_get("link_label")?,
            updated_at: row.try_get("updated_at")?,
        })
    }
}

impl ContentBlock {
    /// Render the markdown body to sanitised HTML.
    ///
    /// Uses `pulldown-cmark` for Markdown→HTML then `ammonia` to strip
    /// dangerous tags (`<script>`, `<iframe>`, event-handler attributes, …)
    /// while keeping safe formatting elements.  All links open in a new tab.
    #[must_use]
    pub fn render_body(&self, prefix: &str) -> String {
        crate::markdown::render(&self.body, prefix)
    }
}

/// Thin wrapper around a `HashMap<String, ContentBlock>` that always returns
/// a reference: the real block when present, or a built-in placeholder whose
/// title and body make it obvious the content is missing.
#[derive(Clone)]
pub struct ContentMap {
    blocks: std::collections::HashMap<String, ContentBlock>,
    placeholder: ContentBlock,
}

impl ContentMap {
    /// Build from the map returned by `get_all_contents()`.
    #[must_use]
    pub fn new(blocks: std::collections::HashMap<String, ContentBlock>) -> Self {
        Self {
            blocks,
            placeholder: ContentBlock {
                slug: String::new(),
                title: "[contenu manquant]".to_string(),
                body: "[contenu manquant]".to_string(),
                image_id: None,
                link_url: None,
                link_label: None,
                updated_at: Utc::now(),
            },
        }
    }

    /// Get a content block by slug, or the placeholder if missing.
    #[must_use]
    pub fn get(&self, slug: &str) -> &ContentBlock {
        self.blocks.get(slug).unwrap_or(&self.placeholder)
    }
}

/// A CMS image stored in the database (separate from volunteer photos).
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct ContentImage {
    pub id: uuid::Uuid,
    pub data: Vec<u8>,
    pub content_type: String,
    pub filename: String,
    pub created_at: DateTime<Utc>,
}

impl FromRow<'_, sqlx::postgres::PgRow> for ContentImage {
    fn from_row(row: &sqlx::postgres::PgRow) -> Result<Self, sqlx::Error> {
        Ok(ContentImage {
            id: row.try_get("id")?,
            data: row.try_get("data")?,
            content_type: row.try_get("content_type")?,
            filename: row.try_get("filename")?,
            created_at: row.try_get("created_at")?,
        })
    }
}

// ── News (RSS feed items stored in DB) ──────────────────────────────

/// A news item row for display (without the image binary data).
#[derive(Clone, Debug, Default)]
pub struct NewsRow {
    pub id: uuid::Uuid,
    pub guid: String,
    pub text: String,
    pub link: String,
    pub pub_date: Option<DateTime<Utc>>,
    pub has_image: bool,
}
