"""Serve one synthetic asset, including byte ranges, on the loopback interface."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import re
import sys
import time

asset = Path(sys.argv[1])


class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path == "/playlist.html":
            page = b'<html><head><title>Local playlist</title></head><body><video src="/sample.mp4" controls></video><video src="/sample2.mp4" controls></video></body></html>'
            self.send_response(200)
            self.send_header("Content-Type", "text/html")
            self.send_header("Content-Length", str(len(page)))
            self.end_headers()
            self.wfile.write(page)
            return
        if self.path in ("/sample.mp4", "/sample2.mp4", "/slow.mp4"):
            file = asset
        elif re.fullmatch(r"/(stream.mpd|(?:init|chunk)-stream[0-9-]+[.]m4s)", self.path):
            file = asset.parent / self.path[1:]
        else:
            return self.send_error(404)
        media = file.read_bytes()
        match = re.fullmatch(r"bytes=(\d+)-(\d*)", self.headers.get("Range", ""))
        start, end = 0, len(media)
        if match:
            start = int(match[1])
            if match[2]:
                end = min(end, int(match[2]) + 1)
            if start >= end:
                return self.send_error(416)
        self.send_response(206 if match else 200)
        self.send_header("Accept-Ranges", "bytes")
        if match:
            self.send_header("Content-Range", f"bytes {start}-{end-1}/{len(media)}")
        if start and self.path == "/slow.mp4":
            print("Resume offset", start, flush=True)
        self.send_header("Content-Length", str(end - start))
        self.send_header("Content-Type", "application/dash+xml" if file.suffix == ".mpd" else "video/mp4")
        self.end_headers()
        try:
            for pos in range(start, end, 32768):
                self.wfile.write(media[pos:min(pos + 32768, end)])
                if self.path == "/slow.mp4":
                    time.sleep(.02)
        except (BrokenPipeError, ConnectionResetError):
            pass


ThreadingHTTPServer(("127.0.0.1", 18372), Handler).serve_forever()
