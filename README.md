# rival3-rate

Set the polling rate of a wired SteelSeries Rival 3 (1038:1824 or 1038:184c).

## Build
    sudo pacman -S --needed rust base-devel pkgconf systemd-libs
    cargo build --release

## Run
    ./target/release/rival3-rate

## Permission denied?
Install the udev rule, then unplug and replug the mouse:

    printf '%s\n' 'KERNEL=="hidraw*", SUBSYSTEM=="hidraw", ATTRS{idVendor}=="1038", ATTRS{idProduct}=="1824|184c", TAG+="uaccess"' | sudo tee /etc/udev/rules.d/70-rival3.rules && sudo udevadm control --reload-rules && sudo udevadm trigger

## Notes
`steeloxide` 0.1 only knows PID 184c. For 1824 the app sends the same packets through `hidapi`.
