"""Scheduled job: issue every rider's invoice on the first day of the month."""
from billing.invoice import build_invoice

issued = set()


def run_monthly_invoices(riders, rides_by_rider, month):
    """Build one invoice per rider; a second run in the same month issues nothing new."""
    invoices = []
    for rider in riders:
        key = (rider, month)
        if key in issued:
            continue
        issued.add(key)
        invoices.append(build_invoice(rider, month, rides_by_rider.get(rider, [])))
    return invoices
