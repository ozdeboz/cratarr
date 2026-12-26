"""One container of an image under the memory limit, watched: its memory every 50 ms, its log line by line, and its questions asked
over HTTP (the memory step). Needs Linux: the memory is read from the host's /proc."""
import http.client
import json
import os
import subprocess
import sys
import threading
import time
import urllib.parse
from pathlib import Path

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import figures  # noqa: E402

NETWORK = 'cratarr-memory'
EVERY = 0.05


def docker(*args):
    done = subprocess.run(['docker', *args], capture_output=True, text=True, check=False)
    if done.returncode:
        raise RuntimeError(f"docker {' '.join(args[:2])}: {done.stderr.strip()}")
    return done.stdout.strip()


def network():
    """A network of its own with no way out, made once: nothing outside is asked, whatever the data says."""
    if NETWORK not in docker('network', 'ls', '--format', '{{.Name}}').split():
        docker('network', 'create', '--internal', NETWORK)


class Server:
    """`with Server(...) as server:` starts the container and removes it, whatever happened between."""

    def __init__(self, image, data, music, limit, user):
        self.name = f'cratarr-memory-{time.time_ns()}'
        room = ['--memory', f'{limit}m', '--memory-swap', f'{limit}m']
        folders = ['-v', f'{data}:/data', '-v', f'{music}:/music']
        self.create = ['run', '-d', '--name', self.name, '--network', NETWORK, '--user', user, *room, *folders, image]
        self.samples, self.lines = [], []
        # The seconds the run may take (None: no end), and from which log line on a job's wait for memory ends it (None: never).
        self.ceiling, self.wait_from = None, None
        self.done = threading.Event()

    def __enter__(self):
        network()
        # What a step cut off left running: one step runs at a time on a machine (the gate's heavy lock).
        for left in docker('ps', '-aq', '--filter', 'name=^cratarr-memory-').split():
            docker('rm', '-f', left)
        self.started = time.time()
        docker(*self.create)
        self.pid = int(docker('inspect', '-f', '{{.State.Pid}}', self.name))
        self.status = Path(f'/proc/{self.pid}/status')
        address = '{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}'
        self.address = docker('inspect', '-f', address, self.name)
        for work in (self._sample, self._follow):
            threading.Thread(target=work, daemon=True).start()
        return self

    def __exit__(self, *_):
        self.done.set()
        subprocess.run(['docker', 'rm', '-f', self.name], capture_output=True, check=False)

    def _sample(self):
        while not self.done.is_set():
            at = time.time()
            try:
                held = next(line for line in self.status.read_text().splitlines() if line.startswith('VmRSS:'))
            except (OSError, StopIteration):
                return
            self.samples.append((at, int(held.split()[1]) // 1024))
            time.sleep(max(0, EVERY - (time.time() - at)))

    def _follow(self):
        out = {'stdout': subprocess.PIPE, 'stderr': subprocess.STDOUT, 'text': True, 'errors': 'replace'}
        log = subprocess.Popen(['docker', 'logs', '-f', self.name], **out)
        for line in log.stdout:
            self.lines.append((time.time(), figures.COLOURS.sub('', line.rstrip('\n'))))

    def alive(self):
        return self.status.exists()

    def ended(self):
        """Whether the limit killed it, how often it started again, and its exit code (0 while it runs)."""
        killed, restarts, code = docker('inspect', '-f', '{{.State.OOMKilled}} {{.RestartCount}} {{.State.ExitCode}}', self.name).split()
        return {'killed': killed == 'true', 'restarts': int(restarts), 'exit': int(code)}

    def cut(self):
        """Why the run ends now, whatever is still under way (`figures.cut`); None while it goes on."""
        at_wait = self.wait_from is not None
        return figures.cut(self.lines[self.wait_from or 0:], time.time(), self.started, self.ceiling, at_wait)

    def goes_on(self, until):
        return time.time() < until and self.alive() and not self.cut()

    def seen(self, text, since, seconds):
        """When a line with `text` came after the first `since` lines, waited for so long; None where none did."""
        until = time.time() + seconds
        while self.goes_on(until):
            for at, line in self.lines[since:]:
                if text in line:
                    return at
            time.sleep(EVERY)
        return None

    def at_rest(self, seconds, most):
        """Whether it came to rest (`figures.at_rest`) for `seconds` within `most`."""
        until = time.time() + most
        while self.goes_on(until):
            if figures.at_rest(list(self.lines), list(self.samples), time.time(), seconds):
                return True
            time.sleep(0.5)
        return False

    def ask(self, method, path, body=None, cookie=None, form=False, timeout=180):
        """The answer's status, its body and its cookies."""
        origin = f'http://{self.address}:8080'
        headers = {'Origin': origin, 'Accept-Encoding': 'gzip'}
        if cookie:
            headers['Cookie'] = cookie
        if body is not None:
            headers['Content-Type'] = 'application/x-www-form-urlencoded' if form else 'application/json'
            body = urllib.parse.urlencode(body) if form else json.dumps(body)
        connection = http.client.HTTPConnection(self.address, 8080, timeout=timeout)
        try:
            connection.request(method, path, body, headers)
            answer = connection.getresponse()
            cookies = [value.split(';')[0] for key, value in answer.getheaders() if key.lower() == 'set-cookie']
            return answer.status, answer.read(), '; '.join(cookies)
        finally:
            connection.close()

    def healthy(self, seconds):
        """When it first answered its health question; None where it did not within `seconds`."""
        until = time.time() + seconds
        while time.time() < until and self.alive():
            try:
                if self.ask('GET', '/api/health', timeout=5)[0] == 200:
                    return time.time()
            except OSError:
                pass
            time.sleep(0.1)
        return None

    def stop(self):
        docker('stop', '-t', '120', self.name)
