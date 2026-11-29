"""Refresh the dedicated public traffic branch using the signed-in Git user."""

import argparse
from contextlib import contextmanager
from datetime import datetime, timezone
import json
import os
from pathlib import Path
import shutil
import stat
import subprocess
import sys
import tempfile
import time

from github_api import valid_name


URL = 'https://github.com/Rahulchaube1/blyxxxx.git'
BRANCH = 'refs/heads/codex/github-traffic'
TOOLS = Path(__file__).resolve().parent
OWNER = 'Blyx GitHub traffic state v1\n'
AUTH_FAILURES = {'credentials_missing', 'authentication_failed', 'access_denied'}
API_FAILURES = AUTH_FAILURES | {'rate_limited', 'time_budget', 'service_unavailable', 'network_error', 'not_available', 'invalid_response', 'api_error'}


class RefreshError(Exception):
    pass


def timestamp():
    return datetime.now(timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ')


def link(path):
    if path.is_symlink():
        return True
    return bool(os.name == 'nt' and path.exists() and path.lstat().st_file_attributes & stat.FILE_ATTRIBUTE_REPARSE_POINT)


def state_directory(path):
    path = path.absolute()
    if path == Path(path.anchor) or path == Path.home() or link(path):
        raise RefreshError('Choose a dedicated traffic state directory.')
    path.mkdir(parents=True, exist_ok=True)
    marker = path / '.blyx-traffic-state'
    if not marker.exists():
        if any(path.iterdir()):
            raise RefreshError('The chosen state directory already contains unrelated files.')
        with marker.open('x', encoding='ascii', newline='\n') as file:
            file.write(OWNER)
    if link(marker) or marker.read_text('ascii') != OWNER:
        raise RefreshError('The traffic state directory marker is invalid.')
    return path.resolve()


@contextmanager
def lock(path):
    if link(path):
        raise RefreshError('Unexpected symbolic link at the refresh lock.')
    with path.open('a+b') as handle:
        if handle.tell() == 0:
            handle.write(b'0')
            handle.flush()
        handle.seek(0)
        try:
            if os.name == 'nt':
                import msvcrt
                msvcrt.locking(handle.fileno(), msvcrt.LK_NBLCK, 1)
            else:
                import fcntl
                fcntl.flock(handle, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except (BlockingIOError, PermissionError):
            yield False
            return
        yield True  # Closing the handle releases the lock even when the process exits.


def child_environment(git):
    env = {k: v for k, v in os.environ.items() if not k.upper().startswith(('GIT_', 'GCM_', 'GH_', 'GITHUB_', 'SSH_ASKPASS'))}
    env.update(GIT_TERMINAL_PROMPT='0', GCM_INTERACTIVE='Never', GIT_ASKPASS='', PYTHONDONTWRITEBYTECODE='1',
               PATH=str(Path(git).parent) + os.pathsep + env.get('PATH', ''))
    if os.name == 'nt':
        env.update(GIT_CONFIG_COUNT='2', GIT_CONFIG_KEY_0='credential.helper', GIT_CONFIG_VALUE_0='',
                   GIT_CONFIG_KEY_1='credential.helper', GIT_CONFIG_VALUE_1='manager')
    return env


def run(args, env, label, *, cwd=None, stdin=None, timeout=150, valid=(0,)):
    try:
        result = subprocess.run(args, cwd=cwd, env=env, input=stdin, stdout=subprocess.PIPE,
                                stderr=subprocess.DEVNULL, timeout=timeout, check=False)
    except (OSError, subprocess.TimeoutExpired):
        raise RefreshError(f'{label} could not finish. Verify the network and local Git configuration.') from None
    if result.returncode not in valid:
        raise RefreshError(f'{label} exited with code {result.returncode}. Check GitHub access and retry.')
    return result


class Cache:
    def __init__(self, path, git, env):
        self.path = path
        self.git = git
        self.env = env
        if link(path):
            raise RefreshError('The Git cache is a symbolic link.')
        if not path.exists():
            with tempfile.TemporaryDirectory(dir=path.parent, prefix='cache-') as temporary:
                seed = Path(temporary) / 'repository.git'
                run([git, 'init', '--bare', str(seed)], env, 'Create Git cache')
                run([git, '--git-dir', str(seed), 'remote', 'add', 'origin', URL], env, 'Set GitHub cache origin')
                seed.rename(path)
        if self.call('Verify cache', 'rev-parse', '--is-bare-repository').strip() != b'true' or self.call('Verify origin', 'remote', 'get-url', 'origin').decode().strip() != URL:
            raise RefreshError('The traffic cache is not the expected central Git repository.')

    def result(self, label, *args, env=None, **opts):
        return run([self.git, '-c', 'credential.interactive=never', '-c', 'core.autocrlf=false', '--git-dir', str(self.path), *args],
                   self.env if env is None else env, label, **opts)

    def call(self, label, *args, **opts):
        return self.result(label, *args, **opts).stdout

    def remote(self):
        result = self.result('Read remote traffic branch', 'ls-remote', '--exit-code', '--heads', 'origin', BRANCH, valid=(0, 2))
        return result.stdout.decode('ascii').split()[0] if result.returncode == 0 else None

    def base(self, initialize):
        if self.remote() is None:
            if not initialize:
                raise RefreshError('The traffic branch is missing. Run the first refresh with --initialize.')
            return None
        self.call('Fetch traffic history', 'fetch', '--no-tags', '--depth=1', 'origin', BRANCH)
        head = self.call('Read cached revision', 'rev-parse', 'FETCH_HEAD').decode('ascii').strip()
        self.call('Retain cached objects', 'update-ref', 'refs/heads/traffic-cache', head)
        return head


def prior_report(cache, base, output):
    if base is None:
        return {}, set()
    entry = cache.call('Inspect previous report', 'ls-tree', base, '--', 'index.json')
    if not entry:
        return {}, set()
    if not entry.startswith(b'100644 blob '):
        raise RefreshError('The prior index is not a regular Git file.')
    contents = cache.call('Read previous traffic', 'show', base + ':index.json')
    index = json.loads(contents)
    previous = index['repositories']
    if not isinstance(previous, dict) or not all(valid_name(n) for n in previous):
        raise RefreshError('The previous traffic index contains invalid repository names.')
    (output / 'index.json').write_bytes(contents)
    return index, set(previous)


def publish(cache, base, output, temp, prior):
    report = json.loads((output / 'index.json').read_bytes())
    rows = report['repositories']
    if not isinstance(rows, dict) or not rows or not all(valid_name(name) for name in rows):
        raise RefreshError('Collector returned an empty or invalid repository index.')
    paths = {'README.md', 'index.json'} | {f'cards/{name}.svg' for name in rows}
    if any(link(output / path) or not (output / path).is_file() for path in paths) or link(output / 'cards'):
        raise RefreshError('The generated report has missing or unsafe files.')
    env = dict(cache.env, GIT_INDEX_FILE=str(temp / 'index'), GIT_WORK_TREE=str(output))
    cache.call('Initialize temporary Git index', 'read-tree', base or '--empty', env=env)
    current_names = {n.casefold() for n in rows}
    removed = {f'cards/{name}.svg' for name in prior - rows.keys() if name.casefold() not in current_names}
    if removed:
        tracked = cache.call('Read tracked cards', 'ls-files', '-z', '--', 'cards', env=env).decode('utf-8').split('\0')
        paths.update(removed.intersection(tracked))
    pathspec = b''.join(path.encode('utf-8') + b'\0' for path in sorted(paths))
    cache.call('Stage generated traffic files', 'add', '-A', '--pathspec-from-file=-', '--pathspec-file-nul', env=env, cwd=output, stdin=pathspec)
    tree = cache.call('Write report tree', 'write-tree', env=env).decode('ascii').strip()
    if base and cache.call('Read previous tree', 'rev-parse', base + '^{tree}').decode('ascii').strip() == tree:
        return f'No changes across {len(rows)} repositories.'
    parent = ['-p', base] if base else []
    commit = cache.call('Commit generated traffic', 'commit-tree', tree, *parent, '-m', f'Update Blyx repository traffic {report["fetched_at"]}').decode('ascii').strip()
    for attempt in range(3):
        latest = cache.remote()
        if latest == commit:
            break
        if latest != base:
            return 'Another writer updated the traffic branch during collection. Its report is preserved.'
        result = cache.result('Publish traffic report', 'push', 'origin', f'{commit}:{BRANCH}', valid=(0, 1, 128))
        if result.returncode == 0:
            break
        if attempt < 2:
            time.sleep(3 * (attempt + 1))
    else:
        if cache.remote() != commit:
            raise RefreshError('The traffic branch did not accept the update. Verify GitHub write access.')
    cache.call('Retain published revision', 'update-ref', 'refs/heads/traffic-cache', commit)
    return f'Published {len(rows)} repositories at {commit}.'


def refresh(state, git, initialize):
    env = child_environment(git)
    cache = Cache(state / 'cache.git', git, env)
    base = cache.base(initialize)
    inventory = state / 'inventory.json'
    if link(inventory):
        raise RefreshError('The cached inventory is a symbolic link.')
    for item in state.glob('run-*'):
        if not link(item) and item.is_dir() and item.resolve().parent == state and (item / '.blyx-run').is_file() and (item / '.blyx-run').read_text('ascii') == OWNER:
            shutil.rmtree(item)
    with tempfile.TemporaryDirectory(prefix='run-', dir=state) as temporary:
        temp = Path(temporary)
        (temp / '.blyx-run').write_text(OWNER, encoding='ascii', newline='\n')
        output = temp / 'report'
        output.mkdir()
        previous, prior = prior_report(cache, base, output)
        listing = temp / 'inventory.json'
        # The discovery inventory is public. Avoid authenticated API requests during a recorded traffic cooldown.
        until = previous.get('traffic_retry_after_unix')
        discovery_auth = 'anonymous' if isinstance(until, int) and until > time.time() else 'git'
        run([sys.executable, '-B', str(TOOLS / 'discover.py'), '--auth', discovery_auth, '--cache', str(inventory), '--output', str(listing)], env, 'Discover Blyx repositories', timeout=700)
        collected = run([sys.executable, '-B', str(TOOLS / 'collect.py'), '--auth', 'git', '--repositories', str(listing),
                         '--output', str(output), '--budget-seconds', '2300'], env, 'Collect repository traffic', timeout=2400, valid=(0, 1))
        summary = json.loads(collected.stdout)
        if collected.returncode:
            reason = summary.get('reason')
            raise RefreshError('Collection failed: ' + (reason if reason in API_FAILURES else 'collector_error'))
        totals = summary['totals']
        views, clones = (int(totals[k]['current']) for k in ('views', 'clones'))
        failures = {k:int(v) for k,v in summary.get('endpoint_failures', {}).items() if k in API_FAILURES and type(v) is int and v > 0}
        counts = f'Collected {views} current view reports, {clones} current clone reports.'
        if failures:
            counts += ' Endpoint failures: ' + ', '.join(f'{k}={v}' for k,v in sorted(failures.items())) + '.'
        if 'rate_limited' in failures:
            deadline = json.loads((output / 'index.json').read_bytes()).get('traffic_retry_after_unix')
            if isinstance(deadline, int) and 0 < deadline <= 253402300799:
                counts += ' GitHub retry after ' + datetime.fromtimestamp(deadline, timezone.utc).isoformat() + '.'
        message = publish(cache, base, output, temp, prior)
        os.replace(listing, inventory)
        if views + clones == 0 and failures and failures.keys() <= AUTH_FAILURES:
            raise RefreshError(f'{message} {counts} GitHub traffic credentials require attention.')
        return f'{message} {counts}'


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--initialize', action='store_true', help='Permit initial creation of the data branch.')
    default = Path(os.environ.get('LOCALAPPDATA', Path.home() / '.local' / 'state')) / 'Blyx' / 'GitHubTraffic' / 'state'
    parser.add_argument('--state-dir', default=default, type=Path, help='Dedicated persistent directory for the cache, lock and latest log.')
    parser.add_argument('--git', default=shutil.which('git'), help='Path to the Git executable used by the signed-in account.')
    args = parser.parse_args()
    try:
        state = state_directory(args.state_dir)
        with lock(state / 'refresh.lock') as acquired:
            if not acquired:
                if sys.stdout:
                    print('A traffic refresh is already running.')
                return 0
            started = timestamp()
            try:
                if not args.git or not Path(args.git).is_file():
                    raise RefreshError('Git is missing. Supply its executable with --git.')
                result = refresh(state, args.git, args.initialize)
                status = 0
            except (RefreshError, OSError, ValueError, KeyError) as exc:
                result = str(exc) if isinstance(exc, RefreshError) else f'Refresh failed ({type(exc).__name__}). Check local files and retry.'
                status = 1
            line = f'{started} to {timestamp()} UTC | exit {status} | {result}\n'
            with tempfile.NamedTemporaryFile('w', encoding='utf-8', dir=state, delete=False) as pending:
                pending.write(line)
            os.replace(pending.name, state / 'latest.log')
            if sys.stdout:
                print(line.rstrip())
            return status
    except (RefreshError, OSError) as exc:
        if sys.stderr:
            print(str(exc) if isinstance(exc, RefreshError) else 'Unable to access the traffic state directory.', file=sys.stderr)
        return 1


if __name__ == '__main__':
    raise SystemExit(main())
