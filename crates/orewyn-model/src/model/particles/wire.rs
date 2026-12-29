//! The wire form of a batch.

use super::{
    MAX_DOTS, MAX_STYLES, ParticleBatch, ParticleData, ParticleDot, ParticleStyle, VibrationTarget,
};
use crate::model::item::ItemStack;

/// Reads the one item of a particle, packed as a plugin's items are.
pub type ReadItem<'a> = &'a dyn Fn(&[u8]) -> Result<ItemStack, String>;

/// The longest particle name.
const MAX_NAME: usize = 64;

/// Reads fixed-size values from the front of the bytes.
struct Reader<'a>(&'a [u8], ReadItem<'a>);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let (head, rest) = self
            .0
            .split_at_checked(n)
            .ok_or("the particle batch is cut short")?;
        self.0 = rest;
        Ok(head)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], String> {
        let mut out = [0; N];
        out.copy_from_slice(self.take(N)?);
        Ok(out)
    }

    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.array::<1>()?[0])
    }

    fn u16(&mut self) -> Result<u16, String> {
        Ok(u16::from_le_bytes(self.array()?))
    }

    fn ticks(&mut self) -> Result<u32, String> {
        Ok(self.u32()?.min(i32::MAX.unsigned_abs()))
    }

    fn vibration(&mut self, to: VibrationTarget) -> Result<ParticleData, String> {
        Ok(ParticleData::Vibration {
            to,
            ticks: self.ticks()?,
        })
    }

    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.array()?))
    }

    fn i32(&mut self) -> Result<i32, String> {
        Ok(i32::from_le_bytes(self.array()?))
    }

    fn f32(&mut self) -> Result<f32, String> {
        let v = f32::from_le_bytes(self.array()?);
        finite(v.is_finite())?;
        Ok(v)
    }

    fn f64(&mut self) -> Result<f64, String> {
        let v = f64::from_le_bytes(self.array()?);
        finite(v.is_finite())?;
        Ok(v)
    }

    fn offset(&mut self, origin: [f64; 3]) -> Result<[f64; 3], String> {
        let [x, y, z] = origin;
        Ok([
            x + f64::from(self.f32()?),
            y + f64::from(self.f32()?),
            z + f64::from(self.f32()?),
        ])
    }

    /// A dust size: the client refuses others and drops the connection.
    fn scale(&mut self) -> Result<f32, String> {
        let v = self.f32()?;
        if (0.01..=4.0).contains(&v) {
            Ok(v)
        } else {
            Err(format!("a dust size is from 0.01 to 4, not {v}"))
        }
    }

    fn data(&mut self, origin: [f64; 3]) -> Result<ParticleData, String> {
        Ok(match self.u8()? {
            0 => ParticleData::None,
            1 => ParticleData::Dust {
                color: self.u32()?,
                scale: self.scale()?,
            },
            2 => ParticleData::Transition {
                from: self.u32()?,
                to: self.u32()?,
                scale: self.scale()?,
            },
            3 => ParticleData::Tint(self.u32()?),
            4 => ParticleData::Spell {
                color: self.u32()?,
                power: self.f32()?,
            },
            5 => ParticleData::Block(self.u32()?),
            6 => ParticleData::Amount(self.f32()?),
            7 => ParticleData::Delay(self.u32()?.min(i32::MAX.unsigned_abs())),
            8 => ParticleData::Trail {
                target: self.offset(origin)?,
                color: self.u32()?,
                // The client refuses a life of no ticks.
                ticks: self.u32()?.clamp(1, i32::MAX.unsigned_abs()),
            },
            9 => {
                let len = usize::from(self.u16()?);
                let item = (self.1)(self.take(len)?)?;
                ParticleData::Item(Box::new(item))
            }
            10 => {
                let block = [self.i32()?, self.i32()?, self.i32()?];
                self.vibration(VibrationTarget::Block(block))?
            }
            11 => {
                let uuid = u128::from_be_bytes(self.array()?);
                let y_offset = self.f32()?;
                self.vibration(VibrationTarget::Uuid { uuid, y_offset })?
            }
            tag => return Err(format!("no particle option {tag}")),
        })
    }

    fn style(&mut self, origin: [f64; 3]) -> Result<ParticleStyle, String> {
        let len = usize::from(self.u8()?);
        if len > MAX_NAME {
            return Err(format!("a particle name has at most {MAX_NAME} bytes"));
        }
        let name = std::str::from_utf8(self.take(len)?)
            .map_err(|_| "a particle name is not UTF-8".to_owned())?;
        let name = name.strip_prefix("minecraft:").unwrap_or(name).to_owned();
        let force = self.u8()? != 0;
        let data = self.data(origin)?;
        Ok(ParticleStyle { name, data, force })
    }
}

fn finite(ok: bool) -> Result<(), String> {
    ok.then_some(())
        .ok_or_else(|| "a particle number is not finite".to_owned())
}

impl ParticleBatch {
    /// Reads the wire form: the origin (three `f64`), the number of styles
    /// and the styles, then each dot: its style (a byte), its offset from the
    /// origin and its motion (three `f32` each). Numbers are little-endian.
    ///
    /// # Errors
    ///
    /// When the bytes are cut short, a limit is passed, a number is not
    /// finite or a dot names a style that is not there.
    pub fn from_wire(bytes: &[u8], items: ReadItem<'_>) -> Result<Self, String> {
        Self::read(bytes, items).map(|(_, batch)| batch)
    }

    /// The origin and the kind of a batch that has one kind and no particle.
    ///
    /// # Errors
    ///
    /// As [`Self::from_wire`], and when there is not exactly one kind or there
    /// is a particle.
    pub fn kind_from_wire(
        bytes: &[u8],
        items: ReadItem<'_>,
    ) -> Result<([f64; 3], Vec<ParticleStyle>), String> {
        let (origin, batch) = Self::read(bytes, items)?;
        if batch.styles.len() != 1 || !batch.dots.is_empty() {
            return Err("a burst has one kind of particle and no dots".to_owned());
        }
        Ok((origin, batch.styles))
    }

    fn read(bytes: &[u8], items: ReadItem<'_>) -> Result<([f64; 3], Self), String> {
        let mut r = Reader(bytes, items);
        let origin = [r.f64()?, r.f64()?, r.f64()?];
        let count = usize::from(r.u8()?);
        if count > MAX_STYLES {
            return Err(format!("at most {MAX_STYLES} kinds of particle a batch"));
        }
        let styles = (0..count)
            .map(|_| r.style(origin))
            .collect::<Result<Vec<_>, _>>()?;
        let mut dots = Vec::new();
        while !r.0.is_empty() {
            if dots.len() == MAX_DOTS {
                return Err(format!("at most {MAX_DOTS} particles a batch"));
            }
            let style = r.u8()?;
            if usize::from(style) >= styles.len() {
                return Err(format!("no particle style {style}"));
            }
            let position = r.offset(origin)?;
            let motion = [r.f32()?, r.f32()?, r.f32()?];
            dots.push(ParticleDot {
                style,
                position,
                motion,
            });
        }
        Ok((origin, Self { styles, dots }))
    }
}
