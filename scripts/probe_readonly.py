#!/usr/bin/env python3
"""Read-only probe for the Attack Shark R1 vendor HID collection.

Uses HIDIOCGFEATURE only: no SET_FEATURE, no writes, no state change.
Run as a user in the `input` group (see udev/99-attackshark-r1.rules).
"""
import fcntl
import glob
import os
import sys

VID, PID = 0x1D57, 0xFA60

# report id -> total size including the id byte (from the HID report descriptor)
SIZES = {
    0x04: 56, 0x05: 15, 0x06: 9, 0x07: 8, 0x08: 59, 0x09: 64,
    0x0A: 8, 0x0B: 8, 0x0C: 10, 0x10: 8, 0xA0: 8,
    0x22: 134, 0x23: 134, 0x24: 8, 0x25: 15, 0x26: 9, 0x27: 8,
    0x28: 133, 0x29: 64, 0x2A: 133, 0x2B: 8, 0x2C: 10, 0x2D: 133, 0x2E: 7,
}


def ioc_read_write(nr, size):
    return (3 << 30) | (size << 16) | (ord('H') << 8) | nr


def hidraw_for(vid, pid):
    out = []
    for path in sorted(glob.glob('/sys/class/hidraw/hidraw*')):
        try:
            with open(os.path.join(path, 'device', 'uevent')) as f:
                ev = f.read()
        except OSError:
            continue
        for line in ev.splitlines():
            if line.startswith('HID_ID='):
                # HID_ID=0003:00001D57:0000FA60
                _, v, p = line.split('=')[1].split(':')
                if int(v, 16) == vid and int(p, 16) == pid:
                    out.append('/dev/' + os.path.basename(path))
                break
    return out


def main():
    devs = hidraw_for(VID, PID)
    if not devs:
        sys.exit('mouse not found')
    print('candidates:', devs)
    for dev in devs:
        try:
            fd = os.open(dev, os.O_RDWR)
        except OSError as e:
            print(f'{dev}: open failed: {e}')
            continue
        # the vendor collection is the one that answers report 0x04 with 56 bytes
        ok = False
        for rid, size in sorted(SIZES.items()):
            buf = bytearray(size)
            buf[0] = rid
            try:
                fcntl.ioctl(fd, ioc_read_write(0x07, size), buf, True)
            except OSError as e:
                print(f'{dev} id 0x{rid:02X}: {e}')
                continue
            ok = True
            print(f'{dev} id 0x{rid:02X} ({size:3d}): ' + buf.hex(' '))
        os.close(fd)
        if ok:
            print(f'--> {dev} looks like the vendor collection')


if __name__ == '__main__':
    main()
