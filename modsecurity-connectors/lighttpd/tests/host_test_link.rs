// SPDX-License-Identifier: Apache-2.0
//! Standalone std-only checks for the opt-in genuine-host link argument parser.
#![forbid(unsafe_code)]

#[path = "../build-support/host-test-link.rs"]
mod host_test_link;

const _: fn() = host_test_link::emit;

#[cfg(test)]
mod tests {
    use super::host_test_link::{HOST_OBJECT_NAMES, parse_args};

    fn valid() -> Vec<String> {
        let mut args = vec![
            "-Wl,--as-needed".to_owned(),
            "-Wl,-export-dynamic".to_owned(),
            "-Wl,--undefined=msconnector_lighttpd_register_body_failure_owner".to_owned(),
        ];
        args.extend(
            HOST_OBJECT_NAMES
                .iter()
                .map(|name| format!("/synthetic/host/{name}")),
        );
        args.push("/synthetic/archive/liblighttpd_rust_host_abi_aggregate.a".to_owned());
        args.extend(["-L/usr/lib/x86_64-linux-gnu", "-lpcre2-8", "-ldl"].map(str::to_owned));
        args
    }
    fn encode(args: &[String]) -> Vec<u8> {
        let mut bytes = Vec::new();
        for value in args {
            bytes.extend_from_slice(value.as_bytes());
            bytes.push(0);
        }
        bytes
    }
    #[test]
    fn accepted_sequence_preserves_all_args_and_ordinary_archive_order() {
        let args = valid();
        assert_eq!(parse_args(&encode(&args)).unwrap(), args);
    }
    #[test]
    fn missing_terminal_nul_is_rejected() {
        let mut bytes = encode(&valid());
        bytes.pop();
        assert!(parse_args(&bytes).is_err());
        assert!(parse_args(&[]).is_err());
    }
    #[test]
    fn empty_entry_is_rejected() {
        let mut bytes = encode(&valid());
        bytes.push(0);
        assert!(parse_args(&bytes).is_err());
    }
    #[test]
    fn invalid_utf8_is_rejected() {
        let mut bytes = encode(&valid());
        bytes[0] = 0xff;
        assert!(parse_args(&bytes).is_err());
    }
    #[test]
    fn line_break_entries_are_rejected() {
        let mut args = valid();
        args[0].push('\n');
        assert!(parse_args(&encode(&args)).is_err());
        args[0] = "-Wl,--as-needed\r".to_owned();
        assert!(parse_args(&encode(&args)).is_err());
    }
    #[test]
    fn absent_duplicate_and_foreign_host_objects_are_rejected() {
        let mut args = valid();
        args.remove(3);
        assert!(parse_args(&encode(&args)).is_err());
        args = valid();
        args[4] = args[3].clone();
        assert!(parse_args(&encode(&args)).is_err());
        args = valid();
        args[3] = "/synthetic/host/mod_proxy.c.o".to_owned();
        assert!(parse_args(&encode(&args)).is_err());
    }
    #[test]
    fn relative_paths_and_extra_archive_are_rejected() {
        let mut args = valid();
        args[3] = "server.c.o".to_owned();
        assert!(parse_args(&encode(&args)).is_err());
        args = valid();
        args.push("/synthetic/extra.a".to_owned());
        assert!(parse_args(&encode(&args)).is_err());
    }
    #[test]
    fn whole_archive_and_unresolved_or_duplicate_suppression_are_rejected() {
        for flag in [
            "-Wl,--whole-archive",
            "-Wl,--allow-multiple-definition",
            "-Wl,--unresolved-symbols=ignore-all",
            "-Wl,-z,muldefs",
        ] {
            let mut args = valid();
            args.insert(0, flag.to_owned());
            assert!(parse_args(&encode(&args)).is_err());
        }
    }
    #[test]
    fn foreign_retention_name_or_missing_original_flags_is_rejected() {
        let mut args = valid();
        args[2] = "-Wl,--undefined=main".to_owned();
        assert!(parse_args(&encode(&args)).is_err());
        args = valid();
        args.remove(1);
        assert!(parse_args(&encode(&args)).is_err());
    }

    #[test]
    fn indexed_runner_object_names_are_accepted_without_rewriting_args() {
        let mut args = valid();
        for (position, name) in HOST_OBJECT_NAMES.iter().enumerate() {
            // Generated configparser is the runner's last TU, not host link slot 11.
            let index = if *name == "configparser.c.o" {
                57
            } else {
                position
            };
            args[3 + position] = format!("/synthetic/runner/{index:02}-{name}");
        }
        assert_eq!(parse_args(&encode(&args)).unwrap(), args);
        args[4] = "/synthetic/runner/response.c.o".to_owned();
        assert_eq!(parse_args(&encode(&args)).unwrap(), args);
    }

    #[test]
    fn malformed_index_prefixes_and_mismatched_names_are_rejected() {
        for name in [
            "0-server.c.o",
            "000-server.c.o",
            "a0-server.c.o",
            "0a-server.c.o",
            "00_server.c.o",
            "00--server.c.o",
            "０0-server.c.o",
            "0٠-server.c.o",
            "00-response.c.o",
            "00-mod_proxy.c.o",
            "00-server.c.o.extra",
        ] {
            let mut args = valid();
            args[3] = format!("/synthetic/runner/{name}");
            assert!(parse_args(&encode(&args)).is_err(), "accepted {name}");
        }
        // Only host object operands gain the index form; the archive stays exact.
        let mut args = valid();
        args[3 + HOST_OBJECT_NAMES.len()] =
            "/synthetic/archive/00-liblighttpd_rust_host_abi_aggregate.a".to_owned();
        assert!(parse_args(&encode(&args)).is_err());
    }
}
