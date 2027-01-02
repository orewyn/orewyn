//! The mobs of a vanilla world show their colours, variants and names, and those without
//! gravity stay up, when they load and after they were saved again.

use orewyn::instance::Instance;
use orewyn::protocol::VarInt;
use orewyn::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::{Other, TestClient};
use orewyn::wire::{Nbt, NbtCompound};
use uuid::Uuid;

use crate::common::building::joined;
use crate::common::scene;
use crate::saved_entities::{appeared, comes_back, config, create, doubles, seen, uuid_tag, write};

const SHEEP: Uuid = Uuid::from_u128(0x1123_0001);
const COW: Uuid = Uuid::from_u128(0x1123_0002);
const PIG: Uuid = Uuid::from_u128(0x1123_0003);

/// A mob as vanilla writes it.
fn mob(kind: &str, uuid: Uuid, x: f64) -> NbtCompound {
    NbtCompound::new()
        .with("id", Nbt::String(format!("minecraft:{kind}")))
        .with("UUID", uuid_tag(uuid))
        .with("Pos", doubles([x, 63.0, 5.5]))
        .with("PersistenceRequired", Nbt::Byte(1))
}

/// What the client was told of the data of the entity `id`.
pub fn described(of: &[Other], id: i32) -> Vec<(u8, EntityDataValue)> {
    of.iter()
        .filter_map(|o| match o {
            Other::Described { id: of, values } if *of == id => Some(values.clone()),
            _ => None,
        })
        .flatten()
        .collect()
}

async fn check(instance: &Instance, client: &mut TestClient) {
    let mut got = comes_back(instance, client, "Ann").await;
    // A busy machine sends the chunks late.
    for _ in 0..10 {
        if [SHEEP, COW].iter().all(|&m| appeared(&got, m).is_some()) {
            break;
        }
        got.extend(seen(client).await);
    }
    let sheep = appeared(&got, SHEEP).expect("the sheep loads").0;
    let cow = appeared(&got, COW).expect("the cow loads").0;
    // Red is 14, and 0x10 is shorn.
    let coat = (18, EntityDataValue::Byte { value: 0x1e });
    assert!(described(&got, sheep).contains(&coat), "{got:?}");
    let cow = described(&got, cow);
    let cold = EntityDataValue::CowVariant { value: VarInt(0) };
    assert!(cow.contains(&(18, cold)), "{cow:?}");
    let named = |v: &(u8, EntityDataValue)| {
        matches!(v, (2, EntityDataValue::OptionalComponent { value: Some(name) })
            if format!("{name:?}").contains("Bella"))
    };
    assert!(cow.iter().any(named), "{cow:?}");
}

#[tokio::test]
async fn a_client_sees_the_colour_variant_and_name_of_a_saved_mob() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    let config = config(&path);
    create(&config).await;

    let sheep = mob("sheep", SHEEP, 4.5)
        .with("Color", Nbt::Byte(14))
        .with("Sheared", Nbt::Byte(1));
    let cow = mob("cow", COW, 6.5)
        .with("variant", Nbt::String("minecraft:cold".into()))
        .with("CustomName", Nbt::String("Bella".into()));
    write(&path, &[sheep, cow]);

    // The second start reads what the first one saved.
    for _ in 0..2 {
        let instance = scene::start(&config, "stone").await;
        let mut ann = joined(&instance, "Ann").await;
        check(&instance, &mut ann).await;
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_saved_mob_without_gravity_keeps_its_height() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    let config = config(&path);
    create(&config).await;

    let pig = mob("pig", PIG, 4.5)
        .with("Pos", doubles([4.5, 66.0, 5.5]))
        .with("NoGravity", Nbt::Byte(1));
    write(&path, &[pig]);

    // The second start reads what the first one saved.
    for _ in 0..2 {
        let instance = scene::start(&config, "stone").await;
        let mut ann = joined(&instance, "Ann").await;
        seen(&mut ann).await;
        // By now a mob that falls has landed, and leaving saves where it is.
        let got = comes_back(&instance, &mut ann, "Ann").await;
        let (id, _, (_, y, _)) = appeared(&got, PIG).expect("the pig loads");
        assert!((y - 66.0).abs() < 0.01, "the pig is at {y}");
        let floats = (5, EntityDataValue::Boolean { value: true });
        assert!(described(&got, id).contains(&floats), "{got:?}");
        instance.shutdown().await;
    }
}
