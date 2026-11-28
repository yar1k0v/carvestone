"""Booking a bike, the one-time unlock code and ending a ride."""
import random
import time

HOLD_SECONDS = 300
active_bookings = {}


def book_bike(rider_id, station, now=None):
    """Reserve one free bike at a station for 5 minutes."""
    now = now or time.time()
    held = active_bookings.get(rider_id)
    if held and held["until"] > now:
        raise ValueError("rider already has an active booking")
    if station["free_bikes"] < 1:
        raise ValueError("no free bike at this station")
    booking = {"rider": rider_id, "station": station["id"], "until": now + HOLD_SECONDS, "code": None}
    active_bookings[rider_id] = booking
    return booking


def unlock_code(booking, now=None):
    """Give the rider a six-digit code that opens the lock once."""
    now = now or time.time()
    if booking["until"] < now:
        raise ValueError("booking expired")
    if booking["code"] is not None:
        raise ValueError("code was already issued")
    booking["code"] = "%06d" % random.randint(0, 999999)
    return booking["code"]


def end_ride(booking, dock_station, now=None):
    """Record where and when the ride ended and hand it to billing."""
    now = now or time.time()
    active_bookings.pop(booking["rider"], None)
    return {"rider": booking["rider"], "from": booking["station"], "to": dock_station, "ended": now}
