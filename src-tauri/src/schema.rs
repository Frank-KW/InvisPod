use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use zeroize::ZeroizeOnDrop;

pub const CURRENT_PAYLOAD_VERSION: u32 = 3;
pub const MAX_PAYLOAD_BYTES: usize = 8 * 1024 * 1024;

const MAX_GROUPS: usize = 10_000;
const MAX_ITEMS: usize = 100_000;
const MAX_ID_CHARS: usize = 128;
const MAX_NAME_CHARS: usize = 512;
const MAX_DESCRIPTION_CHARS: usize = 4_096;
const MAX_USERNAME_CHARS: usize = 2_048;
const MAX_PASSWORD_CHARS: usize = 16_384;
const MAX_CATEGORY_CHARS: usize = 512;
const MAX_DATE_CHARS: usize = 64;
const MAX_BACKUP_PREFIX_CHARS: usize = 128;
const LEGACY_DEFAULT_AUTO_LOCK_MINUTES: u16 = 5;

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct VaultGroup {
    id: String,
    name: String,
    description: String,
    created_at: String,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum ItemStatus {
    Ok,
    Watch,
    Alert,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct VaultItem {
    id: String,
    name: String,
    username: String,
    password: String,
    category: String,
    group_id: Option<String>,
    created_at: String,
    updated_at: String,
    strength: u8,
    status: ItemStatus,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct AppSettings {
    default_generator_length: u8,
    auto_copy_generated_passwords: bool,
    confirm_before_delete: bool,
    reveal_selected_passwords_by_default: bool,
    show_strength_feedback: bool,
    backup_file_prefix: String,
    auto_lock_minutes: u16,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct LegacyBackupSettingsV1 {
    default_generator_length: u8,
    auto_copy_generated_passwords: bool,
    confirm_before_delete: bool,
    reveal_selected_passwords_by_default: bool,
    show_strength_feedback: bool,
    backup_file_prefix: String,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct LegacyBackupV1 {
    version: u32,
    exported_at: String,
    settings: LegacyBackupSettingsV1,
    groups: Vec<VaultGroup>,
    items: Vec<VaultItem>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct LegacyPayload {
    version: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    exported_at: Option<String>,
    groups: Vec<VaultGroup>,
    items: Vec<VaultItem>,
    #[serde(skip_serializing_if = "Option::is_none")]
    settings: Option<AppSettings>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct CurrentPayload {
    version: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    exported_at: Option<String>,
    groups: Vec<VaultGroup>,
    items: Vec<VaultItem>,
    settings: AppSettings,
}

#[derive(Debug, PartialEq, ZeroizeOnDrop)]
pub struct ValidatedPayload {
    pub json: String,
    pub group_count: usize,
    pub item_count: usize,
}

fn check_text(value: &str, field: &str, max_chars: usize, allow_empty: bool) -> Result<(), String> {
    let count = value.chars().count();
    if (!allow_empty && value.trim().is_empty()) || count > max_chars {
        return Err(format!("Vault payload field '{field}' is invalid."));
    }
    Ok(())
}

fn check_secret(value: &str, field: &str, max_chars: usize) -> Result<(), String> {
    if value.is_empty() || value.chars().count() > max_chars {
        return Err(format!("Vault payload field '{field}' is invalid."));
    }
    Ok(())
}

fn validate_contents(
    groups: &[VaultGroup],
    items: &[VaultItem],
    settings: Option<&AppSettings>,
    exported_at: Option<&str>,
) -> Result<(), String> {
    if groups.len() > MAX_GROUPS || items.len() > MAX_ITEMS {
        return Err("Vault payload contains too many records.".into());
    }

    if let Some(value) = exported_at {
        check_text(value, "exportedAt", MAX_DATE_CHARS, false)?;
    }

    let mut group_ids = HashSet::with_capacity(groups.len());
    for group in groups {
        check_text(&group.id, "group.id", MAX_ID_CHARS, false)?;
        check_text(&group.name, "group.name", MAX_NAME_CHARS, false)?;
        check_text(
            &group.description,
            "group.description",
            MAX_DESCRIPTION_CHARS,
            true,
        )?;
        check_text(&group.created_at, "group.createdAt", MAX_DATE_CHARS, false)?;
        if !group_ids.insert(group.id.as_str()) {
            return Err("Vault payload contains a duplicate group ID.".into());
        }
    }

    let mut item_ids = HashSet::with_capacity(items.len());
    for item in items {
        check_text(&item.id, "item.id", MAX_ID_CHARS, false)?;
        check_text(&item.name, "item.name", MAX_NAME_CHARS, false)?;
        check_text(&item.username, "item.username", MAX_USERNAME_CHARS, false)?;
        check_secret(&item.password, "item.password", MAX_PASSWORD_CHARS)?;
        check_text(&item.category, "item.category", MAX_CATEGORY_CHARS, false)?;
        check_text(&item.created_at, "item.createdAt", MAX_DATE_CHARS, false)?;
        check_text(&item.updated_at, "item.updatedAt", MAX_DATE_CHARS, false)?;
        if item.strength > 100 {
            return Err("Vault payload contains an invalid password strength.".into());
        }
        if let Some(group_id) = item.group_id.as_deref() {
            check_text(group_id, "item.groupId", MAX_ID_CHARS, false)?;
            if !group_ids.contains(group_id) {
                return Err("Vault payload contains an item with an unknown group ID.".into());
            }
        }
        if !item_ids.insert(item.id.as_str()) {
            return Err("Vault payload contains a duplicate item ID.".into());
        }
    }

    if let Some(settings) = settings {
        if !(12..=64).contains(&settings.default_generator_length) {
            return Err("Vault payload contains an invalid generator length.".into());
        }
        if settings.auto_lock_minutes > 120 {
            return Err("Vault payload contains an invalid auto-lock interval.".into());
        }
        check_text(
            &settings.backup_file_prefix,
            "settings.backupFilePrefix",
            MAX_BACKUP_PREFIX_CHARS,
            false,
        )?;
    }

    Ok(())
}

pub fn validate_and_normalize_payload(json: &str) -> Result<ValidatedPayload, String> {
    if json.len() > MAX_PAYLOAD_BYTES {
        return Err("Vault payload is too large.".into());
    }

    let value: serde_json::Value =
        serde_json::from_str(json).map_err(|e| format!("Vault payload is not valid JSON: {e}"))?;
    let version = value
        .get("version")
        .and_then(serde_json::Value::as_u64)
        .ok_or("Vault payload has no supported version.")?;

    match version {
    2 => {
      let payload: LegacyPayload = serde_json::from_value(value)
        .map_err(|e| format!("Vault payload version 2 is invalid: {e}"))?;
      validate_contents(
        &payload.groups,
        &payload.items,
        payload.settings.as_ref(),
        payload.exported_at.as_deref(),
      )?;
      let group_count = payload.groups.len();
      let item_count = payload.items.len();
      Ok(ValidatedPayload {
        json: serde_json::to_string(&payload).map_err(|e| e.to_string())?,
        group_count,
        item_count,
      })
    }
    version if version == u64::from(CURRENT_PAYLOAD_VERSION) => {
      let payload: CurrentPayload = serde_json::from_value(value)
        .map_err(|e| format!("Vault payload version {CURRENT_PAYLOAD_VERSION} is invalid: {e}"))?;
      validate_contents(
        &payload.groups,
        &payload.items,
        Some(&payload.settings),
        payload.exported_at.as_deref(),
      )?;
      let group_count = payload.groups.len();
      let item_count = payload.items.len();
      Ok(ValidatedPayload {
        json: serde_json::to_string(&payload).map_err(|e| e.to_string())?,
        group_count,
        item_count,
      })
    }
    _ => Err(format!(
      "Unsupported vault payload version {version}. This version of InvisPod supports versions 2 and {CURRENT_PAYLOAD_VERSION}."
    )),
  }
}

pub fn validate_and_migrate_legacy_backup(json: &str) -> Result<ValidatedPayload, String> {
    if json.len() > MAX_PAYLOAD_BYTES {
        return Err("Legacy backup is too large.".into());
    }

    let backup: LegacyBackupV1 = serde_json::from_str(json)
        .map_err(|e| format!("Legacy plaintext backup version 1 is invalid: {e}"))?;
    if backup.version != 1 {
        return Err(format!(
            "Unsupported legacy plaintext backup version {}. InvisPod supports version 1 plaintext exports.",
            backup.version
        ));
    }

    let settings = AppSettings {
        default_generator_length: backup.settings.default_generator_length,
        auto_copy_generated_passwords: backup.settings.auto_copy_generated_passwords,
        confirm_before_delete: backup.settings.confirm_before_delete,
        reveal_selected_passwords_by_default: backup.settings.reveal_selected_passwords_by_default,
        show_strength_feedback: backup.settings.show_strength_feedback,
        backup_file_prefix: backup.settings.backup_file_prefix,
        auto_lock_minutes: LEGACY_DEFAULT_AUTO_LOCK_MINUTES,
    };
    validate_contents(
        &backup.groups,
        &backup.items,
        Some(&settings),
        Some(&backup.exported_at),
    )?;

    let group_count = backup.groups.len();
    let item_count = backup.items.len();
    let payload = CurrentPayload {
        version: CURRENT_PAYLOAD_VERSION,
        exported_at: Some(backup.exported_at),
        groups: backup.groups,
        items: backup.items,
        settings,
    };
    Ok(ValidatedPayload {
        json: serde_json::to_string(&payload).map_err(|e| e.to_string())?,
        group_count,
        item_count,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const GROUP: &str =
        r#"{"id":"g1","name":"Email","description":"","createdAt":"2026-09-12T00:00:00Z"}"#;
    const ITEM: &str = r#"{"id":"i1","name":"Mail","username":"me@example.com","password":"  密码  ","category":"Email","groupId":"g1","createdAt":"2026-09-12T00:00:00Z","updatedAt":"2026-09-12T00:00:00Z","strength":77,"status":"ok"}"#;
    const SETTINGS: &str = r#"{"defaultGeneratorLength":18,"autoCopyGeneratedPasswords":false,"confirmBeforeDelete":true,"revealSelectedPasswordsByDefault":false,"showStrengthFeedback":true,"backupFilePrefix":"keeper-backup","autoLockMinutes":5}"#;

    #[test]
    fn accepts_legacy_payloads_without_settings() {
        let json = format!(r#"{{"version":2,"groups":[{GROUP}],"items":[{ITEM}]}}"#);
        let result = validate_and_normalize_payload(&json).unwrap();
        assert_eq!(result.group_count, 1);
        assert_eq!(result.item_count, 1);
        assert!(result.json.contains(r#""password":"  密码  ""#));
    }

    #[test]
    fn preserves_a_password_made_only_of_whitespace() {
        let whitespace_item = ITEM.replace("  密码  ", "   ");
        let json = format!(
            r#"{{"version":3,"groups":[{GROUP}],"items":[{whitespace_item}],"settings":{SETTINGS}}}"#
        );
        let result = validate_and_normalize_payload(&json).unwrap();
        assert!(result.json.contains(r#""password":"   ""#));
    }

    #[test]
    fn accepts_current_payloads_with_settings() {
        let json =
            format!(r#"{{"version":3,"groups":[{GROUP}],"items":[{ITEM}],"settings":{SETTINGS}}}"#);
        assert!(validate_and_normalize_payload(&json).is_ok());
    }

    #[test]
    fn rejects_future_payloads_and_unknown_references() {
        let future = r#"{"version":99,"groups":[],"items":[],"settings":{}}"#;
        assert!(validate_and_normalize_payload(future)
            .unwrap_err()
            .contains("Unsupported"));

        let json = format!(r#"{{"version":3,"groups":[],"items":[{ITEM}],"settings":{SETTINGS}}}"#);
        assert!(validate_and_normalize_payload(&json)
            .unwrap_err()
            .contains("unknown group ID"));
    }

    #[test]
    fn rejects_incomplete_records() {
        let json = format!(
            r#"{{"version":3,"groups":[],"items":[{{"id":"i1","name":"Mail","password":"secret"}}],"settings":{SETTINGS}}}"#
        );
        assert!(validate_and_normalize_payload(&json).is_err());
    }

    #[test]
    fn migrates_legacy_plaintext_backup_to_current_encrypted_payload_shape() {
        let legacy_settings = r#"{"defaultGeneratorLength":18,"autoCopyGeneratedPasswords":false,"confirmBeforeDelete":true,"revealSelectedPasswordsByDefault":false,"showStrengthFeedback":true,"backupFilePrefix":"keeper-backup"}"#;
        let json = format!(
            r#"{{"version":1,"exportedAt":"2026-09-12T14:15:55.700Z","settings":{legacy_settings},"groups":[{GROUP}],"items":[{ITEM}]}}"#
        );

        let result = validate_and_migrate_legacy_backup(&json).unwrap();
        let migrated: serde_json::Value = serde_json::from_str(&result.json).unwrap();
        assert_eq!(result.group_count, 1);
        assert_eq!(result.item_count, 1);
        assert_eq!(migrated["version"], CURRENT_PAYLOAD_VERSION);
        assert_eq!(migrated["settings"]["autoLockMinutes"], 5);
        assert_eq!(migrated["items"][0]["password"], "  密码  ");
    }

    #[test]
    fn rejects_malformed_or_non_v1_plaintext_backups() {
        let wrong_version = r#"{"version":2,"exportedAt":"2026-09-12T14:15:55.700Z","settings":{"defaultGeneratorLength":18,"autoCopyGeneratedPasswords":false,"confirmBeforeDelete":true,"revealSelectedPasswordsByDefault":false,"showStrengthFeedback":true,"backupFilePrefix":"keeper-backup"},"groups":[],"items":[]}"#;
        assert!(validate_and_migrate_legacy_backup(wrong_version)
            .unwrap_err()
            .contains("Unsupported legacy plaintext backup version"));

        let missing_settings =
            r#"{"version":1,"exportedAt":"2026-09-12T14:15:55.700Z","groups":[],"items":[]}"#;
        assert!(validate_and_migrate_legacy_backup(missing_settings).is_err());
    }
}
