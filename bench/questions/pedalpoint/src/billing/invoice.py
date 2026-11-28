"""The monthly invoice of one rider."""
from billing.pricing import daily_cap, price_ride


def build_invoice(rider_id, month, rides):
    """Collect the priced rides of a month into lines and a total."""
    lines = []
    for day, day_rides in group_by_day(rides).items():
        prices = daily_cap([price_ride(r["minutes"]) for r in day_rides])
        for ride, price in zip(day_rides, prices):
            lines.append({
                "date": day,
                "from": ride["from"],
                "to": ride["to"],
                "minutes": ride["minutes"],
                "price": price,
            })
    return {"rider": rider_id, "month": month, "lines": lines, "total": sum(l["price"] for l in lines)}


def group_by_day(rides):
    days = {}
    for ride in rides:
        days.setdefault(ride["date"], []).append(ride)
    return days
