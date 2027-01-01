# Plan

The service keeps its data on 1 disk.

## Storage

Keep logs for 3 days.

<!-- nitpickrs:resolved -->
> 💬 You · Keep logs for 3 days.
> 🤖 Agent · I changed the retention period.
<!-- /nitpickrs -->

Keep backups for 30 days.

- Copy the backups at night
- Check each copy

```mermaid
flowchart TD
    Disk[Disk] --> Copy[Copy]
    Copy --> Check[Check]
    Check --> Archive[Archive]
```

## Restore

A restore takes 1 hour.

<!-- nitpickrs:open -->
> 💬 You · How much space will the backups need?
> 🤖 Agent · About 120 GB.
<!-- /nitpickrs -->
