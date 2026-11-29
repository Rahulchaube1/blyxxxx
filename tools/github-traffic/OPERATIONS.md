# Hourly GitHub traffic refresh on Windows

Sign in to Windows with the GitHub account that can read traffic on the Blyx repositories and push to `Rahulchaube1/blyxxxx`. Git Credential Manager supplies its saved GitHub credential when the task runs. The refresh requires Python 3.10 or later and Git on Windows.

Run the first command once to create the data branch. On an existing installation, start with the second command. Run these commands from the project checkout in PowerShell.

```powershell
python -B tools/github-traffic/refresh.py --initialize
& .\tools\github-traffic\install-windows.ps1 -RunNow
```

The installer copies the scripts to `%LOCALAPPDATA%\Blyx\GitHubTraffic\app` and registers **Blyx GitHub Traffic** for the current Windows user. It runs once an hour while that user is signed in. `-RunNow` also starts a run immediately. Running the installer again updates the registered scripts.

```powershell
Get-ScheduledTaskInfo -TaskName 'Blyx GitHub Traffic' | Select-Object LastRunTime, LastTaskResult, NextRunTime
Get-Content "$env:LOCALAPPDATA\Blyx\GitHubTraffic\state\latest.log"
```

`LastTaskResult` is `0` after a successful run. The log records the latest completed attempt, its start and finish times, and how many repositories had fresh views and clones. The state directory holds the discovery cache and Git objects for the traffic branch. Each run starts with the last published index and writes the new report in an isolated directory. If another publisher updates the branch during collection, its update takes precedence and the next scheduled run refreshes the data.

If GitHub rejects all traffic reads because the credential is missing, invalid or lacks access, the updater publishes the last known values with their dates and exits with a nonzero result. A successful read of zero visits or clones counts as fresh. Partial runs record the number of affected endpoints and GitHub's retry time when available.

To retry after restoring network or GitHub access, run `Start-ScheduledTask -TaskName 'Blyx GitHub Traffic'`. To pause future runs, use `Disable-ScheduledTask -TaskName 'Blyx GitHub Traffic'`. The [public traffic report](https://github.com/Rahulchaube1/blyxxxx/blob/codex/github-traffic/README.md) lists GitHub’s reporting window and the observation status for each repository.

## Add a repository card

Discovery checks the public Blyx Nest source repositories and the owner's public GitHub projects each hour. It includes the individually reviewed Blyx tools and projects with a Blyx topic and an explicit Blyx project description. When a repository first appears in the public report, paste this block in its README once. Replace each `REPO` with the repository name as it appears in the report, preserving its capitalization. The image updates at the same URL.

```markdown
<!-- blyx-repository-traffic -->
## Repository traffic

[![GitHub traffic for REPO](https://raw.githubusercontent.com/Rahulchaube1/blyxxxx/refs/heads/codex/github-traffic/cards/REPO.svg)](https://github.com/Rahulchaube1/blyxxxx/blob/codex/github-traffic/README.md#REPO)
```

## Switch to GitHub Actions

For hosted collection, configure a fine-grained GitHub credential with **Administration: read** for the selected public project repositories. Store it as the `BLYX_TRAFFIC_READ` Actions secret on `Rahulchaube1/blyxxxx`. Set the repository Actions variable `BLYX_TRAFFIC_HOSTED` to `true` and verify a hosted refresh succeeds. Then disable the Windows task with `Disable-ScheduledTask -TaskName 'Blyx GitHub Traffic'`. The Windows installer uses Git Credential Manager locally and never exports its credential to GitHub Actions.
