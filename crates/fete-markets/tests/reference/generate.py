"""Writes new_york.csv: weekdays from 1998 to 2027 that are not ordinary NYSE days."""

from pathlib import Path

import exchange_calendars as xc
import pandas as pd

FIRST, LAST = "1998-01-01", "2027-12-31"
ORDINARY = ("09:30", "16:00")

calendar = xc.get_calendar("XNYS", start=FIRST, end=LAST)
rows = []
for date in pd.bdate_range(FIRST, LAST):
    if date not in calendar.sessions:
        rows.append(f"{date.date()},closed,")
        continue
    hours = tuple(
        time.tz_convert(calendar.tz).strftime("%H:%M")
        for time in calendar.session_open_close(date)
    )
    if hours != ORDINARY:
        rows.append(f"{date.date()},{hours[0]},{hours[1]}")

assert all(date.day_of_week < 5 for date in calendar.sessions)
header = f"# exchange_calendars {xc.__version__}, XNYS\ndate,open,close\n"
Path(__file__).with_name("new_york.csv").write_text(header + "\n".join(rows) + "\n")
