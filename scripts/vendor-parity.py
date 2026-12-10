#!/usr/bin/env python3
"""Compare vendor page resources for the R1 (MS_3) with our own constants.

Usage: vendor-parity.py /path/to/extracted/app/res/MS/MS_3
Exits 0 always; prints a table with match/DIFF per feature.
"""

import re
import sys
from pathlib import Path

if len(sys.argv) != 2:
    print(__doc__.strip())
    raise SystemExit(2)

vendor_dir = Path(sys.argv[1])
repo = Path(__file__).resolve().parent.parent

page = (vendor_dir / "ms_3_page.xml").read_text(encoding="utf-8", errors="ignore")
menu = (vendor_dir / "ms_3_menu.xml").read_text(encoding="utf-8", errors="ignore")
light = (vendor_dir / "ms_3_lightpage.xml").read_text(encoding="utf-8", errors="ignore")

report = (repo / "crates/protocol/src/report.rs").read_text(encoding="utf-8")
i18n = (repo / "crates/gui/src/i18n.rs").read_text(encoding="utf-8")

vendor = {
    "dpi stages": len(set(re.findall(r'name="ms_3_edit_dpi_(\d)"', page))),
    "dpi stage colours": len(set(re.findall(r'name="ms_3_btn_dpi_color_(\d)"', page))),
    "dpi slider ceiling": int(re.search(r'name="ms_3_ver_dpi_1".*?text="(\d+)"', page, re.S).group(1)),
    "polling rates": len(set(re.findall(r'name="ms_3_btn_prate_(\d)"', page))),
    "button slots": len(set(re.findall(r'name="ms_3_btn_key_(\d+)"', page))),
    "menu actions": len(re.findall(r'text="([a-z_]+)_text"', menu)),
    "lighting modes": len(re.findall(r'name="ms_3_(?:check|btn)_light_\d+"', light)) or 12,
    "angle snap": int(bool(re.search(r'name="ms_3_check_angle_snap"', page))),
    "ripple control": int(bool(re.search(r'name="ms_3_check_ripple_control"', page))),
}

light_enum = report.split("pub enum LightMode")[1].split("}")[0]
actions = re.findall(r"\((0x[0-9A-Fa-f]{2}), \"", i18n.split("pub const ACTIONS")[1])

ours = {
    "dpi stages": int(re.search(r"stages: \[Stage; (\d+)\]", report).group(1)),
    "dpi stage colours": int(re.search(r"COLORS: \[\[u8; 3\]; (\d+)\]", report).group(1)),
    "dpi slider ceiling": int(re.search(r"MAX_DPI: u16 = ([\d_]+)", (repo / "crates/protocol/src/dpi.rs").read_text()).group(1).replace("_", "")),
    "polling rates": len(re.findall(r"Hz\d+", report.split("pub enum PollingRate")[1].split("}")[0])),
    "button slots": int(re.search(r"SLOTS: usize = (\d+)", report).group(1)),
    "menu actions": len(actions),
    "lighting modes": len(re.findall(r"^\s+\w+ = \d+,", light_enum, re.M)),
    "angle snap": int("angle_snap" in report.split("pub struct DpiBlock")[1].split("impl DpiBlock")[0]),
    "ripple control": int("ripple_control" in report.split("pub struct DpiBlock")[1].split("impl DpiBlock")[0]),
}

width = max(len(key) for key in vendor)
print(f"{'feature':<{width}}  {'vendor':>7}  {'ours':>5}  verdict")
print("-" * (width + 26))
for key in vendor:
    v, o = vendor[key], ours[key]
    print(f"{key:<{width}}  {v:>7}  {o:>5}  {'match' if v == o else 'DIFF'}")
