use std::{fs::OpenOptions, io::ErrorKind, sync::mpsc, thread};

use anyhow::{Context, Result, bail};
use hidapi::HidApi;
use steeloxide::{Mouse, MouseDevice};
use taut::{Waker, Window};

const VENDOR: u16 = 0x1038;
const PID_ORIGINAL: u16 = 0x1824; // not supported by steeloxide 0.1
const PID_NEW_FW: u16 = 0x184c; // supported by steeloxide
const INTERFACE: i32 = 3;
const RATES: [u16; 4] = [125, 250, 500, 1000];

const UDEV_CMD: &str = r#"printf '%s\n' 'KERNEL=="hidraw*", SUBSYSTEM=="hidraw", ATTRS{idVendor}=="1038", ATTRS{idProduct}=="1824|184c", TAG+="uaccess"' | sudo tee /etc/udev/rules.d/70-rival3.rules && sudo udevadm control --reload-rules && sudo udevadm trigger"#;

enum Failure {
    Permission,
    Other(anyhow::Error),
}

impl<E: Into<anyhow::Error>> From<E> for Failure {
    fn from(e: E) -> Self {
        Failure::Other(e.into())
    }
}

/// Runs on the worker thread. The mouse is reopened each time, so replugging is fine.
fn apply(rate: u16) -> Result<(), Failure> {
    let api = HidApi::new()?;
    let info = api
        .device_list()
        .find(|d| {
            d.vendor_id() == VENDOR
                && [PID_ORIGINAL, PID_NEW_FW].contains(&d.product_id())
                && d.interface_number() == INTERFACE
        })
        .context("Rival 3 not found. Is it plugged in?")?;

    // Check access ourselves rather than parsing hidapi's error text.
    let path = info.path().to_str()?;
    if let Err(e) = OpenOptions::new().read(true).write(true).open(path) {
        if e.kind() == ErrorKind::PermissionDenied {
            return Err(Failure::Permission);
        }
    }

    if info.product_id() == PID_NEW_FW {
        let mut mouse = Mouse::new(MouseDevice::Rival3)?;
        mouse.polling_rate(rate.into())?;
        mouse.persist()?;
    } else {
        send_original(&api, info, rate)?;
    }
    Ok(())
}

/// Same packets steeloxide sends, for the 1038:1824 model (protocol matches rivalcfg).
fn send_original(api: &HidApi, info: &hidapi::DeviceInfo, rate: u16) -> Result<()> {
    let code = match rate {
        125 => 0x04,
        250 => 0x03,
        500 => 0x02,
        1000 => 0x01,
        _ => bail!("unsupported rate {rate}"),
    };
    let device = info.open_device(api)?;
    device.write(&[0x00, 0x04, 0x00, code]).context("setting rate")?;
    device.write(&[0x00, 0x09, 0x00, 0x00]).context("saving to mouse")?;
    Ok(())
}

fn main() {
    let (request_tx, request_rx) = mpsc::channel::<u16>();
    let (result_tx, result_rx) = mpsc::channel();

    thread::spawn(move || {
        for rate in request_rx {
            if result_tx.send((rate, apply(rate))).is_err() {
                break;
            }
            Waker.wake();
        }
    });

    let mut status = String::from("Pick a polling rate.");
    let mut busy = false;
    let mut need_rule = false;

    let window = Window {
        title: "Rival 3 Polling Rate",
        width: 420.0,
        height: 300.0,
        ..Default::default()
    };

    taut::run(window, move |ui| {
        while let Ok((rate, result)) = result_rx.try_recv() {
            busy = false;
            need_rule = matches!(result, Err(Failure::Permission));
            status = match result {
                Ok(()) => format!("✔ Set to {rate} Hz and saved to the mouse."),
                Err(Failure::Permission) => "✖ Permission denied. Run this in a terminal, then replug the mouse:".into(),
                Err(Failure::Other(e)) => format!("✖ {e:#}"),
            };
        }

        ui.column().pad(16.0).gap(10.0).open();
        ui.set_enabled(!busy);
        ui.row().gap(8.0).open();
        for rate in RATES {
            if ui.button(&format!("{rate} Hz")).clicked {
                busy = request_tx.send(rate).is_ok();
                status = format!("Setting {rate} Hz…");
                need_rule = false;
                ui.rerun();
            }
        }
        ui.close();
        ui.set_enabled(true);

        ui.paragraph(&status);
        if need_rule {
            ui.paragraph(UDEV_CMD);
            if ui.button("Copy command").clicked {
                ui.copy(UDEV_CMD);
            }
        }
        ui.close();
    });
}
