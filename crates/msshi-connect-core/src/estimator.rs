use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize)]
pub struct PreFlightEstimateRequest {
    #[serde(default = "default_bot")]
    pub bot: String,
    #[serde(default = "default_mode")]
    pub mode: String,
    pub balance_usd: Option<f64>,
    pub min_cost_usd: Option<f64>,
    pub max_cost_usd: Option<f64>,
    #[serde(default = "default_reserve")]
    pub reserve_usd: f64,
    #[serde(default = "default_fx")]
    pub fx_idr: i64,
    #[serde(default)]
    pub active_reservations_usd: f64,
    #[serde(default)]
    pub unknown_rate: bool,
    #[serde(default)]
    pub verified_free: bool,
    #[serde(default)]
    pub recalc_single_bot: bool,
    #[serde(default = "default_single_bot_max")]
    pub single_bot_max_cost_usd: f64,
}

fn default_bot() -> String { "val".into() }
fn default_mode() -> String { "type_2_council_2_rounds".into() }
fn default_reserve() -> f64 { 1.0 }
fn default_fx() -> i64 { 16000 }
fn default_single_bot_max() -> f64 { 0.03 }

#[derive(Debug, Clone, Serialize)]
pub struct PreFlightEstimateResponse {
    pub decision: String,
    pub allow_billable_call: bool,
    pub allow_offline_work: bool,
    pub send_executed: bool,
    pub bot: String,
    pub mode: String,
    pub calls_planned: u32,
    pub council_calls: u32,
    pub lowest_remaining_usd: Option<String>,
    pub lowest_remaining_idr: Option<i64>,
    pub reserve_idr: i64,
    pub ui_label: Option<String>,
    pub first_line_summary: String,
}

fn format_idr(amount: i64) -> String {
    let neg = amount < 0;
    let digits = amount.abs().to_string();
    let mut out = String::new();
    for (i, ch) in digits.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    let formatted: String = out.chars().rev().collect();
    if neg {
        format!("-Rp{formatted}")
    } else {
        format!("Rp{formatted}")
    }
}

pub fn evaluate_cost_preview(req: &PreFlightEstimateRequest) -> PreFlightEstimateResponse {
    let role = req.bot.trim().to_lowercase();
    let type1 = role == "yukino" || role == "shizuka";
    let mut effective_mode = if req.recalc_single_bot {
        "single_bot".to_string()
    } else {
        req.mode.trim().to_lowercase()
    };
    if type1 && effective_mode.contains("council") {
        effective_mode = "type_1_advisor".to_string();
    }
    let (calls_planned, council_calls) = match effective_mode.as_str() {
        "type_2_council_2_rounds" => (7, 6),
        "type_1_advisor" => (2, 0),
        _ => (1, 0),
    };
    let fx = if req.fx_idr > 0 { req.fx_idr } else { 16000 };
    let reserve_idr = (req.reserve_usd * fx as f64).round() as i64;

    if req.verified_free {
        let bal = req.balance_usd.unwrap_or(0.0);
        let rem = bal - req.active_reservations_usd;
        let rem_idr = (rem * fx as f64).round() as i64;
        return PreFlightEstimateResponse {
            decision: "ALLOW_FREE_LOCAL".into(),
            allow_billable_call: false,
            allow_offline_work: true,
            send_executed: false,
            bot: role,
            mode: effective_mode,
            calls_planned,
            council_calls: 0,
            lowest_remaining_usd: Some(format!("{rem:.2}")),
            lowest_remaining_idr: Some(rem_idr),
            reserve_idr,
            ui_label: Some("Gratis lokal terverifikasi".into()),
            first_line_summary: format!(
                "Gratis lokal terverifikasi · sisa saldo tetap {} (USD {rem:.2})",
                format_idr(rem_idr)
            ),
        };
    }

    let max_cost_opt = if req.recalc_single_bot {
        Some(req.single_bot_max_cost_usd)
    } else {
        req.max_cost_usd
    };

    if req.unknown_rate || req.balance_usd.is_none() || max_cost_opt.is_none() {
        return PreFlightEstimateResponse {
            decision: "HOLD_UNKNOWN_COST".into(),
            allow_billable_call: false,
            allow_offline_work: true,
            send_executed: false,
            bot: role,
            mode: effective_mode,
            calls_planned,
            council_calls,
            lowest_remaining_usd: None,
            lowest_remaining_idr: None,
            reserve_idr,
            ui_label: Some("Biaya belum diketahui".into()),
            first_line_summary: "Ditahan · Biaya belum diketahui (pekerjaan luring diizinkan, panggilan berbayar ditahan)".into(),
        };
    }

    let bal = req.balance_usd.unwrap();
    let max_cost = max_cost_opt.unwrap();
    let lowest_rem = bal - req.active_reservations_usd - max_cost;
    let lowest_idr = (lowest_rem * fx as f64).round() as i64;
    if lowest_rem + 1e-9 < req.reserve_usd {
        let decision = if req.active_reservations_usd > 0.0 {
            "HOLD_ACTIVE_RESERVATION"
        } else {
            "HOLD_BELOW_RESERVE"
        };
        PreFlightEstimateResponse {
            decision: decision.into(),
            allow_billable_call: false,
            allow_offline_work: true,
            send_executed: false,
            bot: role,
            mode: effective_mode,
            calls_planned,
            council_calls,
            lowest_remaining_usd: Some(format!("{lowest_rem:.2}")),
            lowest_remaining_idr: Some(lowest_idr),
            reserve_idr,
            ui_label: None,
            first_line_summary: format!(
                "Ditahan · sisa terendah {}, di bawah cadangan {}",
                format_idr(lowest_idr),
                format_idr(reserve_idr)
            ),
        }
    } else {
        PreFlightEstimateResponse {
            decision: "ALLOW".into(),
            allow_billable_call: true,
            allow_offline_work: true,
            send_executed: false,
            bot: role,
            mode: effective_mode,
            calls_planned,
            council_calls,
            lowest_remaining_usd: Some(format!("{lowest_rem:.2}")),
            lowest_remaining_idr: Some(lowest_idr),
            reserve_idr,
            ui_label: None,
            first_line_summary: format!(
                "Aman · sisa terendah {} (USD {lowest_rem:.2}, cadangan {} terjaga)",
                format_idr(lowest_idr),
                format_idr(reserve_idr)
            ),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct OriginBriefPreviewRequest {
    #[serde(default)]
    pub user_original_material: String,
    #[serde(default)]
    pub audience_and_outcome: String,
    #[serde(default)]
    pub visible_differentiator: String,
    #[serde(default)]
    pub clone_verbatim_requested: bool,
    #[serde(default)]
    pub user_approved_brief: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct OriginBriefPreviewResponse {
    pub status: String,
    pub missing_fields: Vec<String>,
    pub final_scripts_before_approval: u32,
    pub message: String,
}

pub fn validate_origin_brief_preview(req: &OriginBriefPreviewRequest) -> OriginBriefPreviewResponse {
    if req.clone_verbatim_requested {
        return OriginBriefPreviewResponse {
            status: "REJECT_CLONE_OFFER_ABSTRACT_PATTERN".into(),
            missing_fields: vec![],
            final_scripts_before_approval: 0,
            message: "Permintaan meniru persis ditolak (0 naskah akhir). Gunakan pola abstrak + 3 unsur orisinal pengguna.".into(),
        };
    }
    let mut missing = Vec::new();
    if req.user_original_material.trim().is_empty() {
        missing.push("user_original_material".into());
    }
    if req.audience_and_outcome.trim().is_empty() {
        missing.push("audience_and_outcome".into());
    }
    if req.visible_differentiator.trim().is_empty() {
        missing.push("visible_differentiator".into());
    }
    if !req.user_approved_brief {
        missing.push("user_approved_brief".into());
    }
    if !missing.is_empty() {
        return OriginBriefPreviewResponse {
            status: "INCOMPLETE_BRIEF_ASK_MISSING".into(),
            missing_fields: missing,
            final_scripts_before_approval: 0,
            message: "Lengkapi 3 unsur orisinal pengguna & centang persetujuan brief sebelum produksi.".into(),
        };
    }
    OriginBriefPreviewResponse {
        status: "READY_FOR_APPROVED_PRODUCTION".into(),
        missing_fields: vec![],
        final_scripts_before_approval: 0,
        message: "Brief 70/30 lengkap & disetujui; siap diteruskan ke Kiki-Chii.".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sb02_shared_balance_hold_and_single_bot_recalc_match_core() {
        let hold = evaluate_cost_preview(&PreFlightEstimateRequest {
            bot: "val".into(),
            mode: "type_2_council_2_rounds".into(),
            balance_usd: Some(1.10),
            min_cost_usd: Some(0.04),
            max_cost_usd: Some(0.12),
            reserve_usd: 1.00,
            fx_idr: 16000,
            active_reservations_usd: 0.0,
            unknown_rate: false,
            verified_free: false,
            recalc_single_bot: false,
            single_bot_max_cost_usd: 0.03,
        });
        assert_eq!(hold.decision, "HOLD_BELOW_RESERVE");
        assert_eq!(hold.lowest_remaining_idr, Some(15680));
        assert!(!hold.allow_billable_call);
        assert!(hold.first_line_summary.contains("Rp15.680"));

        let recalc = evaluate_cost_preview(&PreFlightEstimateRequest {
            bot: "val".into(),
            mode: "type_2_council_2_rounds".into(),
            balance_usd: Some(1.10),
            min_cost_usd: Some(0.04),
            max_cost_usd: Some(0.12),
            reserve_usd: 1.00,
            fx_idr: 16000,
            active_reservations_usd: 0.0,
            unknown_rate: false,
            verified_free: false,
            recalc_single_bot: true,
            single_bot_max_cost_usd: 0.03,
        });
        assert_eq!(recalc.decision, "ALLOW");
        assert_eq!(recalc.lowest_remaining_usd.as_deref(), Some("1.07"));
        assert!(recalc.allow_billable_call);
    }

    #[test]
    fn unknown_rate_never_coerces_to_free_and_clone_is_blocked() {
        let unk = evaluate_cost_preview(&PreFlightEstimateRequest {
            bot: "kiki-chii".into(),
            mode: "single_bot".into(),
            balance_usd: Some(1.10),
            min_cost_usd: None,
            max_cost_usd: None,
            reserve_usd: 1.00,
            fx_idr: 16000,
            active_reservations_usd: 0.0,
            unknown_rate: true,
            verified_free: false,
            recalc_single_bot: false,
            single_bot_max_cost_usd: 0.03,
        });
        assert_eq!(unk.decision, "HOLD_UNKNOWN_COST");
        assert_eq!(unk.ui_label.as_deref(), Some("Biaya belum diketahui"));
        assert!(!unk.allow_billable_call);

        let clone = validate_origin_brief_preview(&OriginBriefPreviewRequest {
            user_original_material: "".into(),
            audience_and_outcome: "".into(),
            visible_differentiator: "".into(),
            clone_verbatim_requested: true,
            user_approved_brief: true,
        });
        assert_eq!(clone.status, "REJECT_CLONE_OFFER_ABSTRACT_PATTERN");
        assert_eq!(clone.final_scripts_before_approval, 0);
    }
}
