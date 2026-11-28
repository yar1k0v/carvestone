"""Stations near a point and how full they are."""
import math


def distance_km(a, b):
    """Straight-line distance between two (lat, lon) points, good enough inside one city."""
    dlat = (a[0] - b[0]) * 111.0
    dlon = (a[1] - b[1]) * 111.0 * math.cos(math.radians(a[0]))
    return math.hypot(dlat, dlon)


def nearest_stations(point, stations, radius_km=1.0):
    """List stations inside the radius, closest first, with their free bikes."""
    near = [(distance_km(point, s["pos"]), s) for s in stations]
    near = [(d, s) for d, s in near if d <= radius_km]
    near.sort(key=lambda pair: pair[0])
    return [{"id": s["id"], "km": round(d, 2), "free_bikes": s["free_bikes"]} for d, s in near]


def free_docks(station):
    """Count the empty docks of a station."""
    return station["docks"] - station["free_bikes"] - station.get("broken", 0)
