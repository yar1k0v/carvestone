"""Ride prices in cents, per started minute, with a daily cap."""
import math

FREE_MINUTES = 10
CENTS_PER_MINUTE = 15
DAILY_CAP_CENTS = 1200


def price_ride(minutes):
    """Price one ride: the first 10 minutes are free, each started minute after costs 15 cents."""
    started = math.ceil(minutes)
    chargeable = max(0, started - FREE_MINUTES)
    return chargeable * CENTS_PER_MINUTE


def daily_cap(prices_of_the_day):
    """Stop the total of one rider in one calendar day at the cap."""
    total = 0
    capped = []
    for price in prices_of_the_day:
        room = DAILY_CAP_CENTS - total
        charged = min(price, max(room, 0))
        capped.append(charged)
        total += charged
    return capped
