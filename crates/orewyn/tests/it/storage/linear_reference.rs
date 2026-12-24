//! Files that the tools of Linear's author wrote, one of each layout, load.
//! `tests/storage/fixtures/linear/make.py` wrote them.

use std::path::Path;

use orewyn::protocol::Nbt;
use orewyn::storage::anvil::{LinearRegion, RegionContainer};

#[test]
fn a_file_of_the_reference_tools_loads() {
    let stored = [(0, 0), (1, 0), (0, 1), (17, 9), (31, 31)];
    for version in ["v1", "v3"] {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/storage/fixtures/linear")
            .join(version)
            .join("r.0.0.linear");
        let mut file = LinearRegion::open(&path, false).unwrap();
        assert_eq!(file.chunks().unwrap(), stored, "{version}");
        for (x, z) in stored {
            let nbt = file.read_nbt(x, z).unwrap().unwrap();
            assert_eq!(nbt.get("xPos"), Some(&Nbt::Int(x)), "{version}");
            assert_eq!(nbt.get("zPos"), Some(&Nbt::Int(z)), "{version}");
        }
    }
}
