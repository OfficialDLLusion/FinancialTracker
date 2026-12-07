// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

use std::path::Path;

use fit_domain::contains_forbidden_dash;
use fit_shell::export_bindings_to;

#[test]
fn export_typescript_bindings() {
    let bindings_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/bindings.ts");
    export_bindings_to(&bindings_path).expect("export tauri-specta TypeScript bindings");
    assert!(bindings_path.exists());
    let contents = std::fs::read_to_string(&bindings_path).expect("read generated bindings.ts");
    assert!(contents.contains("getVaultBootstrapState"));
    assert!(contents.contains("markDueSubscriptionsPaid"));
    assert!(contents.contains("configureSecondaryPin"));
    assert!(contents.contains("removeSecondaryPin"));
    assert!(contents.contains("DashboardBootstrapPayload"));
    assert!(contents.contains("CalendarDate"));
    assert!(contents.contains("BillingCadence"));
    assert!(contents.contains("setAllowScreenCapture"));
    assert!(contents.contains("upsertBackupTarget"));
    assert!(contents.contains("deleteLocalFiles"));
    assert!(contents.contains("inspectBackupFile"));

    for line in contents.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("/**") {
            assert!(
                !contains_forbidden_dash(trimmed),
                "Specta doc comment in bindings.ts contains forbidden dash: {trimmed}"
            );
        }
    }
}
