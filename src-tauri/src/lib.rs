//! Adjuvandum's backend. Start here to see how the pieces connect:
//!
//! * `crypto`   PIN and recovery key -> database key (Argon2id, key wrapping)
//! * `vault`    the files on disk: keys.json, lockout, backups
//! * `backup`   backup files for a stick, the restore drill, and restoring (Phase 10)
//! * `db`       opening the SQLCipher database, schema migrations, change log
//! * `catalog`  the seed catalog from data/seed/, imported on unlock, and the link check
//! * `templates` category templates (subcategories and fields) from data/reference/
//! * `links`    typed two-way links between records
//! * `profile`  energy (NASEM 2023), macronutrient and vitamin/mineral needs per person
//! * `usda`     USDA reference foods (offline) that fill nutrition blanks
//! * `units`    U.S. customary <-> metric, and IU conversions for vitamin labels
//! * `inventory` products, lots, locations, reductions, burn rate, reorder point, dispersal
//! * `export`   CSV writer for exports the user asks for
//! * `household` household members' profiles (U.S. units in, metric stored) and their needs
//! * `knowledge` the Reference Library: guides, search, herb pages, finds, practice, photos, binder,
//!   and the safety gates (look-alikes, mushroom checklist, carrot family) enforced in the backend
//! * `attention` what needs attention now (critical and caution), for the opening window and "!" buttons
//! * `commands` the only functions the interface can call

pub mod attention;
pub mod backup;
pub mod shopping;
pub mod stewardship;
pub mod bugout;
pub mod careers;
pub mod catalog;
pub mod community;
pub mod complexity;
pub mod commands;
pub mod crypto;
pub mod db;
pub mod emergency;
pub mod export;
pub mod household;
pub mod inventory;
pub mod kids;
pub mod updates;
pub mod knowledge;
pub mod library;
pub mod medicine;
pub mod money;
pub mod location;
pub mod longevity;
pub mod welcome;
pub mod links;
pub mod network;
pub mod people;
pub mod planning;
pub mod ordinis;
pub mod practice;
pub mod profile;
pub mod radio;
pub mod readiness;
pub mod risk;
pub mod reports;
pub mod testrun;
pub mod rhythm;
pub mod templates;
pub mod units;
pub mod usda;
pub mod vault;
pub mod households;
pub mod moving;
pub mod syslock;

use commands::AppState;

/// WebView2 (Edge's engine) settings for every window (Phase 10 energy audit, 2026-12-02).
/// Tauri's own defaults, plus: no background networking, component updates, error
/// reports or link pings, so the engine itself never reaches the internet or wakes up
/// for it. Every window must use the same string (tauri.conf.json too): WebView2 will
/// not open a second window with different settings. A test checks they match.
pub const BROWSER_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --disable-background-networking --disable-component-update --disable-domain-reliability --no-pings";
use tauri::Manager;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            // Data folder: %LOCALAPPDATA%\Adjuvandum. (ADJUVANDUM_DATA_DIR overrides it,
            // which lets testing use a throwaway folder.)
            let dir = match std::env::var_os("ADJUVANDUM_DATA_DIR") {
                Some(d) => d.into(),
                None => app.path().local_data_dir()?.join("Adjuvandum"),
            };
            // A newer USDA table the household downloaded (Settings › Newer public data),
            // if it is newer than the built-in one and has the same columns.
            usda::use_downloaded(&dir);
            let mut state = AppState::new(vault::Vault::new(dir.clone())?);
            state.photo_dir = resource_folder(app, &dir, "photos");
            state.manual_dir = resource_folder(app, &dir, "manuals");
            app.manage(state);
            // Lock when Windows sleeps or is locked (Windows key + L): src/syslock.rs.
            syslock::watch(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::status,
            commands::practice_start,
            commands::practice_end,
            commands::begin_setup,
            commands::finish_setup,
            commands::cancel_setup,
            commands::unlock,
            commands::sign_in_households,
            commands::household_choose,
            commands::household_choose_by_name,
            commands::household_add,
            commands::household_back,
            commands::household_rename,
            commands::move_receive_start,
            commands::move_send_start,
            commands::move_progress,
            commands::move_stop,
            commands::move_open,
            commands::move_remove_here,
            commands::recover,
            commands::lock,
            commands::change_pin,
            commands::begin_new_recovery_key,
            commands::confirm_new_recovery_key,
            commands::cancel_new_recovery_key,
            commands::recent_changes,
            commands::export_change_log,
            commands::app_info,
            commands::open_donation_page,
            commands::backup_state,
            commands::make_backup,
            commands::check_backup,
            commands::restore_backup,
            commands::preview_backup,
            commands::kept_copies,
            commands::check_kept,
            commands::bring_back_kept,
            commands::power_saver,
            commands::data_updates_state,
            commands::check_newer_data,
            commands::kids_start,
            commands::kids_page,
            commands::kids_chore_done,
            commands::kids_practiced,
            commands::kids_leave,
            commands::categories,
            commands::role_pages,
            commands::steward_state,
            commands::steward_set_period,
            commands::steward_start_count,
            commands::steward_set_counted,
            commands::steward_post_count,
            commands::steward_cancel_count,
            commands::steward_settle,
            commands::steward_close,
            commands::radio_view,
            commands::radio_download,
            commands::radio_save_to_stick,
            commands::radio_load_from_stick,
            commands::radio_gear_save,
            commands::radio_gear_delete,
            commands::radio_custom_save,
            commands::radio_custom_delete,
            commands::radio_set_county,
            commands::stoves_view,
            commands::stoves_set_elevation,
            commands::addon_preview,
            commands::addon_add,
            commands::addon_remove,
            commands::stove_save,
            commands::burner_add,
            commands::undesignated_roles,
            commands::burner_safety,
            commands::stove_delete,
            commands::burner_set_use,
            commands::burner_combine,
            commands::fuel_add,
            commands::cook_fuel,
            commands::meals_view,
            commands::meal_preview,
            commands::meal_save,
            commands::meal_delete,
            commands::meal_log,
            commands::meal_undo,
            commands::meal_logged,
            commands::meals_week,
            commands::meal_modify,
            commands::water_view,
            commands::water_add,
            commands::water_refilled,
            commands::water_set_filled,
            commands::water_source_save,
            commands::water_source_delete,
            commands::template_fields,
            commands::search,
            commands::catalog_entry,
            commands::products,
            commands::product_detail,
            commands::create_entry,
            commands::update_product,
            commands::delete_product,
            commands::add_lots,
            commands::reduce_stock,
            commands::take_stock,
            commands::move_lot,
            commands::update_lot_dates,
            commands::locations,
            commands::create_location,
            commands::set_location_use,
            commands::links_for,
            commands::add_link,
            commands::remove_link,
            commands::household,
            commands::save_person,
            commands::remove_person,
            commands::person_needs,
            commands::usda_search,
            commands::usda_food,
            commands::seed_guide,
            commands::product_nutrition,
            commands::preview_nutrition,
            commands::dashboard,
            commands::settings,
            commands::save_settings,
            commands::goals,
            commands::save_goal,
            commands::goal_measures,
            commands::goal_capacity,
            commands::save_goal_capacity,
            commands::check_in_goal,
            commands::delete_goal,
            commands::person_skills,
            commands::skill_suggestions,
            commands::save_person_skill,
            commands::delete_person_skill,
            commands::certifications,
            commands::save_certification,
            commands::delete_certification,
            commands::save_pathway,
            commands::delete_pathway,
            commands::dependencies,
            commands::save_dependency,
            commands::delete_dependency,
            commands::errands,
            commands::radio_mark_eas,
            commands::table_open_seats,
            commands::table_seats,
            commands::table_focus,
            commands::table_their_side_of,
            commands::table_goes,
            commands::currencies,
            commands::set_currency,
            commands::save_errand,
            commands::delete_errand,
            commands::open_digest,
            commands::digest,
            commands::attention,
            commands::trust_state,
            commands::reconfirm_trust,
            commands::vendor_kinds,
            commands::stores,
            commands::save_store,
            commands::delete_store,
            commands::product_vendor,
            commands::set_product_vendor,
            commands::shopping_list,
            commands::shop_add,
            commands::shop_remove_added,
            commands::aside_open,
            commands::aside_request,
            commands::aside_go,
            commands::save_shop_split,
            commands::finish_trip,
            commands::shopping_trips,
            commands::pantry_days,
            commands::set_pantry_days,
            commands::medicines,
            commands::save_medicine,
            commands::delete_medicine,
            commands::dosing_for,
            commands::dosing_reference,
            commands::snooze_reminder,
            commands::reminder_done,
            commands::honesty_report,
            commands::tasks,
            commands::save_task,
            commands::delete_task,
            commands::run_task,
            commands::task_runs,
            commands::product_wear,
            commands::giving,
            commands::log_gift,
            commands::approve_gift,
            commands::decline_gift,
            commands::household_relations,
            commands::set_relation,
            commands::people_options,
            commands::contacts,
            commands::person_detail,
            commands::save_contact,
            commands::take_in,
            commands::depart,
            commands::test_run_scenarios,
            commands::risk_view,
            commands::risk_tolerance,
            commands::risk_save_tolerance,
            commands::risk_save_entry,
            commands::risk_attitudes,
            commands::risk_save_attitude,
            commands::risk_clear_attitude,
            commands::save_scenario_order,
            commands::test_run_assumptions,
            commands::save_test_run_assumptions,
            commands::reset_test_run_assumptions,
            commands::run_test,
            commands::saved_test_runs,
            commands::test_run,
            commands::delete_test_run,
            commands::approve_test_run_actions,
            commands::save_review,
            commands::reviews,
            commands::delete_review,
            commands::emergency_plans,
            commands::save_plan,
            commands::delete_plan,
            commands::save_plan_role,
            commands::delete_plan_role,
            commands::save_comms,
            commands::contact_groups,
            commands::save_contact_group,
            commands::delete_contact_group,
            commands::set_group_member,
            commands::set_knows,
            commands::quick_contact,
            commands::routes,
            commands::save_route,
            commands::delete_route,
            commands::succession,
            commands::save_succession,
            commands::calling,
            commands::set_tiered_calling,
            commands::set_reached,
            commands::household_order,
            commands::save_household_order,
            commands::set_stays_with,
            commands::supreme_head,
            commands::person_holdings,
            commands::record_death,
            commands::left_open,
            commands::take_over,
            commands::memorials,
            commands::undo_death,
            commands::network_assessment,
            commands::set_emergency_stage,
            commands::reports_list,
            commands::report_favorites,
            commands::set_report_favorite,
            commands::thresholds,
            commands::set_threshold,
            commands::report,
            commands::reports_html,
            commands::export_report,
            commands::take_snapshots,
            commands::checkins,
            commands::save_checkin,
            commands::trap_alerts,
            commands::save_pickup,
            commands::delete_pickup,
            commands::save_shutoff,
            commands::delete_shutoff,
            commands::save_drill,
            commands::delete_drill,
            commands::log_drill,
            commands::delete_drill_log,
            commands::plan_walk,
            commands::emergency_view,
            commands::start_emergency,
            commands::end_emergency,
            commands::set_rations,
            commands::emergency_state,
            commands::emergency_mode,
            commands::social_map,
            commands::career_search,
            commands::role_book,
            commands::save_career,
            commands::delete_career,
            commands::set_work,
            commands::what_they_bring,
            commands::take_role,
            commands::set_map_position,
            commands::tidy_social_map,
            commands::set_emergency_mode,
            commands::emergency_passed,
            commands::bugout_view,
            commands::product_bugout,
            commands::mark_papers_checked,
            commands::set_product_weight,
            commands::set_grab,
            commands::save_kit,
            commands::weigh_kit,
            commands::delete_kit,
            commands::set_carry,
            commands::set_aside_for_repair,
            commands::fix_repair,
            commands::pack_options,
            commands::pack_kit,
            commands::give_from_stock,
            commands::grab_list,
            commands::sort_grab,
            commands::start_over,
            commands::vehicles,
            commands::save_vehicle,
            commands::add_vehicle,
            commands::towns_in_reach,
            commands::home_zip,
            commands::acknowledgments,
            commands::acknowledge,
            commands::review_acknowledgments,
            commands::find_town,
            commands::zip_place,
            commands::whereabouts,
            commands::set_home_zip,
            commands::set_current_zip,
            commands::locate,
            commands::where_now,
            commands::set_location,
            commands::on_foot,
            commands::towns_in_reach_at,
            commands::na_map,
            commands::place_at,
            commands::postal_near,
            commands::longevity,
            commands::save_longevity,
            commands::longevity_standard,
            commands::longevity_scores,
            commands::community,
            commands::community_create,
            commands::community_update,
            commands::community_card,
            commands::community_save_card,
            commands::community_pair,
            commands::community_set_shares,
            commands::community_set_level,
            commands::community_reconfirm,
            commands::community_close_check,
            commands::community_revoke,
            commands::community_link_person,
            commands::community_send,
            commands::community_receive,
            commands::community_open_package,
            commands::community_save_package,
            commands::community_ledger,
            commands::community_add_aid,
            commands::community_aid_returned,
            commands::community_remove_aid,
            commands::community_save_key,
            commands::community_restore_key,
            commands::set_missing,
            commands::community_set_optout,
            commands::community_places,
            commands::community_set_folder,
            commands::community_swap,
            commands::community_meet,
            commands::community_meet_finish,
            commands::community_aid_arrived,
            commands::community_loans_for,
            commands::community_loans_out,
            commands::community_package_text,
            commands::community_accept_text,
            commands::community_card_in,
            commands::community_requests,
            commands::community_post_request,
            commands::community_close_request,
            commands::community_remove_request,
            commands::community_answer_request,
            commands::community_relay_request,
            commands::community_visit,
            commands::community_visit_draft,
            commands::community_visit_agree,
            commands::community_nearby_start,
            commands::community_nearby_stop,
            commands::table_open,
            commands::table_view,
            commands::table_leave,
            commands::table_tray,
            commands::table_their_side,
            commands::table_put,
            commands::table_take,
            commands::table_divide,
            commands::table_choose,
            commands::table_clear,
            commands::table_answer,
            commands::table_say,
            commands::table_propose,
            commands::table_accept,
            commands::table_counter,
            commands::table_decline,
            commands::table_handed,
            commands::table_seal_plan,
            commands::table_reopen,
            commands::table_seal,
            commands::exchange_received,
            commands::exchange_put_away,
            commands::exchange_lesson_received,
            commands::exchange_dismiss_received,
            commands::table_cancel,
            commands::table_save_draft,
            commands::table_preview,
            commands::table_firearms,
            commands::table_set_firearms,
            commands::exchanges,
            commands::exchange_hand_over,
            commands::exchange_arrived,
            commands::exchange_add_inventory,
            commands::exchange_cancel,
            commands::exchange_notes,
            commands::set_keep_kind,
            commands::evacuation_test,
            commands::bugout_statement,
            commands::bugout_runs,
            commands::bugout_run,
            commands::bugout_run_delete,
            commands::remove_contact,
            commands::set_contact_relation,
            commands::save_resource,
            commands::delete_resource,
            commands::set_availability,
            commands::availability,
            commands::log_help,
            commands::delete_help,
            commands::people_search,
            commands::skill_library,
            commands::skill_families,
            commands::suggest_families,
            commands::reads,
            commands::tag_suggestions,
            commands::strengths,
            commands::library_search,
            commands::library_overview,
            commands::books_status,
            commands::books_progress,
            commands::add_books,
            commands::books_waiting,
            commands::books_waiting_clear,
            commands::copy_books,
            commands::guide,
            commands::guides_for_skill,
            commands::save_guide,
            commands::delete_guide,
            commands::guide_file,
            commands::herb_page,
            commands::safety_gates,
            commands::finds,
            commands::save_find,
            commands::delete_find,
            commands::photo_data,
            commands::add_photo,
            commands::delete_photo,
            commands::practice_logs,
            commands::log_practice,
            commands::sign_off_practice,
            commands::delete_practice,
            commands::export_binder,
            commands::binder_html,
            commands::binder_printed,
            commands::household_systems,
            commands::save_household_system,
            commands::delete_household_system,
            commands::cascades,
            commands::hazard_triggers,
            commands::save_hazard_trigger,
            commands::delete_hazard_trigger,
        ])
        .build(tauri::generate_context!())
        .expect("Adjuvandum failed to start")
        .run(|app, event| {
            // The Table's window closed: leave the table, and the connection closes with it (energy).
            if let tauri::RunEvent::WindowEvent { label, event: tauri::WindowEvent::Destroyed, .. } = &event {
                if label == "table" {
                    app.state::<AppState>().close_table();
                }
            }
            // Session-close backup: runs once, as the app exits.
            if let tauri::RunEvent::Exit = event {
                app.state::<AppState>().shutdown();
            }
        });
}

/// A bundled folder (photos, manuals): installed next to the app, or, when
/// running from the project in development, data/<name> in the project.
/// The photo library or the manuals: bundled with the app, else copied into the data folder
/// (the beta installer leaves the 6 GB of manuals out; they are copied over on a stick:
/// docs/installer-beta.md), else, while developing, the repository's data folder.
fn resource_folder(app: &tauri::App, data: &std::path::Path, name: &str) -> Option<std::path::PathBuf> {
    let installed = app.path().resource_dir().ok().map(|d| d.join(name));
    let copied = Some(data.join(name));
    let dev = cfg!(debug_assertions).then(|| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("data").join(name));
    installed.into_iter().chain(copied).chain(dev).find(|d| d.join("manifest.json").is_file())
}

#[cfg(test)]
mod browser_args_tests {
    /// The main window (tauri.conf.json) and the Table window (BROWSER_ARGS) must use the same
    /// WebView2 settings, or the Table's window fails to open.
    #[test]
    fn every_window_uses_the_same_webview_settings() {
        let conf: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let main = conf["app"]["windows"][0]["additionalBrowserArgs"].as_str().unwrap();
        assert_eq!(main, super::BROWSER_ARGS);
        assert!(main.contains("--disable-background-networking"));
    }
}