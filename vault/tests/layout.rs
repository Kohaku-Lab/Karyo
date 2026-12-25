//! What lies in the file, against bytes written out by hand.

use karyo::creature::storage::{Item, Storage};
use karyo_vault::{VaultStorage, TABLE};
use kohakuvault::{KVault, KVaultOptions};

/// The header of KohakuVault for MessagePack.
const HEAD: &[u8] = b"\x89K\x01\x04\0\0\0\0VK";

#[test]
fn a_row_is_one_value_that_kohakuvault_reads() {
    let folder = std::env::temp_dir().join(format!("karyo-vault-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("one").to_string_lossy().into_owned();

    // {"type": "note"}, and one with as many fields as the short form of a map can have.
    let small = b"\x81\xa4type\xa4note";
    let full: Vec<u8> =
        (0..15).fold(vec![0x8f], |all, at| [&all[..], &[0xa1, b'a' + at, at]].concat());
    let storage = VaultStorage::open(&path).unwrap();
    storage
        .write(&[
            Item::Row { no: 1, name: "ann", bytes: small },
            Item::Row { no: 258, name: "", bytes: &full },
            Item::State { name: "ann", key: "mood", bytes: b"\xa4calm" },
        ])
        .unwrap();
    assert!(storage
        .write(&[Item::Row { no: 9, name: "a", bytes: b"\xa4text" }])
        .is_err());
    let mut rows = Vec::new();
    storage
        .rows(0, &mut |no, name, bytes| rows.push((no, name.to_string(), bytes.to_vec())))
        .unwrap();
    assert_eq!(
        rows,
        [
            (1, "ann".into(), small.to_vec()),
            (258, "".into(), full.clone())
        ]
    );
    assert_eq!(storage.state("ann", "mood").unwrap().unwrap(), b"\xa4calm");
    assert_eq!(storage.state("ann", "other").unwrap(), None);
    drop(storage);

    let options = KVaultOptions { page_size: 8192, ..KVaultOptions::default() };
    let file = KVault::open_with(&path, options.with_table(TABLE)).unwrap();
    let get = |key: &[u8]| file.get(key).unwrap().unwrap();
    let signed = [HEAD, b"\x82\xa6writer\xa3ann\xa4type\xa4note"].concat();
    assert_eq!(get(b"r\0\0\0\0\0\0\0\x01"), signed);
    let longer = [HEAD, b"\xde\0\x10\xa6writer\xa0", &full[1..]].concat();
    assert_eq!(get(b"r\0\0\0\0\0\0\x01\x02"), longer);
    assert_eq!(get(b"s\0\0\0\x03annmood"), [HEAD, b"\xa4calm"].concat());
    drop(file);
    let _ = std::fs::remove_dir_all(folder);
}
