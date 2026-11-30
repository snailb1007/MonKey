use monkey_core::device::{
    classify_interface, group_monka_devices, DiscoveredDevice, InterfaceRole, MonkaDeviceSet,
    MONKA_PID, MONKA_VID, PRODUCT_IDENTIFIER,
};
use std::ffi::CString;

fn make_test_device(
    usage_page: u16,
    usage: u16,
    interface_number: i32,
    path_str: &str,
    serial: Option<&str>,
) -> DiscoveredDevice {
    DiscoveredDevice {
        vid: MONKA_VID,
        pid: MONKA_PID,
        manufacturer: Some("Shenzhen HFD Technology Co., Ltd.".to_string()),
        product: Some(PRODUCT_IDENTIFIER.to_string()),
        serial_number: serial.map(|s| s.to_string()),
        path: CString::new(path_str).expect("Valid CString"),
        usage_page,
        usage,
        interface_number,
    }
}

#[test]
fn test_device_info_json_constants_match() {
    assert_eq!(MONKA_VID, 0x05AC, "VID must be 0x05AC (1452) per D-01");
    assert_eq!(MONKA_PID, 0x024F, "PID must be 0x024F (591) per D-01");
    assert_eq!(
        PRODUCT_IDENTIFIER, "RKGK890",
        "Product identifier must match RKGK890 per D-01"
    );
}

#[test]
fn test_classify_interface_a_bulk_pipe() {
    let role = classify_interface(0xFF68, 0x0061, 0);
    assert_eq!(role, Some(InterfaceRole::InterfaceA));

    let dev = make_test_device(0xFF68, 0x0061, 0, "dev_a", None);
    assert_eq!(dev.role(), Some(InterfaceRole::InterfaceA));
}

#[test]
fn test_classify_interface_b_control_pipe_standard() {
    let role = classify_interface(0x000C, 0x0001, 1);
    assert_eq!(role, Some(InterfaceRole::InterfaceB));

    let dev = make_test_device(0x000C, 0x0001, 1, "dev_b", None);
    assert_eq!(dev.role(), Some(InterfaceRole::InterfaceB));
}

#[test]
fn test_classify_interface_b_control_pipe_vendor() {
    let role_vendor_1 = classify_interface(0xFFFF, 0x0001, 1);
    assert_eq!(role_vendor_1, Some(InterfaceRole::InterfaceB));

    let role_vendor_0 = classify_interface(0xFFFF, 0x0000, 1);
    assert_eq!(role_vendor_0, Some(InterfaceRole::InterfaceB));
}

#[test]
fn test_classify_interface_fallback_to_interface_number() {
    // When usage page and usage are 0 (e.g. Linux libusb backend without hidraw)
    assert_eq!(classify_interface(0, 0, 0), Some(InterfaceRole::InterfaceA));
    assert_eq!(classify_interface(0, 0, 1), Some(InterfaceRole::InterfaceB));
    assert_eq!(classify_interface(0, 0, 2), None);
    assert_eq!(classify_interface(0, 0, -1), None);
}

#[test]
fn test_classify_unrelated_hid_interfaces_rejected() {
    // Standard keyboard (Generic Desktop 0x0001 / Keyboard 0x0006)
    assert_eq!(classify_interface(0x0001, 0x0006, 0), None);
    // Mouse (Generic Desktop 0x0001 / Mouse 0x0002)
    assert_eq!(classify_interface(0x0001, 0x0002, 1), None);
    // Unrelated vendor page
    assert_eq!(classify_interface(0xFF00, 0x0001, 0), None);
}

#[test]
fn test_group_devices_deduplicates_macos_multi_usage_records() {
    // macOS hidapi duplicates IOHIDDevice records when multiple usage pairs are present.
    // Interface B typically yields both (0x000C, 0x0001) and (0xFFFF, 0x0001) sharing path DevSrvsID:1002.
    let dev_a = make_test_device(0xFF68, 0x0061, 0, "DevSrvsID:1001", Some("SN-12345"));
    let dev_b_primary = make_test_device(0x000C, 0x0001, 1, "DevSrvsID:1002", Some("SN-12345"));
    let dev_b_vendor = make_test_device(0xFFFF, 0x0001, 1, "DevSrvsID:1002", Some("SN-12345"));
    let unrelated = make_test_device(0x0001, 0x0006, 2, "DevSrvsID:1003", Some("SN-12345"));

    let devices = vec![
        dev_a.clone(),
        dev_b_primary.clone(),
        dev_b_vendor.clone(),
        unrelated,
    ];
    let sets = group_monka_devices(&devices);

    assert_eq!(
        sets.len(),
        1,
        "Multi-record descriptor should group into exactly one device set"
    );
    let set = &sets[0];

    assert!(
        set.is_complete(),
        "Device set should be complete with both Interface A and B"
    );
    assert!(set.has_interface_a());
    assert!(set.has_interface_b());

    let if_a = set.interface_a.as_ref().expect("Interface A present");
    assert_eq!(if_a.path, CString::new("DevSrvsID:1001").unwrap());
    assert_eq!(if_a.usage_page, 0xFF68);

    let if_b = set.interface_b.as_ref().expect("Interface B present");
    assert_eq!(if_b.path, CString::new("DevSrvsID:1002").unwrap());
    assert_eq!(if_b.usage_page, 0x000C);

    assert_eq!(set.observed_usages.len(), 3);
    assert!(set.observed_usages.contains(&(0xFF68, 0x0061)));
    assert!(set.observed_usages.contains(&(0x000C, 0x0001)));
    assert!(set.observed_usages.contains(&(0xFFFF, 0x0001)));
}

#[test]
fn test_group_devices_isolates_multiple_physical_keyboards() {
    let kb1_a = make_test_device(0xFF68, 0x0061, 0, "path_kb1_a", Some("KEYBOARD-A"));
    let kb1_b = make_test_device(0x000C, 0x0001, 1, "path_kb1_b", Some("KEYBOARD-A"));

    let kb2_a = make_test_device(0xFF68, 0x0061, 0, "path_kb2_a", Some("KEYBOARD-B"));
    let kb2_b = make_test_device(0x000C, 0x0001, 1, "path_kb2_b", Some("KEYBOARD-B"));

    let devices = vec![kb1_a, kb2_a, kb1_b, kb2_b];
    let sets = group_monka_devices(&devices);

    assert_eq!(
        sets.len(),
        2,
        "Should create two distinct sets for two distinct serials"
    );

    let set1 = sets
        .iter()
        .find(|s| s.serial_number.as_deref() == Some("KEYBOARD-A"))
        .expect("KB1 found");
    assert!(set1.is_complete());
    assert_eq!(
        set1.interface_a.as_ref().unwrap().path,
        CString::new("path_kb1_a").unwrap()
    );
    assert_eq!(
        set1.interface_b.as_ref().unwrap().path,
        CString::new("path_kb1_b").unwrap()
    );

    let set2 = sets
        .iter()
        .find(|s| s.serial_number.as_deref() == Some("KEYBOARD-B"))
        .expect("KB2 found");
    assert!(set2.is_complete());
    assert_eq!(
        set2.interface_a.as_ref().unwrap().path,
        CString::new("path_kb2_a").unwrap()
    );
    assert_eq!(
        set2.interface_b.as_ref().unwrap().path,
        CString::new("path_kb2_b").unwrap()
    );
}

#[test]
fn test_group_devices_without_serial_numbers() {
    // When no serial number is provided, single set of incomplete interfaces is safely paired
    let dev_a = make_test_device(0xFF68, 0x0061, 0, "dev_no_sn_a", None);
    let dev_b = make_test_device(0x000C, 0x0001, 1, "dev_no_sn_b", None);

    let sets = group_monka_devices(&[dev_a, dev_b]);
    assert_eq!(sets.len(), 1);
    assert!(sets[0].is_complete());
}

#[test]
fn test_group_devices_macos_devsrvsid_proximity() {
    // macOS DevSrvsID proximity correctly groups two separate physical keyboards with no serial numbers
    // KB1: DevSrvsID:4295837800 (A) and DevSrvsID:4295837807 (B) -> delta 7 <= 32
    // KB2: DevSrvsID:4295900000 (A) and DevSrvsID:4295900007 (B) -> delta 7 <= 32
    let kb1_a = make_test_device(0xFF68, 0x0061, 0, "DevSrvsID:4295837800", None);
    let kb1_b = make_test_device(0x000C, 0x0001, 1, "DevSrvsID:4295837807", None);

    let kb2_a = make_test_device(0xFF68, 0x0061, 0, "DevSrvsID:4295900000", None);
    let kb2_b = make_test_device(0x000C, 0x0001, 1, "DevSrvsID:4295900007", None);

    // Interleaved discovery order
    let sets = group_monka_devices(&[kb1_a, kb2_a, kb2_b, kb1_b]);
    assert_eq!(
        sets.len(),
        2,
        "Must group into exactly 2 sets based on DevSrvsID proximity"
    );

    let set1 = sets
        .iter()
        .find(|s| {
            s.interface_a.as_ref().map(|d| d.path.to_str().unwrap()) == Some("DevSrvsID:4295837800")
        })
        .expect("KB1 found");
    assert_eq!(
        set1.interface_b.as_ref().map(|d| d.path.to_str().unwrap()),
        Some("DevSrvsID:4295837807")
    );

    let set2 = sets
        .iter()
        .find(|s| {
            s.interface_a.as_ref().map(|d| d.path.to_str().unwrap()) == Some("DevSrvsID:4295900000")
        })
        .expect("KB2 found");
    assert_eq!(
        set2.interface_b.as_ref().map(|d| d.path.to_str().unwrap()),
        Some("DevSrvsID:4295900007")
    );
}

#[test]
fn test_group_devices_multiple_devices_closest_matching() {
    // Two keyboards with DevSrvsID 1000/1007 and 1010/1017
    let kb1_a = make_test_device(0xFF68, 0x0061, 0, "DevSrvsID:1000", None);
    let kb2_a = make_test_device(0xFF68, 0x0061, 0, "DevSrvsID:1010", None);
    let kb2_b = make_test_device(0x000C, 0x0001, 1, "DevSrvsID:1017", None);
    let kb1_b = make_test_device(0x000C, 0x0001, 1, "DevSrvsID:1007", None);

    // Pass in mixed order: 1000, 1010, 1017, 1007
    let sets = group_monka_devices(&[kb1_a, kb2_a, kb2_b, kb1_b]);
    assert_eq!(sets.len(), 2);

    let set1 = sets
        .iter()
        .find(|s| {
            s.interface_a.as_ref().map(|d| d.path.to_str().unwrap()) == Some("DevSrvsID:1000")
        })
        .expect("KB1 found");
    assert_eq!(
        set1.interface_b.as_ref().map(|d| d.path.to_str().unwrap()),
        Some("DevSrvsID:1007")
    );

    let set2 = sets
        .iter()
        .find(|s| {
            s.interface_a.as_ref().map(|d| d.path.to_str().unwrap()) == Some("DevSrvsID:1010")
        })
        .expect("KB2 found");
    assert_eq!(
        set2.interface_b.as_ref().map(|d| d.path.to_str().unwrap()),
        Some("DevSrvsID:1017")
    );
}

#[test]
fn test_group_devices_ambiguous_devices_without_keys_do_not_cross_pair() {
    // When multiple unkeyed devices have non-proximity paths, they must not be cross-paired
    let kb1_a = make_test_device(0xFF68, 0x0061, 0, "mock_path_1_a", None);
    let kb2_a = make_test_device(0xFF68, 0x0061, 0, "mock_path_2_a", None);
    let kb1_b = make_test_device(0x000C, 0x0001, 1, "mock_path_1_b", None);
    let kb2_b = make_test_device(0x000C, 0x0001, 1, "mock_path_2_b", None);

    let sets = group_monka_devices(&[kb1_a, kb2_a, kb2_b, kb1_b]);
    // Since ambiguous, no cross-pairing occurs: none of the sets should pair mock_path_1_a with mock_path_2_b
    for s in &sets {
        if s.interface_a.as_ref().map(|d| d.path.to_str().unwrap()) == Some("mock_path_1_a") {
            assert_ne!(
                s.interface_b.as_ref().map(|d| d.path.to_str().unwrap()),
                Some("mock_path_2_b")
            );
        }
    }
}

// --- GH #19: Win32 HID reports one top-level collection per HID interface. Paths look like
// `\\?\hid#vid_05ac&pid_024f&mi_04#7&1f2e3d4c&0&0000#{4d1e55b2-...}` and carry no serial.
const WIN_GUID: &str = "{4d1e55b2-f16f-11cf-88cb-001111000030}";

fn win_path(mi: u8, instance: &str) -> String {
    format!(r"\\?\hid#vid_05ac&pid_024f&mi_{mi:02}#{instance}{WIN_GUID}")
}

#[test]
fn test_group_devices_windows_multi_collection_groups_into_one_complete_set() {
    // Win32 HID enumerates the composite keyboard as separate top-level collections and
    // Interface B may arrive as BOTH a consumer (0x000C/0x0001) and a vendor (0xFFFF/0x0001)
    // collection, while Interface A arrives last. Without a Windows physical-device key the
    // two unkeyed B records make grouping "ambiguous" and Interface B is orphaned (GH #19).
    let keyboard = make_test_device(0x0001, 0x0006, 0, &win_path(0, "7&1f2e3d4c&0&0000"), None);
    let consumer_b = make_test_device(0x000C, 0x0001, 1, &win_path(1, "7&1f2e3d4c&0&0000"), None);
    let mouse = make_test_device(0x0001, 0x0002, 2, &win_path(2, "7&1f2e3d4c&0&0000"), None);
    let vendor_b = make_test_device(0xFFFF, 0x0001, 3, &win_path(3, "7&1f2e3d4c&0&0000"), None);
    let bulk_a = make_test_device(0xFF68, 0x0061, 4, &win_path(4, "7&1f2e3d4c&0&0000"), None);

    let sets = group_monka_devices(&[keyboard, consumer_b, mouse, vendor_b, bulk_a]);

    assert_eq!(
        sets.len(),
        1,
        "All mi_XX collections of one physical keyboard must group into exactly one set"
    );
    let set = &sets[0];
    assert!(
        set.is_complete(),
        "Windows set must hold Interface A and Interface B (GH #19)"
    );
    assert_eq!(
        set.interface_a
            .as_ref()
            .expect("Interface A present")
            .usage_page,
        0xFF68
    );
    let if_b = set.interface_b.as_ref().expect("Interface B present");
    assert!(
        if_b.usage_page == 0x000C || if_b.usage_page == 0xFFFF,
        "Interface B must be a consumer or vendor collection, saw 0x{:04X}",
        if_b.usage_page
    );
    assert!(set.observed_usages.contains(&(0xFF68, 0x0061)));
    assert!(set.observed_usages.contains(&(0x000C, 0x0001)));
    assert!(
        set.observed_usages.contains(&(0xFFFF, 0x0001)),
        "Alternate Interface B collection must be retained in observed usages"
    );
}

#[test]
fn test_group_devices_windows_serialless_keyboards_keep_interface_b_grouped() {
    // Two physical keyboards of the same model, no serials, interleaved enumeration order.
    // Grouping must never leave a physical keyboard with Interface A but a sibling collection
    // carrying Interface B, and must never fold one keyboard's collections into the other's.
    let kb1_a = make_test_device(0xFF68, 0x0061, 4, &win_path(4, "7&aaaa1111&0&0000"), None);
    let kb2_a = make_test_device(0xFF68, 0x0061, 4, &win_path(4, "7&bbbb2222&0&0000"), None);
    let kb1_b = make_test_device(0x000C, 0x0001, 1, &win_path(1, "7&aaaa1111&0&0000"), None);
    let kb2_b = make_test_device(0x000C, 0x0001, 1, &win_path(1, "7&bbbb2222&0&0000"), None);

    let sets = group_monka_devices(&[kb1_a, kb2_a, kb2_b, kb1_b]);

    assert_eq!(
        sets.len(),
        2,
        "Two serialless physical keyboards must stay two sets — a complete set is never folded \
         into a same-key sibling (GH #19 follow-up)"
    );
    for set in &sets {
        assert!(
            set.is_complete(),
            "No Windows set may hold Interface A without Interface B (GH #19)"
        );
    }
}

#[test]
fn test_group_devices_windows_distinct_serials_stay_isolated() {
    // Win32 paths plus distinct serials: the serial keeps precedence as physical-device key, so
    // each keyboard's A/B collections pair with their own device and both sets are retained.
    let kb1_a = make_test_device(
        0xFF68,
        0x0061,
        4,
        &win_path(4, "7&aaaa1111&0&0000"),
        Some("SN-AAAA"),
    );
    let kb2_a = make_test_device(
        0xFF68,
        0x0061,
        4,
        &win_path(4, "7&bbbb2222&0&0000"),
        Some("SN-BBBB"),
    );
    let kb1_b = make_test_device(
        0x000C,
        0x0001,
        1,
        &win_path(1, "7&aaaa1111&0&0000"),
        Some("SN-AAAA"),
    );
    let kb2_b = make_test_device(
        0x000C,
        0x0001,
        1,
        &win_path(1, "7&bbbb2222&0&0000"),
        Some("SN-BBBB"),
    );

    let sets = group_monka_devices(&[kb1_a, kb2_a, kb2_b, kb1_b]);

    assert_eq!(
        sets.len(),
        2,
        "Distinct-serial keyboards must stay isolated"
    );
    assert!(sets.iter().all(MonkaDeviceSet::is_complete));
    let paired: Vec<(Option<String>, Option<String>)> = sets
        .iter()
        .map(|s| {
            (
                s.interface_a.as_ref().and_then(|d| d.serial_number.clone()),
                s.interface_b.as_ref().and_then(|d| d.serial_number.clone()),
            )
        })
        .collect();
    assert!(
        paired
            .iter()
            .all(|(a, b)| a.is_some() && a.as_ref() == b.as_ref()),
        "Each set must pair Interface A and B of the same keyboard, saw {paired:?}"
    );
}

#[test]
fn test_group_devices_two_keyboards_same_serial_stay_isolated() {
    // macOS/Linux regression guard: when two physical keyboards report the SAME non-empty serial,
    // grouping produced two complete sets. Folding duplicate collections must never absorb a
    // COMPLETE sibling, otherwise the second keyboard silently disappears from discovery.
    let kb1_a = make_test_device(0xFF68, 0x0061, 0, "DevSrvsID:2000", Some("SN-SHARED"));
    let kb2_a = make_test_device(0xFF68, 0x0061, 0, "DevSrvsID:3000", Some("SN-SHARED"));
    let kb1_b = make_test_device(0x000C, 0x0001, 1, "DevSrvsID:2007", Some("SN-SHARED"));
    let kb2_b = make_test_device(0x000C, 0x0001, 1, "DevSrvsID:3007", Some("SN-SHARED"));

    let sets = group_monka_devices(&[kb1_a, kb1_b, kb2_a, kb2_b]);

    assert_eq!(
        sets.len(),
        2,
        "Two physical keyboards sharing a serial must stay two sets"
    );
    assert!(sets.iter().all(MonkaDeviceSet::is_complete));
    let paired: Vec<(Option<String>, Option<String>)> = sets
        .iter()
        .map(|s| {
            (
                s.interface_a
                    .as_ref()
                    .map(|d| d.path.to_string_lossy().into_owned()),
                s.interface_b
                    .as_ref()
                    .map(|d| d.path.to_string_lossy().into_owned()),
            )
        })
        .collect();
    assert!(
        paired.iter().all(|(a, b)| matches!(
            (a.as_deref(), b.as_deref()),
            (Some("DevSrvsID:2000"), Some("DevSrvsID:2007"))
                | (Some("DevSrvsID:3000"), Some("DevSrvsID:3007"))
        )),
        "Sets must keep their own interface pairing, saw {paired:?}"
    );
}

#[test]
fn test_diagnose_selection_merges_interface_b_from_sibling_set() {
    use monkey_core::device::select_diagnostic_set;

    // Defensive: even if grouping yields sibling sets for one physical device, diagnostics
    // must not report Interface B missing while a sibling set holds a B record.
    let mut a_only = MonkaDeviceSet::new(MONKA_VID, MONKA_PID);
    a_only.interface_a = Some(make_test_device(
        0xFF68,
        0x0061,
        4,
        &win_path(4, "7&1f2e3d4c&0&0000"),
        None,
    ));

    let mut b_only = MonkaDeviceSet::new(MONKA_VID, MONKA_PID);
    b_only.interface_b = Some(make_test_device(
        0x000C,
        0x0001,
        1,
        &win_path(1, "7&1f2e3d4c&0&0000"),
        None,
    ));

    let selected = select_diagnostic_set(&[a_only, b_only]).expect("a set is selected");
    assert!(selected.has_interface_a(), "Interface A must be reported");
    assert!(
        selected.has_interface_b(),
        "Interface B must not be reported missing while a same-device sibling holds it"
    );
    assert!(selected.is_complete());
}

#[test]
fn test_diagnose_selection_prefers_complete_set() {
    use monkey_core::device::select_diagnostic_set;

    let mut complete = MonkaDeviceSet::new(MONKA_VID, MONKA_PID);
    complete.interface_a = Some(make_test_device(
        0xFF68,
        0x0061,
        4,
        &win_path(4, "7&aaaa1111&0&0000"),
        None,
    ));
    complete.interface_b = Some(make_test_device(
        0x000C,
        0x0001,
        1,
        &win_path(1, "7&aaaa1111&0&0000"),
        None,
    ));

    let mut a_only = MonkaDeviceSet::new(MONKA_VID, MONKA_PID);
    a_only.interface_a = Some(make_test_device(
        0xFF68,
        0x0061,
        4,
        &win_path(4, "7&bbbb2222&0&0000"),
        None,
    ));

    let selected = select_diagnostic_set(&[a_only, complete]).expect("a set is selected");
    assert!(selected.is_complete(), "Complete set must win selection");
    assert_eq!(
        selected.interface_b.as_ref().unwrap().path,
        CString::new(win_path(1, "7&aaaa1111&0&0000")).unwrap(),
        "Selection must not cross-pair a different physical keyboard"
    );
}

#[test]
fn test_diagnose_selection_does_not_cross_pair_unkeyed_sets() {
    use monkey_core::device::select_diagnostic_set;

    // macOS/Linux-style unkeyed records for two different keyboards (distinct DevSrvsID away
    // from each other) must never be merged into a synthetic complete set.
    let mut a_only = MonkaDeviceSet::new(MONKA_VID, MONKA_PID);
    a_only.interface_a = Some(make_test_device(0xFF68, 0x0061, 0, "DevSrvsID:1000", None));

    let mut b_only = MonkaDeviceSet::new(MONKA_VID, MONKA_PID);
    b_only.interface_b = Some(make_test_device(0x000C, 0x0001, 1, "DevSrvsID:9000", None));

    let selected = select_diagnostic_set(&[a_only, b_only]).expect("a set is selected");
    assert!(
        !selected.is_complete(),
        "Unkeyed sets without a shared physical key must not be merged"
    );
}

#[test]
fn test_isp_bootloader_pid_detection_and_rejection() {
    use monkey_core::device::{is_isp_bootloader, open_device_path, ISP_BOOTLOADER_PID, MONKA_VID};

    assert!(is_isp_bootloader(MONKA_VID, ISP_BOOTLOADER_PID));
    assert!(is_isp_bootloader(0x1234, ISP_BOOTLOADER_PID));
    assert!(!is_isp_bootloader(MONKA_VID, 0x024F));

    let mut dev = make_test_device(0xFF68, 0x0061, 0, "mock_path_isp", None);
    dev.pid = ISP_BOOTLOADER_PID;

    // Fake API call or verify open_device_path directly rejects ISP bootloader
    if let Ok(api) = monkey_core::device::init_hidapi() {
        let err = open_device_path(&api, &dev).unwrap_err();
        assert!(matches!(
            err,
            monkey_core::error::TransportError::ProtocolViolation(_)
        ));
    }
}
