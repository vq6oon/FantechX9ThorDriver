use crate::config::{Button, Config, Effect, Wheel, dpi_index};
use rusb::{Context, DeviceHandle, Error, UsbContext};
use std::{sync::OnceLock, time::Duration};

pub const VENDOR: u16 = 0x18f8;
pub const PRODUCT: u16 = 0x0fc0;
const INTERFACE: u8 = 1;
const DPI_CODES: [u8; 12] = [1, 2, 3, 4, 5, 6, 7, 9, 11, 13, 14, 15];

fn button_code(button: Button) -> u8 {
    match button {
        Button::Left => 1,
        Button::Middle => 2,
        Button::Right => 3,
        Button::Backward => 4,
        Button::Forward => 5,
    }
}

fn mask(values: &[bool]) -> u8 {
    values
        .iter()
        .enumerate()
        .fold(0, |bits, (i, value)| bits | ((*value as u8) << i))
}

pub fn reports(cfg: &Config) -> [[u8; 8]; 19] {
    let mut data = [[0; 8]; 19];
    let enabled = mask(&cfg.profiles.map(|p| p.enabled));
    for (i, p) in cfg.profiles.iter().enumerate() {
        let dpi = DPI_CODES[dpi_index(p.dpi)] << 4 | (8 + i as u8);
        data[i] = [7, 0x09, 0x40 + cfg.active as u8, dpi, enabled, 0, 0, 0];
        // The LED format uses inverted four-bit channels and an even profile ID.
        let [r, g, b] = p.color.map(|c| (255 - c) >> 4);
        data[i + 6] = [7, 0x14, (i as u8) << 5 | g, r << 4 | b, enabled, 0, 0, 0];
    }
    let effect = match cfg.effect {
        Effect::Fixed => 0x86 - cfg.speed,
        Effect::Cyclic => 0x96 - cfg.speed,
        Effect::Static => 0x86,
        Effect::Off => 0x87,
    };
    data[12] = [7, 0x13, mask(&cfg.colors), effect, 0, 0, 0, 0];
    data[13] = [7, 0x11, u8::from(cfg.wheel == Wheel::Volume), 0, 0, 0, 0, 0];
    for (i, &source) in Button::ALL.iter().enumerate() {
        data[14 + i] = [
            7,
            0x10,
            button_code(source),
            button_code(cfg.buttons[i]),
            0,
            0,
            0,
            0,
        ];
    }
    data
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status {
    Connected,
    Denied,
    Disconnected,
}

fn open() -> rusb::Result<DeviceHandle<Context>> {
    // The global rusb context panics if libusb cannot start. Cache only a
    // successful initialization so the next device poll can retry offline.
    static USB: OnceLock<Context> = OnceLock::new();
    let context = match USB.get() {
        Some(context) => context,
        None => {
            let context = Context::new()?;
            USB.get_or_init(|| context)
        }
    };
    for dev in context.devices()?.iter() {
        if let Ok(desc) = dev.device_descriptor()
            && (desc.vendor_id(), desc.product_id()) == (VENDOR, PRODUCT)
        {
            return dev.open();
        }
    }
    Err(Error::NoDevice)
}

pub fn probe() -> Status {
    match open().and_then(|h| h.kernel_driver_active(INTERFACE)) {
        Ok(_) => Status::Connected,
        Err(Error::Access | Error::Busy) => Status::Denied,
        Err(_) => Status::Disconnected,
    }
}

pub fn apply(cfg: &Config) -> rusb::Result<()> {
    let handle = open()?;
    // libusb detaches on claim and restores the kernel driver on release.
    handle.set_auto_detach_kernel_driver(true)?;
    handle.claim_interface(INTERFACE)?;
    let result = reports(cfg).iter().try_for_each(|data| {
        let bytes = handle.write_control(
            0x21,
            0x09,
            0x0307,
            INTERFACE.into(),
            data,
            Duration::from_secs(1),
        )?;
        if bytes == data.len() {
            Ok(())
        } else {
            Err(Error::Io)
        }
    });
    result.and(handle.release_interface(INTERFACE))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn report_order_and_masks() {
        let mut cfg = Config::default();
        cfg.profiles[1].enabled = false;
        cfg.colors[6] = false;
        cfg.buttons[3] = Button::Backward;
        let r = reports(&cfg);
        assert_eq!(r[0], [7, 9, 0x42, 0x18, 61, 0, 0, 0]);
        assert_eq!(r[5], [7, 9, 0x42, 0xed, 61, 0, 0, 0]);
        assert_eq!(r[6], [7, 0x14, 0, 15, 61, 0, 0, 0]);
        assert_eq!(r[11], [7, 0x14, 0xa0, 0xf0, 61, 0, 0, 0]);
        assert_eq!(r[12], [7, 0x13, 63, 0x95, 0, 0, 0, 0]);
        assert_eq!(r[13], [7, 0x11, 0, 0, 0, 0, 0, 0]);
        assert_eq!(r[17], [7, 0x10, 5, 4, 0, 0, 0, 0]);
    }
}
