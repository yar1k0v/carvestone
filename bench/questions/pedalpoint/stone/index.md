---
okf_version: "0.2"
---

# Docs

- [Business case](docs/business-case.md) - Why Pedalpoint rents city bikes by the minute and what it must earn to stay open.
- [Billing](docs/feature-billing.md) - Rides are priced per started minute with a daily cap, and the rider gets one invoice a month.
- [Ride booking](docs/feature-ride-booking.md) - A rider books a free bike at a station, unlocks it with a one-time code and ends the ride at any station with a free dock.
- [Station map](docs/feature-station-map.md) - A map of stations with the number of free bikes and free docks, refreshed every 30 seconds.
- [Pedalpoint](docs/product-overview.md) - What Pedalpoint is, who rides, and which features exist.
- [Billing rules](docs/spec-billing.md) - Exact price rules, rounding and invoice layout for rides.

# Architecture

- [Pedalpoint](arch/pedalpoint.md) - Bike-sharing service where riders book, unlock and pay for city bikes.
- [Pedalpoint API](arch/pedalpoint/api.md) - The request handlers for booking, pricing and stations.
- [pedalpoint-billing](arch/pedalpoint/api/billing.md) - Ride prices, the daily cap and invoices.
- [pedalpoint-rides](arch/pedalpoint/api/rides.md) - Booking a bike, the unlock code and ending a ride.
- [pedalpoint-stations](arch/pedalpoint/api/stations.md) - Stations near a point and their free docks.
- [Pedalpoint jobs](arch/pedalpoint/jobs.md) - Scheduled work that runs without a rider, such as monthly invoices.

# Decisions

- [ADR-1: Price per started minute with a daily cap](decisions/ADR-1.md) - Riders compare us with a car park. A long ride by mistake must not cost a day of wages.
- [ADR-2: Unlock a bike with a one-time code, not a QR scan](decisions/ADR-2.md) - Phone cameras fail in rain and at night. Stations have a keypad.
- [ADR-3: Python with SQLite for the first release](decisions/ADR-3.md) - One small team, one city, fewer than 5,000 riders at launch.

# Plans

- [Billing rollout](plans/billing-rollout.md) - Order of work to price rides, cap the day and send the first monthly invoices.

# Milestones

- [M-1: First rides](milestones/M-1.md) - A rider can find a station, book a bike, unlock it and end the ride.
- [M-2: First invoices](milestones/M-2.md) - Every finished ride is priced and riders get one invoice a month.

# Tasks

- [PP-1: Book a bike at a station](tasks/PP-1.md) - A rider books one free bike at a station. The booking holds the bike for 5 minutes and a second booking by the same rider is refused.
- [PP-2: One-time unlock code for a booking](tasks/PP-2.md) - The booking returns a six-digit code that opens the lock once, because phone cameras fail in rain (ADR-2). A reused or expired code is refused.
- [PP-3: Price a ride per started minute](tasks/PP-3.md) - A finished ride costs 0.15 for each started minute after the first free 10 minutes, as in ADR-1 and docs/spec-billing.
- [PP-4: Daily cap on the price of rides](tasks/PP-4.md) - The total of one rider in one calendar day stops at 12.00 so a bike left out overnight does not cost a day of wages (ADR-1).
- [PP-5: Build the monthly invoice from priced rides](tasks/PP-5.md) - Collect the priced rides of one rider and month into invoice lines and a total, in the layout of docs/spec-billing.
- [PP-6: Run the invoices on the first day of the month](tasks/PP-6.md) - A job builds the invoice of every rider on the first day of the month. A second run in the same month must not issue invoices twice.
- [PP-7: List stations with free bikes near a point](tasks/PP-7.md) - Given a point and a radius, list the stations in range, closest first, with the number of free bikes.
- [PP-8: Show free docks on the station map](tasks/PP-8.md) - Riders ending a trip need to know where a dock is free. Add the count of free docks to every station on the map.
